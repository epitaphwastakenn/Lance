#![allow(dead_code)]

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use anyhow::{Context, Result};
use lance_capture::{Capture, CaptureEvent, CaptureSettings, CaptureStats};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11Device,
    ID3D11Texture2D,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadTimes};

pub static serial: Mutex<()> = Mutex::new(());

pub fn outDir() -> PathBuf {
    let dir = std::env::var_os("LANCE_TEST_OUT").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("lance-capture-test"));
    std::fs::create_dir_all(&dir).ok();
    dir
}

fn fileTimeHns(t: FILETIME) -> i64 {
    ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryProcessCycleTime(process: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
    fn QueryThreadCycleTime(thread: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
}

pub fn processCycles() -> u64 {
    let mut cycles = 0u64;
    unsafe { QueryProcessCycleTime(GetCurrentProcess().0, &mut cycles) };
    cycles
}

pub fn threadCycles() -> u64 {
    let mut cycles = 0u64;
    unsafe { QueryThreadCycleTime(GetCurrentThread().0, &mut cycles) };
    cycles
}

pub fn cycleHz() -> f64 {
    static hz: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *hz.get_or_init(|| {
        let start = Instant::now();
        let c0 = threadCycles();
        while start.elapsed().as_millis() < 200 {
            std::hint::spin_loop();
        }
        let c1 = threadCycles();
        (c1 - c0) as f64 / start.elapsed().as_secs_f64()
    })
}

pub fn processCpuHns() -> i64 {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) }.unwrap();
    fileTimeHns(k) + fileTimeHns(u)
}

pub fn threadCpuHns() -> i64 {
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetThreadTimes(GetCurrentThread(), &mut c, &mut e, &mut k, &mut u) }.unwrap();
    fileTimeHns(k) + fileTimeHns(u)
}

pub struct Nv12Image {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub uv: Vec<u8>,
}

impl Nv12Image {
    pub fn rgb(&self, x: u32, y: u32) -> [u8; 3] {
        let w = self.width as usize;
        let luma = self.y[y as usize * w + x as usize] as f32;
        let ci = (y as usize / 2) * w + (x as usize / 2) * 2;
        let cb = self.uv[ci] as f32 - 128.0;
        let cr = self.uv[ci + 1] as f32 - 128.0;
        let l = (luma - 16.0) * 255.0 / 219.0;
        let cb = cb * 255.0 / 224.0;
        let cr = cr * 255.0 / 224.0;
        let r = l + 1.5748 * cr;
        let g = l - 0.1873 * cb - 0.4681 * cr;
        let b = l + 1.8556 * cb;
        [r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8]
    }

    pub fn meanLuma(&self) -> f64 {
        self.y.iter().map(|&v| v as u64).sum::<u64>() as f64 / self.y.len() as f64
    }

    pub fn lumaStdDev(&self) -> f64 {
        let mean = self.meanLuma();
        (self.y.iter().map(|&v| (v as f64 - mean).powi(2)).sum::<f64>() / self.y.len() as f64).sqrt()
    }

    pub fn saveCrop(&self, name: &str, x0: u32, y0: u32, w: u32, h: u32) -> Result<PathBuf> {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                data.extend_from_slice(&self.rgb(x, y));
            }
        }
        let path = outDir().join(name);
        let writer = BufWriter::new(File::create(&path)?);
        let mut encoder = png::Encoder::new(writer, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut png = encoder.write_header()?;
        png.write_image_data(&data)?;
        Ok(path)
    }

    pub fn savePng(&self, name: &str, scale: u32) -> Result<PathBuf> {
        let scale = scale.max(1);
        let w = self.width / scale;
        let h = self.height / scale;
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                data.extend_from_slice(&self.rgb(x * scale, y * scale));
            }
        }
        let path = outDir().join(name);
        let writer = BufWriter::new(File::create(&path)?);
        let mut encoder = png::Encoder::new(writer, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut png = encoder.write_header()?;
        png.write_image_data(&data)?;
        Ok(path)
    }
}

pub fn snapshotTexture(device: &ID3D11Device, texture: &ID3D11Texture2D) -> Result<ID3D11Texture2D> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut desc) };
    desc.Usage = D3D11_USAGE_DEFAULT;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = 0;
    desc.MiscFlags = 0;
    let mut copy = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut copy)) }?;
    let copy = copy.context("no texture")?;
    let context = unsafe { device.GetImmediateContext() }?;
    unsafe { context.CopyResource(&copy, texture) };
    Ok(copy)
}

pub fn readNv12(device: &ID3D11Device, texture: &ID3D11Texture2D) -> Result<Nv12Image> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut desc) };
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    desc.MiscFlags = 0;
    let mut staging = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }?;
    let staging = staging.context("no staging")?;
    let context = unsafe { device.GetImmediateContext() }?;
    unsafe { context.CopyResource(&staging, texture) };
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }?;
    let pitch = mapped.RowPitch as usize;
    let (w, h) = (desc.Width as usize, desc.Height as usize);
    let base = mapped.pData as *const u8;
    let mut y = vec![0u8; w * h];
    let mut uv = vec![0u8; w * h / 2];
    unsafe {
        for row in 0..h {
            std::ptr::copy_nonoverlapping(base.add(row * pitch), y.as_mut_ptr().add(row * w), w);
        }
        let uvBase = base.add(pitch * h);
        for row in 0..h / 2 {
            std::ptr::copy_nonoverlapping(uvBase.add(row * pitch), uv.as_mut_ptr().add(row * w), w);
        }
        context.Unmap(&staging, 0);
    }
    Ok(Nv12Image { width: desc.Width, height: desc.Height, y, uv })
}

pub struct RunReport {
    pub method: String,
    pub size: (u32, u32),
    pub ticks: u64,
    pub wallSeconds: f64,
    pub stats: CaptureStats,
    pub spacingMin: i64,
    pub spacingMax: i64,
    pub spacingMean: f64,
    pub spacingOutliers: usize,
    pub sampledCpuPercentOfOneCore: f64,
    pub processCpuPercentOfOneCore: f64,
    pub processCpuPercentOfMachine: f64,
    pub threadCpuMicrosPerTick: f64,
    pub snapshots: Vec<Nv12Image>,
    pub formatChanges: u32,
}

impl RunReport {
    pub fn print(&self, label: &str) {
        println!(
            "[{label}] method={} size={}x{} ticks={} wall={:.2}s new={} repeated={} framesOut={} lateTicks={} recoveries={} formatChanges={} spacing min/mean/max={}/{:.1}/{} outliers(>5000hns)={} cpu(cycles)={:.3}% of one core ({:.4}% of machine) cpu(sampled GetProcessTimes)={:.3}% threadCpu/tick={:.1}us",
            self.method,
            self.size.0,
            self.size.1,
            self.ticks,
            self.wallSeconds,
            self.stats.newFrames,
            self.stats.repeatedFrames,
            self.stats.framesOut,
            self.stats.lateTicks,
            self.stats.recoveries,
            self.formatChanges,
            self.spacingMin,
            self.spacingMean,
            self.spacingMax,
            self.spacingOutliers,
            self.processCpuPercentOfOneCore,
            self.processCpuPercentOfMachine,
            self.sampledCpuPercentOfOneCore,
            self.threadCpuMicrosPerTick
        );
    }
}

pub fn run(settings: &CaptureSettings, seconds: f64, snapshotAt: &[u64]) -> Result<RunReport> {
    let mut capture = Capture::new(settings)?;
    let device = capture.device();
    let method = capture.methodName();
    let ticks = (seconds * settings.fps as f64).round() as u64;
    let expected = 10_000_000.0 / settings.fps as f64;
    let mut pts: Vec<i64> = Vec::with_capacity(ticks as usize);
    let mut copies = Vec::new();
    let mut formatChanges = 0;
    let hz = cycleHz();
    let sampled0 = processCpuHns();
    let cpu0 = processCycles();
    let thread0 = threadCycles();
    let start = Instant::now();
    let mut frameIndex = 0u64;
    while frameIndex < ticks {
        match capture.next()? {
            CaptureEvent::Frame(frame) => {
                pts.push(frame.ptsHns);
                if snapshotAt.contains(&frameIndex) {
                    copies.push(snapshotTexture(&device, &frame.texture)?);
                }
                frameIndex += 1;
            }
            CaptureEvent::FormatChanged { width, height } => {
                println!("format changed to {width}x{height}");
                formatChanges += 1;
            }
        }
    }
    let wall = start.elapsed().as_secs_f64();
    let sampled = (processCpuHns() - sampled0) as f64 / 1e7;
    let cpu = (processCycles() - cpu0) as f64 / hz;
    let threadCpu = (threadCycles() - thread0) as f64 / hz;
    let stats = capture.stats();
    let spacing: Vec<i64> = pts.windows(2).map(|w| w[1] - w[0]).collect();
    let outliers = spacing.iter().filter(|&&d| (d as f64 - expected).abs() > 5000.0).count();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let mut snapshots = Vec::new();
    for copy in &copies {
        snapshots.push(readNv12(&device, copy)?);
    }
    Ok(RunReport {
        method,
        size: capture.outputSize(),
        ticks,
        wallSeconds: wall,
        stats,
        spacingMin: spacing.iter().copied().min().unwrap_or(0),
        spacingMax: spacing.iter().copied().max().unwrap_or(0),
        spacingMean: spacing.iter().sum::<i64>() as f64 / spacing.len().max(1) as f64,
        spacingOutliers: outliers,
        sampledCpuPercentOfOneCore: sampled / wall * 100.0,
        processCpuPercentOfOneCore: cpu / wall * 100.0,
        processCpuPercentOfMachine: cpu / wall * 100.0 / cores,
        threadCpuMicrosPerTick: threadCpu * 1e6 / ticks as f64,
        snapshots,
        formatChanges,
    })
}

pub struct GpuSampler {
    child: std::process::Child,
    samples: std::sync::Arc<Mutex<Vec<(Instant, u32)>>>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl GpuSampler {
    pub fn start() -> Option<Self> {
        if std::env::var_os("LANCE_GPU").is_none() {
            return None;
        }
        let mut child = std::process::Command::new("nvidia-smi")
            .args(["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits", "-lms", "200"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take()?;
        let samples = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = samples.clone();
        let reader = std::thread::spawn(move || {
            use std::io::BufRead;
            for line in std::io::BufReader::new(stdout).lines().map_while(|l| l.ok()) {
                if let Ok(v) = line.trim().parse::<u32>() {
                    sink.lock().unwrap().push((Instant::now(), v));
                }
            }
        });
        Some(Self { child, samples, reader: Some(reader) })
    }

    pub fn mean(&self, from: Instant, to: Instant) -> (f64, usize) {
        let samples = self.samples.lock().unwrap();
        let picked: Vec<u32> = samples.iter().filter(|(t, _)| *t >= from && *t <= to).map(|(_, v)| *v).collect();
        (picked.iter().sum::<u32>() as f64 / picked.len().max(1) as f64, picked.len())
    }
}

impl Drop for GpuSampler {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

pub fn runWithGpu(label: &str, settings: &CaptureSettings, seconds: f64, snapshotAt: &[u64]) -> Result<RunReport> {
    let sampler = GpuSampler::start();
    if sampler.is_some() {
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    let idleStart = Instant::now();
    if sampler.is_some() {
        std::thread::sleep(std::time::Duration::from_secs(5));
    }
    let idleEnd = Instant::now();
    let report = run(settings, seconds, snapshotAt)?;
    let runEnd = Instant::now();
    if let Some(sampler) = &sampler {
        let (idle, idleCount) = sampler.mean(idleStart, idleEnd);
        let (busy, busyCount) = sampler.mean(idleEnd + std::time::Duration::from_millis(600), runEnd);
        println!("[{label}] nvidia-smi utilization.gpu: idle {idle:.1}% ({idleCount} samples) vs capturing {busy:.1}% ({busyCount} samples)");
    }
    Ok(report)
}
