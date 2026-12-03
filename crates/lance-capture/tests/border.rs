mod common;

use std::time::{Duration, Instant};

use common::{Nv12Image, readNv12, serial};
use lance_capture::{Capture, CaptureEvent, CaptureSettings};
use lance_ipc::CaptureMethod;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1};
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::Interface;

const monitor: &str = r"\\.\DISPLAY1";

fn ddaGrab() -> Nv12Image {
    let settings = CaptureSettings { monitorId: monitor.into(), method: CaptureMethod::Duplication, fps: 60, outputHeight: 0, captureCursor: false };
    let mut capture = Capture::new(&settings).unwrap();
    let mut last = None;
    for _ in 0..6 {
        if let CaptureEvent::Frame(frame) = capture.next().unwrap() {
            last = Some(frame);
        }
    }
    readNv12(&capture.device(), &last.unwrap().texture).unwrap()
}

fn isYellow(rgb: [u8; 3]) -> bool {
    let [r, g, b] = rgb.map(|v| v as i32);
    r > 170 && g > 130 && b < 110 && r - b > 90 && g - b > 60
}

fn edgeYellow(img: &Nv12Image, band: u32) -> (usize, usize) {
    let mut yellow = 0;
    let mut total = 0;
    for y in 0..img.height {
        for x in 0..img.width {
            let onEdge = x < band || y < band || x >= img.width - band || y >= img.height - band;
            if onEdge {
                total += 1;
                if isYellow(img.rgb(x, y)) {
                    yellow += 1;
                }
            }
        }
    }
    (yellow, total)
}

fn report(label: &str, img: &Nv12Image) -> f64 {
    let (yellow, total) = edgeYellow(img, 4);
    let outer = edgeYellow(img, 1);
    let ratio = yellow as f64 / total as f64;
    println!("[{label}] yellow pixels in 4px edge band: {yellow}/{total} ({:.1}%), outermost row/col: {}/{} ({:.1}%)", ratio * 100.0, outer.0, outer.1, outer.0 as f64 * 100.0 / outer.1 as f64);
    img.saveCrop(&format!("border_{label}_topleft.png"), 0, 0, 240, 160).unwrap();
    img.saveCrop(&format!("border_{label}_bottomright.png"), img.width - 240, img.height - 160, 240, 160).unwrap();
    ratio
}

fn rawWgcWithDefaultBorder() -> (Direct3D11CaptureFramePool, windows::Graphics::Capture::GraphicsCaptureSession) {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().unwrap();
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let desc = output.GetDesc().unwrap();
                let name = String::from_utf16_lossy(&desc.DeviceName).trim_end_matches('\0').to_string();
                if name != monitor {
                    continue;
                }
                let mut device: Option<ID3D11Device> = None;
                D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None).unwrap();
                let dxgi: IDXGIDevice = device.unwrap().cast().unwrap();
                let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).unwrap().cast().unwrap();
                let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().unwrap();
                let item: GraphicsCaptureItem = interop.CreateForMonitor(desc.Monitor).unwrap();
                let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size().unwrap()).unwrap();
                let session = pool.CreateCaptureSession(&item).unwrap();
                println!("[control] IsBorderRequired default = {:?}", session.IsBorderRequired());
                session.StartCapture().unwrap();
                return (pool, session);
            }
        }
    }
    panic!("monitor not found");
}

fn pump(pool: &Direct3D11CaptureFramePool, duration: Duration) {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        while let Ok(frame) = pool.TryGetNextFrame() {
            let _ = frame.Close();
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[test]
#[ignore]
fn wgcBorderVisibility() {
    let _guard = serial.lock();
    let baseline = ddaGrab();
    let baseRatio = report("baseline", &baseline);

    let (pool, session) = rawWgcWithDefaultBorder();
    pump(&pool, Duration::from_millis(800));
    let control = ddaGrab();
    let controlRatio = report("control_default_border", &control);
    let _ = session.Close();
    let _ = pool.Close();
    drop(session);
    drop(pool);
    std::thread::sleep(Duration::from_millis(500));

    let settings = CaptureSettings { monitorId: monitor.into(), method: CaptureMethod::Wgc, fps: 60, outputHeight: 0, captureCursor: false };
    let mut wgc = Capture::new(&settings).unwrap();
    println!("[borderless] method = {} border = {:?}", wgc.methodName(), wgc.wgcBorder());
    for _ in 0..48 {
        wgc.next().unwrap();
    }
    let borderless = ddaGrab();
    for _ in 0..6 {
        wgc.next().unwrap();
    }
    let borderlessRatio = report("lance_wgc_borderless", &borderless);
    drop(wgc);

    println!("SUMMARY baseline {:.1}% control {:.1}% lanceBorderless {:.1}%", baseRatio * 100.0, controlRatio * 100.0, borderlessRatio * 100.0);
    let controlShowsBorder = controlRatio > baseRatio + 0.3;
    let borderlessShowsBorder = borderlessRatio > baseRatio + 0.3;
    println!("SUMMARY detection works (control shows border): {controlShowsBorder}; border visible with IsBorderRequired=false: {borderlessShowsBorder}");
}
