#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use lance_ipc::VideoCodec;
use windows::Win32::Foundation::{FILETIME, HMODULE};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessTimes};
use windows::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};

pub struct Gpu { pub device: ID3D11Device, pub context: ID3D11DeviceContext, pub adapterName: String }

pub fn nvidiaDevice() -> Result<Gpu> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }?;
    let mut i = 0;
    loop {
        let adapter = unsafe { factory.EnumAdapters1(i) }.context("no NVIDIA adapter found")?;
        let desc = unsafe { adapter.GetDesc1() }?;
        i += 1;
        if desc.VendorId != 0x10DE {
            continue;
        }
        let name = String::from_utf16_lossy(&desc.Description).trim_end_matches('\0').to_string();
        let mut device = None;
        let mut context = None;
        let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        unsafe { D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, Some(&levels), D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) }?;
        let device: ID3D11Device = device.context("no device")?;
        let context: ID3D11DeviceContext = context.context("no context")?;
        if let Ok(mt) = windows::core::Interface::cast::<ID3D11Multithread>(&context) {
            unsafe { let _ = mt.SetMultithreadProtected(true); }
        }
        return Ok(Gpu { device, context, adapterName: name });
    }
}

pub fn createNv12(device: &ID3D11Device, width: u32, height: u32) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, CPUAccessFlags: 0, MiscFlags: 0 };
    let mut tex = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }?;
    tex.context("CreateTexture2D returned null")
}

pub struct Uploader { staging: ID3D11Texture2D, width: u32, height: u32, pub buffer: Vec<u8> }

impl Uploader {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC { Width: width, Height: height, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, MiscFlags: 0 };
        let mut tex = None;
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut tex)) }?;
        Ok(Self { staging: tex.context("staging")?, width, height, buffer: vec![0; (width * height * 3 / 2) as usize] })
    }

    pub fn upload(&self, context: &ID3D11DeviceContext, target: &ID3D11Texture2D) -> Result<()> {
        let w = self.width as usize;
        let h = self.height as usize;
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { context.Map(&self.staging, 0, D3D11_MAP_WRITE, 0, Some(&mut mapped)) }?;
        let pitch = mapped.RowPitch as usize;
        unsafe {
            let base = mapped.pData as *mut u8;
            for y in 0..h {
                std::ptr::copy_nonoverlapping(self.buffer.as_ptr().add(y * w), base.add(y * pitch), w);
            }
            let uvBase = base.add(pitch * h);
            for y in 0..h / 2 {
                std::ptr::copy_nonoverlapping(self.buffer.as_ptr().add(w * h + y * w), uvBase.add(y * pitch), w);
            }
            context.Unmap(&self.staging, 0);
            context.CopyResource(target, &self.staging);
        }
        Ok(())
    }
}

fn hash(x: u32, y: u32, f: u32) -> u32 {
    let mut v = x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663) ^ f.wrapping_mul(83492791);
    v ^= v >> 13;
    v = v.wrapping_mul(0x5bd1e995);
    v ^ (v >> 15)
}

pub fn drawPattern(buf: &mut [u8], width: u32, height: u32, frame: u32) {
    let w = width as usize;
    let h = height as usize;
    let f = frame as usize;
    for y in 0..h {
        let row = &mut buf[y * w..(y + 1) * w];
        for (x, p) in row.iter_mut().enumerate() {
            *p = 16 + ((x + y + f * 6) % 220) as u8;
        }
    }
    let bx = (f * 13) % (w - 256);
    let by = (f * 7) % (h - 256);
    for y in by..by + 256 {
        buf[y * w + bx..y * w + bx + 256].fill(235);
    }
    let nx = w - 512;
    for y in 64..448 {
        for x in nx..nx + 384 {
            buf[y * w + x] = 16 + (hash(x as u32, y as u32, frame) % 220) as u8;
        }
    }
    let uv = &mut buf[w * h..];
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            uv[y * w + x * 2] = (96 + (x * 2 + f * 3) % 64) as u8;
            uv[y * w + x * 2 + 1] = (96 + (y * 2 + f) % 64) as u8;
        }
    }
}

pub fn ffmpegDir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("third_party").join("ffmpeg").join("bin")
}

pub fn outDir() -> PathBuf {
    let dir = std::env::var_os("LANCE_TEST_OUT").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("lance-nvenc"));
    std::fs::create_dir_all(&dir).ok();
    dir
}

pub fn extension(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::H264 => "h264",
        VideoCodec::Hevc => "hevc",
        VideoCodec::Av1 => "ivf",
    }
}

pub struct StreamWriter { file: std::io::BufWriter<std::fs::File>, codec: VideoCodec, frames: u32 }

impl StreamWriter {
    pub fn create(path: &Path, codec: VideoCodec, width: u32, height: u32, fps: u32) -> Result<Self> {
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        if codec == VideoCodec::Av1 {
            let mut h = Vec::with_capacity(32);
            h.extend_from_slice(b"DKIF");
            h.extend_from_slice(&0u16.to_le_bytes());
            h.extend_from_slice(&32u16.to_le_bytes());
            h.extend_from_slice(b"AV01");
            h.extend_from_slice(&(width as u16).to_le_bytes());
            h.extend_from_slice(&(height as u16).to_le_bytes());
            h.extend_from_slice(&fps.to_le_bytes());
            h.extend_from_slice(&1u32.to_le_bytes());
            h.extend_from_slice(&0u32.to_le_bytes());
            h.extend_from_slice(&0u32.to_le_bytes());
            file.write_all(&h)?;
        }
        Ok(Self { file, codec, frames: 0 })
    }

    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        if self.codec == VideoCodec::Av1 {
            self.file.write_all(&(data.len() as u32).to_le_bytes())?;
            self.file.write_all(&(self.frames as u64).to_le_bytes())?;
        }
        self.file.write_all(data)?;
        self.frames += 1;
        Ok(())
    }

    pub fn finish(mut self) -> Result<()> {
        self.file.flush()?;
        if self.codec == VideoCodec::Av1 {
            let mut f = self.file.into_inner()?;
            use std::io::{Seek, SeekFrom};
            f.seek(SeekFrom::Start(24))?;
            f.write_all(&self.frames.to_le_bytes())?;
        }
        Ok(())
    }
}

pub struct Probe { pub codecName: String, pub width: u32, pub height: u32, pub packets: usize, pub keyframes: Vec<usize>, pub decodedFrames: usize, pub decodeErrors: String }

pub fn probe(path: &Path, codec: VideoCodec, fps: u32) -> Result<Probe> {
    let dir = ffmpegDir();
    let mut inputArgs: Vec<String> = Vec::new();
    if codec != VideoCodec::Av1 {
        inputArgs.extend(["-framerate".to_string(), fps.to_string()]);
    }
    let decode = Command::new(dir.join("ffmpeg.exe")).args(["-hide_banner", "-v", "error"]).args(&inputArgs).arg("-i").arg(path).args(["-f", "null", "-"]).output()?;
    let decodeErrors = String::from_utf8_lossy(&decode.stderr).trim().to_string();
    if !decode.status.success() && decodeErrors.is_empty() {
        bail!("ffmpeg exited with {}", decode.status);
    }
    let stream = Command::new(dir.join("ffprobe.exe")).args(["-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=codec_name,width,height,nb_read_frames", "-of", "default=nw=1"]).args(&inputArgs).arg(path).output()?;
    let text = String::from_utf8_lossy(&stream.stdout).to_string();
    let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(&format!("{k}="))).unwrap_or("").trim().to_string();
    let packets = Command::new(dir.join("ffprobe.exe")).args(["-v", "error", "-select_streams", "v:0", "-show_entries", "packet=flags", "-of", "csv=p=0"]).args(&inputArgs).arg(path).output()?;
    let flags = String::from_utf8_lossy(&packets.stdout).to_string();
    let lines: Vec<&str> = flags.lines().filter(|l| !l.trim().is_empty()).collect();
    let keyframes = lines.iter().enumerate().filter(|(_, l)| l.starts_with('K')).map(|(i, _)| i).collect();
    Ok(Probe { codecName: field("codec_name"), width: field("width").parse().unwrap_or(0), height: field("height").parse().unwrap_or(0), packets: lines.len(), keyframes, decodedFrames: field("nb_read_frames").parse().unwrap_or(0), decodeErrors })
}

pub fn qpc() -> i64 {
    let mut v = 0;
    unsafe { let _ = QueryPerformanceCounter(&mut v); }
    v
}

pub fn qpcFrequency() -> i64 {
    let mut v = 0;
    unsafe { let _ = QueryPerformanceFrequency(&mut v); }
    v
}

pub fn threadCycles() -> u64 {
    let mut v = 0;
    unsafe { let _ = QueryThreadCycleTime(GetCurrentThread(), &mut v); }
    v
}

pub fn processCycles() -> u64 {
    let mut v = 0;
    unsafe { let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut v); }
    v
}

pub fn tscHz() -> f64 {
    let f = qpcFrequency() as f64;
    let q0 = qpc();
    let c0 = unsafe { core::arch::x86_64::_rdtsc() };
    std::thread::sleep(std::time::Duration::from_millis(200));
    let q1 = qpc();
    let c1 = unsafe { core::arch::x86_64::_rdtsc() };
    (c1 - c0) as f64 / ((q1 - q0) as f64 / f)
}

pub fn processCpuHns() -> i64 {
    let mut c = FILETIME::default();
    let mut e = FILETIME::default();
    let mut k = FILETIME::default();
    let mut u = FILETIME::default();
    unsafe { let _ = GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u); }
    let t = |f: FILETIME| ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64;
    t(k) + t(u)
}

pub struct Stats { pub mean: f64, pub p50: f64, pub p99: f64, pub max: f64 }

pub fn stats(values: &mut [f64]) -> Stats {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = values.len().max(1);
    let pick = |p: f64| values[((n as f64 - 1.0) * p).round() as usize];
    Stats { mean: values.iter().sum::<f64>() / n as f64, p50: pick(0.5), p99: pick(0.99), max: values[n - 1] }
}
