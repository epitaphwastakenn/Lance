mod common;

use common::serial;
use lance_capture::{Capture, CaptureEvent, CaptureSettings};
use lance_ipc::CaptureMethod;
use windows::Win32::Graphics::Direct3D11::{D3D11_QUERY_DATA_TIMESTAMP_DISJOINT, D3D11_QUERY_DESC, D3D11_QUERY_TIMESTAMP, D3D11_QUERY_TIMESTAMP_DISJOINT, ID3D11Device, ID3D11Query};

fn query(device: &ID3D11Device, kind: windows::Win32::Graphics::Direct3D11::D3D11_QUERY) -> ID3D11Query {
    let mut q = None;
    unsafe { device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q)) }.unwrap();
    q.unwrap()
}

fn measure(label: &str, monitorId: &str, method: CaptureMethod, outputHeight: u32) {
    let settings = CaptureSettings { monitorId: monitorId.into(), method, fps: 60, outputHeight, captureCursor: false };
    let mut capture = Capture::new(&settings).unwrap();
    let device = capture.device();
    let context = unsafe { device.GetImmediateContext() }.unwrap();
    let ticks = 180;
    let mut sets = Vec::with_capacity(ticks);
    for _ in 0..ticks {
        let disjoint = query(&device, D3D11_QUERY_TIMESTAMP_DISJOINT);
        let start = query(&device, D3D11_QUERY_TIMESTAMP);
        let end = query(&device, D3D11_QUERY_TIMESTAMP);
        std::thread::sleep(std::time::Duration::from_millis(18));
        unsafe {
            context.Begin(&disjoint);
            context.End(&start);
        }
        let isNew = match capture.next().unwrap() {
            CaptureEvent::Frame(f) => !f.isRepeat,
            CaptureEvent::FormatChanged { .. } => false,
        };
        unsafe {
            context.End(&end);
            context.End(&disjoint);
        }
        sets.push((disjoint, start, end, isNew));
    }
    unsafe { context.Flush() };
    std::thread::sleep(std::time::Duration::from_millis(200));
    let mut newTimes = Vec::new();
    for (disjoint, start, end, isNew) in &sets {
        let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
        let mut t0 = 0u64;
        let mut t1 = 0u64;
        unsafe {
            let _ = context.GetData(disjoint, Some((&raw mut d).cast()), size_of::<D3D11_QUERY_DATA_TIMESTAMP_DISJOINT>() as u32, 0);
            let _ = context.GetData(start, Some((&raw mut t0).cast()), 8, 0);
            let _ = context.GetData(end, Some((&raw mut t1).cast()), 8, 0);
        }
        if *isNew && d.Frequency > 0 && !d.Disjoint.as_bool() && t1 > t0 && t0 > 0 {
            newTimes.push((t1 - t0) as f64 * 1e6 / d.Frequency as f64);
        }
    }
    newTimes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = newTimes.iter().sum::<f64>() / newTimes.len().max(1) as f64;
    let median = newTimes.get(newTimes.len() / 2).copied().unwrap_or(0.0);
    let p95 = newTimes.get(newTimes.len() * 95 / 100).copied().unwrap_or(0.0);
    println!("[{label}] {} {}x{}: GPU time per converted frame over {} samples: mean {mean:.1} us, median {median:.1} us, p95 {p95:.1} us", capture.methodName(), capture.outputSize().0, capture.outputSize().1, newTimes.len());
}

#[test]
#[ignore]
fn gpuTimePerFrame() {
    let _guard = serial.lock();
    measure("dda_display1", r"\\.\DISPLAY1", CaptureMethod::Duplication, 0);
    measure("dda_display1_1080p", r"\\.\DISPLAY1", CaptureMethod::Duplication, 1080);
    measure("dda_display2_sdr", r"\\.\DISPLAY2", CaptureMethod::Duplication, 0);
    measure("wgc_display1", r"\\.\DISPLAY1", CaptureMethod::Wgc, 0);
    measure("wgc_display1_1080p", r"\\.\DISPLAY1", CaptureMethod::Wgc, 1080);
}
