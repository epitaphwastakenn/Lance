mod common;

use std::sync::OnceLock;

use anyhow::Result;
use common::*;
use lance_ipc::{RateControl, RateControlMode, VideoCodec};
use lance_nvenc::{EncoderSettings, NvencEncoder};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

const width: u32 = 2560;
const height: u32 = 1440;
const fps: u32 = 60;

fn tsc() -> f64 {
    static hz: OnceLock<f64> = OnceLock::new();
    *hz.get_or_init(tscHz)
}

fn settings(codec: VideoCodec, mode: RateControlMode, gop: u32) -> EncoderSettings {
    let rateControl = match mode {
        RateControlMode::Vbr => RateControl { mode, bitrateKbps: 40_000, maxBitrateKbps: 60_000, quality: 20 },
        RateControlMode::Cqp => RateControl { mode, bitrateKbps: 0, maxBitrateKbps: 0, quality: 24 },
        RateControlMode::ConstQuality => RateControl { mode, bitrateKbps: 0, maxBitrateKbps: 80_000, quality: 23 },
    };
    EncoderSettings { codec, width, height, fpsNum: fps, fpsDen: 1, rateControl, preset: 5, gopFrames: gop }
}

struct Outcome { keyframes: Vec<usize>, packets: usize, bytes: u64, cpuUs: Vec<f64>, wallUs: Vec<f64>, path: std::path::PathBuf, ptsOk: bool, name: String, seqHeader: Vec<u8> }

fn run(label: &str, s: &EncoderSettings, frames: usize, schedule: &dyn Fn(usize) -> (usize, bool), poolSize: usize, uploadEach: bool) -> Result<Outcome> {
    let gpu = nvidiaDevice()?;
    let pool: Vec<ID3D11Texture2D> = (0..poolSize).map(|_| createNv12(&gpu.device, s.width, s.height)).collect::<Result<_>>()?;
    let mut up = Uploader::new(&gpu.device, s.width, s.height)?;
    if !uploadEach {
        for (i, t) in pool.iter().enumerate() {
            drawPattern(&mut up.buffer, s.width, s.height, i as u32 * 10);
            up.upload(&gpu.context, t)?;
        }
    }
    let mut enc = NvencEncoder::new(&gpu.device, s)?;
    let seqHeader = enc.sequenceHeader()?;
    let path = outDir().join(format!("{label}.{}", extension(s.codec)));
    let mut out = StreamWriter::create(&path, s.codec, s.width, s.height, fps)?;
    let hz = tsc();
    let qf = qpcFrequency() as f64;
    let mut cpuUs = Vec::with_capacity(frames);
    let mut wallUs = Vec::with_capacity(frames);
    let mut keyframes = Vec::new();
    let mut packets = 0usize;
    let mut bytes = 0u64;
    let mut ptsOk = true;
    let frameHns = 10_000_000i64 / fps as i64;
    let mut handle = |p: lance_nvenc::EncodedPacket, out: &mut StreamWriter| -> Result<()> {
        if p.ptsHns != packets as i64 * frameHns {
            ptsOk = false;
        }
        if p.keyframe {
            keyframes.push(packets);
        }
        bytes += p.data.len() as u64;
        out.write(&p.data)?;
        packets += 1;
        Ok(())
    };
    for i in 0..frames {
        let (texIndex, forceIdr) = schedule(i);
        let tex = &pool[texIndex % poolSize];
        if uploadEach {
            drawPattern(&mut up.buffer, s.width, s.height, i as u32);
            up.upload(&gpu.context, tex)?;
        }
        let c0 = threadCycles();
        let q0 = qpc();
        let got = enc.encode(tex, i as i64 * frameHns, forceIdr)?;
        let q1 = qpc();
        let c1 = threadCycles();
        cpuUs.push((c1 - c0) as f64 / hz * 1e6);
        wallUs.push((q1 - q0) as f64 / qf * 1e6);
        for p in got {
            handle(p, &mut out)?;
        }
    }
    for p in enc.flush()? {
        handle(p, &mut out)?;
    }
    out.finish()?;
    let name = enc.name();
    drop(enc);
    Ok(Outcome { keyframes, packets, bytes, cpuUs, wallUs, path, ptsOk, name, seqHeader })
}

fn verify(label: &str, s: &EncoderSettings, o: &Outcome, frames: usize, expectedKeys: &[usize]) {
    let probe = probe(&o.path, s.codec, fps).expect("probe");
    let mut cpu = o.cpuUs.clone();
    let mut wall = o.wallUs.clone();
    let c = stats(&mut cpu);
    let w = stats(&mut wall);
    let mbps = o.bytes as f64 * 8.0 / (frames as f64 / fps as f64) / 1e6;
    println!("RESULT {label}: {} | {} pkts, {} keys {:?}..., {:.1} Mbit/s | ffprobe {} {}x{} {} pkts {} decoded keys {:?}... | encode() cpu mean {:.1} p50 {:.1} p99 {:.1} max {:.1} us | wall mean {:.1} p50 {:.1} p99 {:.1} max {:.1} us | errors: '{}'", o.name, o.packets, o.keyframes.len(), &o.keyframes[..o.keyframes.len().min(6)], mbps, probe.codecName, probe.width, probe.height, probe.packets, probe.decodedFrames, &probe.keyframes[..probe.keyframes.len().min(6)], c.mean, c.p50, c.p99, c.max, w.mean, w.p50, w.p99, w.max, probe.decodeErrors);
    assert!(!o.seqHeader.is_empty(), "{label}: empty sequence header");
    assert!(probe.decodeErrors.is_empty(), "{label}: decode errors: {}", probe.decodeErrors);
    assert_eq!(o.packets, frames, "{label}: encoder packet count");
    assert!(o.ptsOk, "{label}: pts did not pass through in order");
    assert_eq!(probe.width, s.width, "{label}: width");
    assert_eq!(probe.height, s.height, "{label}: height");
    assert_eq!(probe.decodedFrames, frames, "{label}: decoded frame count");
    assert_eq!(probe.packets, frames, "{label}: demuxed packet count");
    assert_eq!(o.keyframes, expectedKeys, "{label}: encoder keyframe flags");
    assert_eq!(probe.keyframes, expectedKeys, "{label}: ffprobe keyframes");
}

fn matrix(codec: VideoCodec, mode: RateControlMode) {
    let gop = 60u32;
    let frames = 300usize;
    let s = settings(codec, mode, gop);
    let label = format!("{:?}-{:?}", codec, mode).to_lowercase();
    let o = run(&label, &s, frames, &|i| (i, false), 6, true).expect("encode run");
    let expected: Vec<usize> = (0..frames).step_by(gop as usize).collect();
    verify(&label, &s, &o, frames, &expected);
    if mode == RateControlMode::Vbr {
        let mbps = o.bytes as f64 * 8.0 / (frames as f64 / fps as f64) / 1e6;
        assert!(mbps < s.rateControl.maxBitrateKbps as f64 / 1000.0 * 1.15, "{label}: bitrate {mbps:.1} Mbit/s exceeds max");
    }
}

#[test]
fn availability() {
    assert!(NvencEncoder::isAvailable(), "NVENC not available");
    let (major, minor) = NvencEncoder::maxSupportedApiVersion().unwrap();
    println!("RESULT driver max NVENC API {major}.{minor}");
    assert!((major, minor) >= (13, 1));
    let gpu = nvidiaDevice().unwrap();
    let codecs = NvencEncoder::supportedCodecs(&gpu.device).unwrap();
    println!("RESULT adapter '{}' codecs {:?}", gpu.adapterName, codecs);
    assert!(codecs.contains(&VideoCodec::H264) && codecs.contains(&VideoCodec::Hevc) && codecs.contains(&VideoCodec::Av1));
}

#[test]
fn h264Vbr() { matrix(VideoCodec::H264, RateControlMode::Vbr); }
#[test]
fn h264Cqp() { matrix(VideoCodec::H264, RateControlMode::Cqp); }
#[test]
fn h264Cq() { matrix(VideoCodec::H264, RateControlMode::ConstQuality); }
#[test]
fn hevcVbr() { matrix(VideoCodec::Hevc, RateControlMode::Vbr); }
#[test]
fn hevcCqp() { matrix(VideoCodec::Hevc, RateControlMode::Cqp); }
#[test]
fn hevcCq() { matrix(VideoCodec::Hevc, RateControlMode::ConstQuality); }
#[test]
fn av1Vbr() { matrix(VideoCodec::Av1, RateControlMode::Vbr); }
#[test]
fn av1Cqp() { matrix(VideoCodec::Av1, RateControlMode::Cqp); }
#[test]
fn av1Cq() { matrix(VideoCodec::Av1, RateControlMode::ConstQuality); }

#[test]
fn repeatSameTexture() {
    for codec in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1] {
        let s = settings(codec, RateControlMode::Vbr, 60);
        let label = format!("{codec:?}-repeat").to_lowercase();
        let frames = 180usize;
        let o = run(&label, &s, frames, &|i| (i / 4, false), 6, false).expect("repeat run");
        let expected: Vec<usize> = (0..frames).step_by(60).collect();
        verify(&label, &s, &o, frames, &expected);
    }
}

#[test]
fn forceIdr() {
    for codec in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1] {
        let s = settings(codec, RateControlMode::Vbr, 120);
        let label = format!("{codec:?}-forceidr").to_lowercase();
        let frames = 300usize;
        let forced = [37usize, 100, 201];
        let o = run(&label, &s, frames, &|i| (i, forced.contains(&i)), 6, false).expect("forceIdr run");
        println!("RESULT {label} keyframes {:?}", o.keyframes);
        for f in forced {
            assert!(o.keyframes.contains(&f), "{label}: forced IDR at {f} missing: {:?}", o.keyframes);
        }
        assert!(o.keyframes.contains(&0));
        let probe = probe(&o.path, s.codec, fps).unwrap();
        assert!(probe.decodeErrors.is_empty(), "{label}: {}", probe.decodeErrors);
        assert_eq!(probe.decodedFrames, frames);
        assert_eq!(probe.keyframes, o.keyframes, "{label}: ffprobe keyframes differ");
    }
}

#[test]
fn sequenceHeaders() {
    for codec in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1] {
        let gpu = nvidiaDevice().unwrap();
        let enc = NvencEncoder::new(&gpu.device, &settings(codec, RateControlMode::Vbr, 60)).unwrap();
        let h = enc.sequenceHeader().unwrap();
        println!("RESULT {codec:?} sequenceHeader {} bytes: {:02x?}", h.len(), &h[..h.len().min(24)]);
        match codec {
            VideoCodec::H264 => {
                assert!(h.starts_with(&[0, 0, 0, 1, 0x67]) || h.starts_with(&[0, 0, 1, 0x67]));
                assert!(h.windows(4).any(|w| w == [0, 0, 1, 0x68]));
            }
            VideoCodec::Hevc => {
                assert!(h.windows(5).any(|w| w == [0, 0, 1, 0x40, 0x01]));
                assert!(h.windows(5).any(|w| w == [0, 0, 1, 0x42, 0x01]));
                assert!(h.windows(5).any(|w| w == [0, 0, 1, 0x44, 0x01]));
            }
            VideoCodec::Av1 => assert_eq!((h[0] >> 3) & 0xF, 1, "first OBU must be a sequence header"),
        }
    }
}

#[test]
fn manyTexturesAndBadInput() {
    let gpu = nvidiaDevice().unwrap();
    let s = settings(VideoCodec::Hevc, RateControlMode::Vbr, 60);
    let mut enc = NvencEncoder::new(&gpu.device, &s).unwrap();
    let pool: Vec<ID3D11Texture2D> = (0..24).map(|_| createNv12(&gpu.device, width, height).unwrap()).collect();
    let mut packets = 0;
    for round in 0..3 {
        for (i, t) in pool.iter().enumerate() {
            packets += enc.encode(t, (round * 24 + i) as i64, false).unwrap().len();
        }
    }
    packets += enc.flush().unwrap().len();
    assert_eq!(packets, 72);
    let small = createNv12(&gpu.device, 1280, 720).unwrap();
    let err = enc.encode(&small, 0, false).unwrap_err();
    println!("RESULT wrong-size error: {err:#}");
    let more = enc.encode(&pool[0], 100, true).unwrap();
    assert!(more.is_empty());
    let last = enc.flush().unwrap();
    assert_eq!(last.len(), 1);
    assert!(last[0].keyframe);
}

#[test]
fn encodeOnOtherThreadContent() {
    let (w, h) = (1280u32, 720u32);
    let gpu = nvidiaDevice().unwrap();
    let mut s = settings(VideoCodec::Hevc, RateControlMode::Vbr, 30);
    s.width = w;
    s.height = h;
    s.rateControl.bitrateKbps = 30_000;
    s.rateControl.maxBitrateKbps = 45_000;
    let enc = NvencEncoder::new(&gpu.device, &s).unwrap();
    let pool: Vec<ID3D11Texture2D> = (0..6).map(|_| createNv12(&gpu.device, w, h).unwrap()).collect();
    let mut up = Uploader::new(&gpu.device, w, h).unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel::<(ID3D11Texture2D, i64)>(2);
    let worker = std::thread::spawn(move || {
        let mut enc = enc;
        let path = outDir().join("hevc-thread.hevc");
        let mut out = StreamWriter::create(&path, VideoCodec::Hevc, w, h, fps).unwrap();
        let mut keys = Vec::new();
        let mut n = 0usize;
        while let Ok((tex, pts)) = rx.recv() {
            for p in enc.encode(&tex, pts, false).unwrap() {
                if p.keyframe { keys.push(n); }
                out.write(&p.data).unwrap();
                n += 1;
            }
        }
        for p in enc.flush().unwrap() {
            if p.keyframe { keys.push(n); }
            out.write(&p.data).unwrap();
            n += 1;
        }
        out.finish().unwrap();
        (path, n, keys)
    });
    let refPath = outDir().join("hevc-thread-ref.yuv");
    let mut reference = std::io::BufWriter::new(std::fs::File::create(&refPath).unwrap());
    for i in 0..120usize {
        let tex = &pool[i % pool.len()];
        drawPattern(&mut up.buffer, w, h, i as u32);
        up.upload(&gpu.context, tex).unwrap();
        std::io::Write::write_all(&mut reference, &up.buffer).unwrap();
        tx.send((tex.clone(), i as i64 * 166_667)).unwrap();
    }
    drop(tx);
    drop(reference);
    let (path, n, keys) = worker.join().unwrap();
    let probe = probe(&path, VideoCodec::Hevc, fps).unwrap();
    let psnr = std::process::Command::new(ffmpegDir().join("ffmpeg.exe")).args(["-hide_banner", "-v", "error", "-framerate", "60", "-i"]).arg(&path).args(["-f", "rawvideo", "-pix_fmt", "nv12", "-s", &format!("{w}x{h}"), "-framerate", "60", "-i"]).arg(&refPath).args(["-lavfi", "[1:v]setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709[r];[0:v][r]psnr=stats_file=-", "-f", "null", "-"]).output().unwrap();
    let stats = String::from_utf8_lossy(&psnr.stdout).to_string();
    let perFrame: Vec<f64> = stats.lines().filter_map(|l| l.split_whitespace().find_map(|t| t.strip_prefix("psnr_avg:")).and_then(|v| v.parse().ok())).collect();
    let minPsnr = perFrame.iter().cloned().fold(f64::INFINITY, f64::min);
    let meanPsnr = perFrame.iter().sum::<f64>() / perFrame.len().max(1) as f64;
    std::fs::remove_file(&refPath).ok();
    println!("RESULT hevc-thread 720p: {n} pkts keys {keys:?} decoded {} errors '{}' psnr frames {} mean {meanPsnr:.2} dB min {minPsnr:.2} dB", probe.decodedFrames, probe.decodeErrors, perFrame.len());
    assert_eq!(n, 120);
    assert_eq!(keys, vec![0, 30, 60, 90]);
    assert!(probe.decodeErrors.is_empty());
    assert_eq!(probe.decodedFrames, 120);
    assert_eq!(perFrame.len(), 120);
    assert!(minPsnr > 30.0, "content mismatch: min PSNR {minPsnr:.2} dB");
}
