mod common;

use std::io::Read;
use std::path::PathBuf;
use std::process::Command;

use common::*;
use lance_ipc::{RateControl, RateControlMode, VideoCodec};
use lance_nvenc::{EncoderSettings, NvencEncoder};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

fn psnr(encoded: &PathBuf, codec: VideoCodec, source: &PathBuf, width: u32, height: u32) -> (f64, f64) {
    let mut cmd = Command::new(ffmpegDir().join("ffmpeg.exe"));
    cmd.args(["-hide_banner", "-v", "error"]);
    if codec != VideoCodec::Av1 {
        cmd.args(["-framerate", "60"]);
    }
    cmd.arg("-i").arg(encoded).args(["-f", "rawvideo", "-pix_fmt", "nv12", "-s", &format!("{width}x{height}"), "-framerate", "60", "-i"]).arg(source).args(["-lavfi", "[1:v]setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709[r];[0:v][r]psnr=stats_file=-", "-f", "null", "-"]);
    let out = cmd.output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let values = |key: &str| -> Vec<f64> { text.lines().filter_map(|l| l.split_whitespace().find_map(|t| t.strip_prefix(key)).and_then(|v| v.parse().ok())).collect() };
    let y = values("psnr_y:");
    let avg = values("psnr_avg:");
    (y.iter().sum::<f64>() / y.len().max(1) as f64, avg.iter().cloned().fold(f64::INFINITY, f64::min))
}

#[test]
#[ignore]
fn rateDistortion() {
    let source = PathBuf::from(std::env::var("LANCE_RD_SOURCE").expect("set LANCE_RD_SOURCE to a raw NV12 2560x1440 clip"));
    let (width, height) = (2560u32, 1440u32);
    let frameBytes = (width * height * 3 / 2) as usize;
    let frames = (std::fs::metadata(&source).unwrap().len() as usize / frameBytes).min(600);
    let gpu = nvidiaDevice().unwrap();
    let pool: Vec<ID3D11Texture2D> = (0..6).map(|_| createNv12(&gpu.device, width, height).unwrap()).collect();
    let mut up = Uploader::new(&gpu.device, width, height).unwrap();
    for codec in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Av1] {
        for preset in std::env::var("LANCE_RD_PRESETS").map(|v| v.split(',').filter_map(|p| p.parse().ok()).collect::<Vec<u8>>()).unwrap_or(vec![4, 5, 7]) {
            for mbps in [20u32, 35, 50, 70] {
                if preset != 5 && mbps != 35 {
                    continue;
                }
                let rateControl = RateControl { mode: RateControlMode::Vbr, bitrateKbps: mbps * 1000, maxBitrateKbps: mbps * 1500, quality: 20 };
                let s = EncoderSettings { codec, width, height, fpsNum: 60, fpsDen: 1, rateControl, preset, gopFrames: 60 };
                let mut enc = NvencEncoder::new(&gpu.device, &s).unwrap();
                let path = outDir().join(format!("rd-{codec:?}-p{preset}-{mbps}.{}", extension(codec)).to_lowercase());
                let mut out = StreamWriter::create(&path, codec, width, height, 60).unwrap();
                let mut file = std::io::BufReader::new(std::fs::File::open(&source).unwrap());
                let mut bytes = 0u64;
                for i in 0..frames {
                    file.read_exact(&mut up.buffer).unwrap();
                    let tex = &pool[i % pool.len()];
                    up.upload(&gpu.context, tex).unwrap();
                    for p in enc.encode(tex, i as i64 * 166_667, false).unwrap() {
                        bytes += p.data.len() as u64;
                        out.write(&p.data).unwrap();
                    }
                }
                for p in enc.flush().unwrap() {
                    bytes += p.data.len() as u64;
                    out.write(&p.data).unwrap();
                }
                out.finish().unwrap();
                drop(enc);
                let (y, minAvg) = psnr(&path, codec, &source, width, height);
                println!("RESULT rd {:?} P{preset} target {mbps} Mbit/s -> actual {:.1} Mbit/s, PSNR-Y {y:.2} dB, worst-frame PSNR {minAvg:.2} dB", codec, bytes as f64 * 8.0 / (frames as f64 / 60.0) / 1e6);
            }
        }
    }
}
