use std::io::Write;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use lance_capture::{Capture, CaptureEvent, CaptureSettings, CaptureTuning, DdaFormats, WgcFormat};
use lance_ipc::{CaptureMethod, RateControl, RateControlMode, VideoCodec};
use lance_nvenc::{EncoderSettings, NvencEncoder};
use windows::Win32::Graphics::Direct3D11::{D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Device, ID3D11Texture2D};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryProcessCycleTime(process: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
    fn QueryThreadCycleTime(thread: *mut core::ffi::c_void, cycles: *mut u64) -> i32;
}

struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("[{}] {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

static stderrLog: StderrLog = StderrLog;

struct Args {
    verbose: bool,
    method: CaptureMethod,
    monitor: String,
    fps: u32,
    seconds: f64,
    height: u32,
    codec: Option<VideoCodec>,
    bitrate: u32,
    cursor: bool,
    idle: bool,
    snapshot: Option<String>,
    tuning: CaptureTuning,
    windowClass: Option<String>,
    probe: bool,
    encodeOnly: bool,
    boost: Option<i32>,
    snapEvery: f64,
    snapDir: Option<String>,
    pauseOnMs: u64,
    pauseOffMs: u64,
    delayMs: u64,
}

fn usage() -> ! {
    eprintln!("capturerun [--method auto|dda|wgc] [--monitor DISPLAYn] [--fps 60] [--seconds 0=forever] [--height 0] [--codec hevc|h264|av1|none] [--bitrate kbps] [--cursor] [--idle] [--snapshot out.png] [--wgc-format auto|bgra|fp16] [--wgc-buffers N] [--wgc-create] [--wgc-border] [--wgc-dirty] [--dda-formats both|bgra|fp16] [--dda-every N] [--snap-every S --snap-dir DIR] [--pause ONMS,OFFMS] [--delay-ms MS] [--verbose]");
    std::process::exit(2)
}

fn parseArgs() -> Args {
    let mut a = Args { verbose: false, method: CaptureMethod::Auto, monitor: String::new(), fps: 60, seconds: 0.0, height: 0, codec: Some(VideoCodec::Hevc), bitrate: 50000, cursor: false, idle: false, snapshot: None, tuning: CaptureTuning::default(), windowClass: None, probe: false, encodeOnly: false, boost: None, snapEvery: 0.0, snapDir: None, pauseOnMs: 0, pauseOffMs: 0, delayMs: 0 };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| usage());
        match arg.as_str() {
            "--method" => a.method = match value().as_str() { "auto" => CaptureMethod::Auto, "dda" | "duplication" => CaptureMethod::Duplication, "wgc" => CaptureMethod::Wgc, _ => usage() },
            "--monitor" => {
                let m = value();
                a.monitor = if m.is_empty() || m.starts_with(r"\\.\") { m } else { format!(r"\\.\{}", m.trim_start_matches(['\\', '.', '/'])) };
            }
            "--fps" => a.fps = value().parse().unwrap_or_else(|_| usage()),
            "--seconds" => a.seconds = value().parse().unwrap_or_else(|_| usage()),
            "--height" => a.height = value().parse().unwrap_or_else(|_| usage()),
            "--codec" => a.codec = match value().as_str() { "hevc" => Some(VideoCodec::Hevc), "h264" => Some(VideoCodec::H264), "av1" => Some(VideoCodec::Av1), "none" => None, _ => usage() },
            "--bitrate" => a.bitrate = value().parse().unwrap_or_else(|_| usage()),
            "--cursor" => a.cursor = true,
            "--idle" => a.idle = true,
            "--snapshot" => a.snapshot = Some(value()),
            "--wgc-format" => a.tuning.wgcFormat = match value().as_str() { "auto" => WgcFormat::Auto, "bgra" => WgcFormat::Bgra8, "fp16" => WgcFormat::Fp16, _ => usage() },
            "--wgc-buffers" => a.tuning.wgcBuffers = value().parse().unwrap_or_else(|_| usage()),
            "--wgc-create" => a.tuning.wgcFreeThreaded = false,
            "--wgc-border" => a.tuning.wgcBorderless = false,
            "--wgc-dirty" => a.tuning.wgcDirtyRegions = true,
            "--dda-formats" => a.tuning.ddaFormats = match value().as_str() { "both" => DdaFormats::Both, "bgra" => DdaFormats::Bgra8, "fp16" => DdaFormats::Fp16, _ => usage() },
            "--dda-every" => a.tuning.ddaAcquireEvery = value().parse().unwrap_or_else(|_| usage()),
            "--window-class" => a.windowClass = Some(value()),
            "--probe" => a.probe = true,
            "--skip-convert" => a.tuning.skipConvert = true,
            "--encode-only" => a.encodeOnly = true,
            "--snap-every" => a.snapEvery = value().parse().unwrap_or_else(|_| usage()),
            "--snap-dir" => a.snapDir = Some(value()),
            "--verbose" => a.verbose = true,
            "--delay-ms" => a.delayMs = value().parse().unwrap_or_else(|_| usage()),
            "--pause" => {
                let v = value();
                let (on, off) = v.split_once(',').unwrap_or_else(|| usage());
                a.pauseOnMs = on.parse().unwrap_or_else(|_| usage());
                a.pauseOffMs = off.parse().unwrap_or_else(|_| usage());
            }
            "--boost" => a.boost = Some(value().parse().unwrap_or_else(|_| usage())),
            _ => usage(),
        }
    }
    a
}

fn processCycles() -> u64 {
    let mut cycles = 0u64;
    unsafe { QueryProcessCycleTime(GetCurrentProcess().0, &mut cycles) };
    cycles
}

fn cycleHz() -> f64 {
    let start = Instant::now();
    let mut c0 = 0u64;
    unsafe { QueryThreadCycleTime(GetCurrentThread().0, &mut c0) };
    while start.elapsed() < Duration::from_millis(150) {
        std::hint::spin_loop();
    }
    let mut c1 = 0u64;
    unsafe { QueryThreadCycleTime(GetCurrentThread().0, &mut c1) };
    (c1 - c0) as f64 / start.elapsed().as_secs_f64()
}

fn savePng(device: &ID3D11Device, texture: &ID3D11Texture2D, path: &str, scale: usize) -> Result<(f64, f64)> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut desc) };
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    desc.MiscFlags = 0;
    let mut staging = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }?;
    let staging = staging.context("no staging texture")?;
    let context = unsafe { device.GetImmediateContext() }?;
    unsafe { context.CopyResource(&staging, texture) };
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe { context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }?;
    let (fullW, fullH, pitch) = (desc.Width as usize, desc.Height as usize, mapped.RowPitch as usize);
    let (w, h) = (fullW / scale, fullH / scale);
    let base = mapped.pData as *const u8;
    let mut rgb = vec![0u8; w * h * 3];
    let (mut sum, mut sumSq) = (0f64, 0f64);
    for oy in 0..h {
        for ox in 0..w {
            let (x, y) = (ox * scale, oy * scale);
            let (luma, cb, cr) = unsafe { (*base.add(y * pitch + x) as f32, *base.add(pitch * fullH + (y / 2) * pitch + (x / 2) * 2) as f32, *base.add(pitch * fullH + (y / 2) * pitch + (x / 2) * 2 + 1) as f32) };
            sum += luma as f64;
            sumSq += (luma as f64) * (luma as f64);
            let l = (luma - 16.0) * 255.0 / 219.0;
            let (cb, cr) = ((cb - 128.0) * 255.0 / 224.0, (cr - 128.0) * 255.0 / 224.0);
            let i = (oy * w + ox) * 3;
            rgb[i] = (l + 1.5748 * cr).clamp(0.0, 255.0) as u8;
            rgb[i + 1] = (l - 0.1873 * cb - 0.4681 * cr).clamp(0.0, 255.0) as u8;
            rgb[i + 2] = (l + 1.8556 * cb).clamp(0.0, 255.0) as u8;
        }
    }
    unsafe { context.Unmap(&staging, 0) };
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgb)?;
    let n = (w * h).max(1) as f64;
    let mean = sum / n;
    Ok((mean, (sumSq / n - mean * mean).max(0.0).sqrt()))
}

fn findWindow(class: &str) -> Option<isize> {
    let wide: Vec<u16> = class.encode_utf16().chain([0]).collect();
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Ok(hwnd) = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::PCWSTR(wide.as_ptr()), windows::core::PCWSTR::null()) } && !hwnd.is_invalid() {
            return Some(hwnd.0 as isize);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

fn run(args: &Args) -> Result<serde_json::Value> {
    if args.probe {
        eprintln!("{}", lance_capture::debugProbe());
    }
    if let Some(priority) = args.boost {
        let ok = unsafe { windows::Win32::System::Threading::SetThreadPriority(GetCurrentThread(), windows::Win32::System::Threading::THREAD_PRIORITY(priority)) }.is_ok();
        eprintln!("thread priority {priority}: {ok}");
    }
    let mut tuning = args.tuning.clone();
    if let Some(class) = &args.windowClass {
        tuning.wgcWindow = Some(findWindow(class).context("window not found")?);
        eprintln!("capturing window {:#x}", tuning.wgcWindow.unwrap_or(0));
    }
    if args.delayMs > 0 {
        std::thread::sleep(Duration::from_millis(args.delayMs));
        eprintln!("delay {}ms done", args.delayMs);
    }
    let settings = CaptureSettings { monitorId: args.monitor.clone(), method: args.method, fps: args.fps, outputHeight: args.height, captureCursor: args.cursor };
    let hz = cycleHz();
    let mut capture = Capture::newTuned(&settings, &tuning)?;
    let device = capture.device();
    let (width, height) = capture.outputSize();
    eprintln!("capture {} via {} {}x{}", capture.monitorId(), capture.methodName(), width, height);
    let makeEncoder = |w: u32, h: u32| -> Result<Option<NvencEncoder>> {
        let Some(codec) = args.codec else { return Ok(None) };
        let rateControl = RateControl { mode: RateControlMode::Vbr, bitrateKbps: args.bitrate, maxBitrateKbps: args.bitrate * 3 / 2, quality: 23 };
        Ok(Some(NvencEncoder::new(&device, &EncoderSettings { codec, width: w, height: h, fpsNum: args.fps, fpsDen: 1, rateControl, preset: 5, gopFrames: args.fps })?))
    };
    let mut encoder = makeEncoder(width, height)?;
    let start = Instant::now();
    let cycles0 = processCycles();
    let deadline = if args.seconds > 0.0 { Some(start + Duration::from_secs_f64(args.seconds)) } else { None };
    let mut packets = 0u64;
    let mut bytes = 0u64;
    let mut formatChanges = 0u32;
    let mut lastReport = Instant::now();
    let mut lastFrames = 0u64;
    let mut lastArrived = 0u64;
    let mut lastFrame = None;
    let mut encodeMicros = 0f64;
    let mut nextSnap = args.snapEvery;
    let mut maxEncodeMs = 0f64;
    let mut maxLateMs = 0f64;
    let mut totalMaxEncodeMs = 0f64;
    let mut totalMaxLateMs = 0f64;
    if args.encodeOnly {
        let CaptureEvent::Frame(first) = capture.next()? else { anyhow::bail!("expected a frame") };
        let period = Duration::from_secs_f64(1.0 / args.fps as f64);
        let mut tick = 0u32;
        while deadline.is_none_or(|d| Instant::now() < d) {
            tick += 1;
            let target = start + period * tick;
            if let Some(wait) = target.checked_duration_since(Instant::now()) {
                std::thread::sleep(wait);
            }
            if let Some(e) = encoder.as_mut() {
                for p in e.encode(&first.texture, lance_ipc::time::nowHns(), false)? {
                    packets += 1;
                    bytes += p.data.len() as u64;
                }
            }
            if tick.is_multiple_of(args.fps) {
                eprintln!("t={:.1}s fps={} encode-only", start.elapsed().as_secs_f64(), args.fps);
            }
        }
    } else if args.idle {
        while deadline.is_none_or(|d| Instant::now() < d) {
            std::thread::sleep(Duration::from_millis(500));
            eprintln!("idle {:.0}s fps=0", start.elapsed().as_secs_f64());
        }
    } else {
        while deadline.is_none_or(|d| Instant::now() < d) {
            let elapsedMs = start.elapsed().as_millis() as u64;
            if args.pauseOnMs > 0 && elapsedMs % (args.pauseOnMs + args.pauseOffMs) >= args.pauseOnMs {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            match capture.next()? {
                CaptureEvent::Frame(frame) => {
                    let late = (lance_ipc::time::nowHns() - frame.ptsHns) as f64 / 1e4;
                    maxLateMs = maxLateMs.max(late);
                    if let Some(e) = encoder.as_mut() {
                        let t = Instant::now();
                        for p in e.encode(&frame.texture, frame.ptsHns, false)? {
                            packets += 1;
                            bytes += p.data.len() as u64;
                        }
                        let elapsed = t.elapsed().as_secs_f64();
                        encodeMicros += elapsed * 1e6;
                        maxEncodeMs = maxEncodeMs.max(elapsed * 1e3);
                    }
                    if args.snapEvery > 0.0 && start.elapsed().as_secs_f64() >= nextSnap {
                        let dir = args.snapDir.clone().unwrap_or_else(|| ".".into());
                        let path = format!("{dir}/snap_{:05.1}.png", nextSnap);
                        let (mean, std) = savePng(&device, &frame.texture, &path, 4)?;
                        eprintln!("snap t={:.1}s size={}x{} lumaMean={mean:.1} lumaStd={std:.1} repeat={} -> {path}", start.elapsed().as_secs_f64(), capture.outputSize().0, capture.outputSize().1, frame.isRepeat);
                        nextSnap += args.snapEvery;
                    }
                    lastFrame = Some(frame);
                }
                CaptureEvent::FormatChanged { width, height } => {
                    formatChanges += 1;
                    eprintln!("format changed to {width}x{height}");
                    if let Some(e) = encoder.as_mut() {
                        for p in e.flush()? {
                            packets += 1;
                            bytes += p.data.len() as u64;
                        }
                    }
                    drop(encoder.take());
                    encoder = makeEncoder(width, height)?;
                }
            }
            if lastReport.elapsed() >= Duration::from_secs(1) {
                let stats = capture.stats();
                let source = capture.sourceStats();
                let dt = lastReport.elapsed().as_secs_f64();
                let age = if source.ageSamples > 0 { source.ageSumHns as f64 / source.ageSamples as f64 / 1e4 } else { 0.0 };
                eprintln!("t={:.1}s fps={:.1} new={} rep={} late={} rec={} arrived/s={:.1} age={:.2}ms maxNextLate={:.1}ms maxEncode={:.1}ms", start.elapsed().as_secs_f64(), (stats.framesOut - lastFrames) as f64 / dt, stats.newFrames, stats.repeatedFrames, stats.lateTicks, stats.recoveries, (source.arrived - lastArrived) as f64 / dt, age, maxLateMs, maxEncodeMs);
                totalMaxEncodeMs = totalMaxEncodeMs.max(maxEncodeMs);
                totalMaxLateMs = totalMaxLateMs.max(maxLateMs);
                maxEncodeMs = 0.0;
                maxLateMs = 0.0;
                let _ = std::io::stderr().flush();
                lastFrames = stats.framesOut;
                lastArrived = source.arrived;
                lastReport = Instant::now();
            }
        }
    }
    let wall = start.elapsed().as_secs_f64();
    let cpu = (processCycles() - cycles0) as f64 / hz;
    if let Some(e) = encoder.as_mut() {
        for p in e.flush()? {
            packets += 1;
            bytes += p.data.len() as u64;
        }
    }
    if let (Some(path), Some(frame)) = (&args.snapshot, &lastFrame) {
        savePng(&device, &frame.texture, path, 1)?;
    }
    let stats = capture.stats();
    let source = capture.sourceStats();
    Ok(serde_json::json!({
        "method": capture.methodName(), "monitor": capture.monitorId(), "width": capture.outputSize().0, "height": capture.outputSize().1, "seconds": wall,
        "framesOut": stats.framesOut, "newFrames": stats.newFrames, "repeatedFrames": stats.repeatedFrames, "lateTicks": stats.lateTicks, "recoveries": stats.recoveries, "formatChanges": formatChanges,
        "wgcArrived": source.arrived, "wgcArrivedPerSecond": source.arrived as f64 / wall, "wgcSkipped": source.skipped, "wgcMeanAgeMs": if source.ageSamples > 0 { source.ageSumHns as f64 / source.ageSamples as f64 / 1e4 } else { 0.0 }, "wgcMaxAgeMs": source.ageMaxHns as f64 / 1e4,
        "packets": packets, "mbps": bytes as f64 * 8.0 / wall / 1e6, "encodeMicrosPerFrame": if stats.framesOut > 0 { encodeMicros / stats.framesOut as f64 } else { 0.0 },
        "cpuPercentOfOneCore": cpu / wall * 100.0, "maxEncodeMs": totalMaxEncodeMs, "maxNextLateMs": totalMaxLateMs
    }))
}

fn main() {
    let args = parseArgs();
    if log::set_logger(&stderrLog).is_ok() {
        log::set_max_level(if args.verbose { log::LevelFilter::Debug } else { log::LevelFilter::Info });
    }
    if args.fps == 0 {
        usage();
    }
    match run(&args) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("capturerun error: {e:#}");
            println!("{}", serde_json::json!({ "error": format!("{e:#}") }));
            std::process::exit(1);
        }
    }
}
