mod common;

use common::{Nv12Image, readNv12, serial};
use lance_capture::{Capture, CaptureEvent, CaptureSettings, CaptureTuning, WgcFormat, listMonitors};
use lance_ipc::CaptureMethod;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY,
    SelectObject,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};

struct Rgb {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Rgb {
    fn at(&self, x: u32, y: u32) -> [u8; 3] {
        let i = ((y * self.width + x) * 3) as usize;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    fn fromNv12(img: &Nv12Image) -> Self {
        let mut data = Vec::with_capacity((img.width * img.height * 3) as usize);
        for y in 0..img.height {
            for x in 0..img.width {
                data.extend_from_slice(&img.rgb(x, y));
            }
        }
        Self { width: img.width, height: img.height, data }
    }

    fn save(&self, name: &str) {
        let path = common::outDir().join(name);
        let writer = std::io::BufWriter::new(std::fs::File::create(&path).unwrap());
        let mut encoder = png::Encoder::new(writer, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&self.data).unwrap();
    }
}

fn gdiGrab(left: i32, top: i32, width: i32, height: i32) -> Rgb {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(memory, bitmap.into());
        BitBlt(memory, 0, 0, width, height, Some(screen), left, top, SRCCOPY).unwrap();
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut info = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        GetDIBits(memory, bitmap, 0, height as u32, Some(bgra.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        let data = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        Rgb { width: width as u32, height: height as u32, data }
    }
}

fn grab(monitorId: &str, method: CaptureMethod, format: WgcFormat) -> (String, Rgb) {
    let settings = CaptureSettings { monitorId: monitorId.into(), method, fps: 60, outputHeight: 0, captureCursor: false };
    let tuning = CaptureTuning { wgcFormat: format, ..CaptureTuning::default() };
    let mut capture = Capture::newTuned(&settings, &tuning).unwrap();
    let mut last = None;
    for _ in 0..12 {
        if let CaptureEvent::Frame(frame) = capture.next().unwrap() {
            last = Some(frame);
        }
    }
    (capture.methodName(), Rgb::fromNv12(&readNv12(&capture.device(), &last.unwrap().texture).unwrap()))
}

fn compare(reference: &Rgb, other: &Rgb, mask: &[bool]) -> (f64, f64, [f64; 3], usize) {
    let mut errors = Vec::new();
    let mut bias = [0f64; 3];
    for y in (0..reference.height).step_by(2) {
        for x in (0..reference.width).step_by(2) {
            if !mask[(y * reference.width + x) as usize] {
                continue;
            }
            let (a, b) = (reference.at(x, y), other.at(x, y));
            let mut worst = 0i32;
            for c in 0..3 {
                let d = b[c] as i32 - a[c] as i32;
                bias[c] += d as f64;
                worst = worst.max(d.abs());
            }
            errors.push(worst);
        }
    }
    let n = errors.len().max(1);
    errors.sort_unstable();
    let mean = errors.iter().map(|&e| e as f64).sum::<f64>() / n as f64;
    let p99 = errors.get(n * 99 / 100).copied().unwrap_or(0) as f64;
    (mean, p99, bias.map(|b| b / n as f64), n)
}

#[test]
#[ignore]
fn hdrColorReference() {
    let _guard = serial.lock();
    let wanted = std::env::var("LANCE_COLOR_MONITOR").unwrap_or_else(|_| "DISPLAY3".into());
    let monitorId = format!(r"\\.\{}", wanted.trim_start_matches(['\\', '.', '/']));
    let info = listMonitors().unwrap().into_iter().find(|m| m.id.eq_ignore_ascii_case(&monitorId)).unwrap();
    let tag = monitorId.trim_start_matches(['\\', '.']).to_ascii_lowercase();
    let before = gdiGrab(info.x, info.y, info.width as i32, info.height as i32);
    let grabs = [grab(&monitorId, CaptureMethod::Duplication, WgcFormat::Auto), grab(&monitorId, CaptureMethod::Wgc, WgcFormat::Fp16), grab(&monitorId, CaptureMethod::Wgc, WgcFormat::Bgra8), grab(&monitorId, CaptureMethod::Auto, WgcFormat::Auto)];
    let after = gdiGrab(info.x, info.y, info.width as i32, info.height as i32);
    let mask: Vec<bool> = (0..before.width * before.height).map(|i| {
        let (x, y) = (i % before.width, i / before.width);
        let (a, b) = (before.at(x, y), after.at(x, y));
        (0..3).all(|c| (a[c] as i32 - b[c] as i32).abs() <= 1)
    }).collect();
    let staticShare = mask.iter().filter(|&&m| m).count() as f64 / mask.len() as f64;
    println!("[{tag}] GDI reference {}x{}, static pixels {:.1}%", before.width, before.height, staticShare * 100.0);
    before.save(&format!("color_{tag}_gdi.png"));
    assert!(staticShare > 0.2, "only {:.1}% of {monitorId} stayed static between the GDI grabs; move animated windows away and rerun", staticShare * 100.0);
    for (i, (method, rgb)) in grabs.iter().enumerate() {
        let (mean, p99, bias, n) = compare(&before, rgb, &mask);
        println!("[{tag}] {method}: max-channel abs error vs GDI mean {mean:.2}, p99 {p99:.0}, bias R/G/B {:.2}/{:.2}/{:.2} over {n} static samples", bias[0], bias[1], bias[2]);
        rgb.save(&format!("color_{tag}_{i}.png"));
        assert!(mean < 6.0, "{method} differs from GDI by {mean:.2} on average");
    }
}
