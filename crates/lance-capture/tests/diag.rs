use std::collections::HashMap;

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11CreateDevice, ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_RATIONAL};
use windows::Win32::Graphics::Direct3D11::{D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC, D3D11_VIDEO_USAGE_OPTIMAL_SPEED, ID3D11VideoDevice};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_OUTDUPL_FRAME_INFO, IDXGIFactory1, IDXGIOutput5, IDXGIOutput6, IDXGIResource};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::core::Interface;

#[test]
#[ignore]
fn duplicationFormats() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let factory: IDXGIFactory1 = CreateDXGIFactory1().unwrap();
        let mut a = 0;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            a += 1;
            let ad = adapter.GetDesc1().unwrap();
            println!("adapter {a}: {} flags {:#x}", String::from_utf16_lossy(&ad.Description).trim_end_matches('\0'), ad.Flags);
            let mut o = 0;
            while let Ok(output) = adapter.EnumOutputs(o) {
                o += 1;
                let desc = output.GetDesc().unwrap();
                let name = String::from_utf16_lossy(&desc.DeviceName).trim_end_matches('\0').to_string();
                let d1 = output.cast::<IDXGIOutput6>().unwrap().GetDesc1().unwrap();
                println!("adapter {a} output {name} attached {} colorSpace {} bits {} maxLum {}", desc.AttachedToDesktop.as_bool(), d1.ColorSpace.0, d1.BitsPerColor, d1.MaxLuminance);
                if !name.ends_with("DISPLAY1") {
                    continue;
                }
                let mut device: Option<ID3D11Device> = None;
                D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None).unwrap();
                let device = device.unwrap();
                let vd: ID3D11VideoDevice = device.cast().unwrap();
                let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
                let cd = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: rate, InputWidth: 2560, InputHeight: 1440, OutputFrameRate: rate, OutputWidth: 2560, OutputHeight: 1440, Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED };
                let en = vd.CreateVideoProcessorEnumerator(&cd).unwrap();
                println!("vp support fp16 {:#x} bgra {:#x}", en.CheckVideoProcessorFormat(DXGI_FORMAT_R16G16B16A16_FLOAT).unwrap_or(0), en.CheckVideoProcessorFormat(DXGI_FORMAT_B8G8R8A8_UNORM).unwrap_or(0));
                for round in 0..6 {
                    let list: &[_] = if round >= 4 { &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM] } else { &[DXGI_FORMAT_B8G8R8A8_UNORM] };
                    let mut seq = Vec::new();
                    let dupl = output.cast::<IDXGIOutput5>().unwrap().DuplicateOutput1(&device, 0, list).unwrap();
                    let dd = dupl.GetDesc();
                    let mut formats: HashMap<i32, u32> = HashMap::new();
                    for _ in 0..120 {
                        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                        let mut res: Option<IDXGIResource> = None;
                        if dupl.AcquireNextFrame(50, &mut info, &mut res).is_ok() {
                            if let Some(r) = res {
                                let t: ID3D11Texture2D = r.cast().unwrap();
                                let mut td = D3D11_TEXTURE2D_DESC::default();
                                t.GetDesc(&mut td);
                                *formats.entry(td.Format.0).or_default() += 1;
                                if seq.len() < 6 { seq.push((td.Format.0, info.LastPresentTime != 0, info.AccumulatedFrames)); }
                            }
                            dupl.ReleaseFrame().unwrap();
                        }
                    }
                    println!("round {round}: dupl mode format {} {}x{} inSysMem {} frame formats {:?} first {:?}", dd.ModeDesc.Format.0, dd.ModeDesc.Width, dd.ModeDesc.Height, dd.DesktopImageInSystemMemory.as_bool(), formats, seq);
                }
            }
        }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
    fn GetCurrentThread() -> *mut core::ffi::c_void;
}

fn cycles() -> u64 {
    let mut c = 0u64;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

#[test]
#[ignore]
fn releaseStrategies() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let factory: IDXGIFactory1 = CreateDXGIFactory1().unwrap();
        let adapter = factory.EnumAdapters1(0).unwrap();
        let output = adapter.EnumOutputs(0).unwrap();
        let mut device: Option<ID3D11Device> = None;
        D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None).unwrap();
        let device = device.unwrap();
        for deferred in [false, true, false, true] {
            let dupl = output.cast::<IDXGIOutput5>().unwrap().DuplicateOutput1(&device, 0, &[DXGI_FORMAT_B8G8R8A8_UNORM]).unwrap();
            let mut held = false;
            let mut fresh = 0;
            let mut accumulated = 0u64;
            let mut acquireCycles = 0u64;
            let mut releaseCycles = 0u64;
            let start = std::time::Instant::now();
            for tick in 0..300u32 {
                let target = start + std::time::Duration::from_micros(tick as u64 * 16667);
                if let Some(d) = target.checked_duration_since(std::time::Instant::now()) {
                    std::thread::sleep(d);
                }
                let c0 = cycles();
                if held {
                    dupl.ReleaseFrame().unwrap();
                    held = false;
                }
                let c1 = cycles();
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res: Option<IDXGIResource> = None;
                let r = dupl.AcquireNextFrame(0, &mut info, &mut res);
                let c2 = cycles();
                releaseCycles += c1 - c0;
                acquireCycles += c2 - c1;
                if r.is_ok() {
                    held = true;
                    if info.LastPresentTime != 0 {
                        fresh += 1;
                        accumulated += info.AccumulatedFrames as u64;
                    }
                    if !deferred {
                        let c3 = cycles();
                        dupl.ReleaseFrame().unwrap();
                        releaseCycles += cycles() - c3;
                        held = false;
                    }
                }
            }
            if held {
                dupl.ReleaseFrame().unwrap();
            }
            println!("deferred={deferred}: fresh {fresh}/300 accumulated {accumulated} acquire {:.0}k cycles/tick release {:.0}k cycles/tick", acquireCycles as f64 / 300.0 / 1000.0, releaseCycles as f64 / 300.0 / 1000.0);
        }
    }
}

#[test]
#[ignore]
fn releaseLeadTimes() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let factory: IDXGIFactory1 = CreateDXGIFactory1().unwrap();
        let adapter = factory.EnumAdapters1(0).unwrap();
        let output = adapter.EnumOutputs(0).unwrap();
        let mut device: Option<ID3D11Device> = None;
        D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None).unwrap();
        let device = device.unwrap();
        for leadMicros in [0u64, 1000, 2000, 4000, 16667] {
            let dupl = output.cast::<IDXGIOutput5>().unwrap().DuplicateOutput1(&device, 0, &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM]).unwrap();
            let mut held = false;
            let mut fresh = 0;
            let start = std::time::Instant::now();
            for tick in 1..=300u64 {
                let target = start + std::time::Duration::from_micros(tick * 16667);
                if held {
                    let releaseAt = target - std::time::Duration::from_micros(leadMicros.min(16000));
                    if let Some(d) = releaseAt.checked_duration_since(std::time::Instant::now()) {
                        std::thread::sleep(d);
                    }
                    dupl.ReleaseFrame().unwrap();
                    held = false;
                }
                if let Some(d) = target.checked_duration_since(std::time::Instant::now()) {
                    std::thread::sleep(d);
                }
                let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
                let mut res: Option<IDXGIResource> = None;
                if dupl.AcquireNextFrame(0, &mut info, &mut res).is_ok() {
                    held = true;
                    if info.LastPresentTime != 0 {
                        fresh += 1;
                    }
                }
            }
            if held {
                dupl.ReleaseFrame().unwrap();
            }
            println!("release lead {leadMicros} us: fresh {fresh}/300");
        }
    }
}
