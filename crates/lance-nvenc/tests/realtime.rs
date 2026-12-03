mod common;

use std::time::Duration;

use common::*;
use lance_ipc::{RateControl, RateControlMode, VideoCodec};
use lance_nvenc::{EncoderSettings, NvencEncoder};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

fn paced(codec: VideoCodec, rateControl: RateControl, seconds: u32, hz: f64) {
    let width = 2560;
    let height = 1440;
    let fps = 60u32;
    let gpu = nvidiaDevice().unwrap();
    let pool: Vec<ID3D11Texture2D> = (0..6).map(|_| createNv12(&gpu.device, width, height).unwrap()).collect();
    let mut up = Uploader::new(&gpu.device, width, height).unwrap();
    for (i, t) in pool.iter().enumerate() {
        drawPattern(&mut up.buffer, width, height, i as u32 * 10);
        up.upload(&gpu.context, t).unwrap();
    }
    let s = EncoderSettings { codec, width, height, fpsNum: fps, fpsDen: 1, rateControl, preset: 5, gopFrames: fps };
    let mut enc = NvencEncoder::new(&gpu.device, &s).unwrap();
    let frames = (seconds * fps) as usize;
    let qf = qpcFrequency();
    let period = qf / fps as i64;
    let mut cpuUs = Vec::with_capacity(frames);
    let mut wallUs = Vec::with_capacity(frames);
    let mut bytes = 0u64;
    let mut packets = 0usize;
    let mut late = 0usize;
    let cpu0 = processCpuHns();
    let cycles0 = processCycles();
    let start = qpc();
    for i in 0..frames {
        let deadline = start + i as i64 * period;
        loop {
            let now = qpc();
            if now >= deadline {
                if now - deadline > period / 2 {
                    late += 1;
                }
                break;
            }
            let remaining = (deadline - now) as f64 / qf as f64;
            std::thread::sleep(Duration::from_secs_f64(remaining));
        }
        let c0 = threadCycles();
        let q0 = qpc();
        let got = enc.encode(&pool[i % pool.len()], i as i64 * 166_667, false).unwrap();
        let q1 = qpc();
        let c1 = threadCycles();
        cpuUs.push((c1 - c0) as f64 / hz * 1e6);
        wallUs.push((q1 - q0) as f64 / qf as f64 * 1e6);
        for p in got {
            bytes += p.data.len() as u64;
            packets += 1;
        }
    }
    let end = qpc();
    let cpu1 = processCpuHns();
    let cycles1 = processCycles();
    for p in enc.flush().unwrap() {
        bytes += p.data.len() as u64;
        packets += 1;
    }
    let elapsed = (end - start) as f64 / qf as f64;
    let tickCpuSeconds = (cpu1 - cpu0) as f64 / 1e7;
    let cpuSeconds = (cycles1 - cycles0) as f64 / hz;
    let logical = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let c = stats(&mut cpuUs);
    let w = stats(&mut wallUs);
    println!("RESULT realtime {} {}x{}@{fps} {elapsed:.2}s {packets} pkts {:.1} Mbit/s late {late} | process CPU (cycle-based) {:.2}% of one core = {:.3}% of {} logical CPUs (tick-based GetProcessTimes {:.2}%) | encode() cpu mean {:.1} p50 {:.1} p99 {:.1} max {:.1} us | wall mean {:.1} p50 {:.1} p99 {:.1} max {:.1} us", enc.name(), width, height, bytes as f64 * 8.0 / elapsed / 1e6, cpuSeconds / elapsed * 100.0, cpuSeconds / elapsed / logical * 100.0, logical, tickCpuSeconds / elapsed * 100.0, c.mean, c.p50, c.p99, c.max, w.mean, w.p50, w.p99, w.max);
    assert_eq!(packets, frames);
}

#[test]
fn realtime1440p60() {
    let hz = tscHz();
    let vbr = RateControl { mode: RateControlMode::Vbr, bitrateKbps: 50_000, maxBitrateKbps: 75_000, quality: 20 };
    paced(VideoCodec::Hevc, vbr.clone(), 10, hz);
    paced(VideoCodec::Av1, vbr.clone(), 10, hz);
    paced(VideoCodec::H264, vbr, 10, hz);
}
