use crate::hub::{Hub, VideoInfo};
use crate::i18n::Msg;
use anyhow::{Context, Result, anyhow};
use lance_capture::{Capture, CaptureEvent, CaptureSettings};
use lance_ipc::{VideoCodec, VideoConfig};
use lance_mkv::{VideoCodecId, VideoTrackSpec};
use lance_nvenc::{EncoderSettings, NvencEncoder};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY};

pub const videoTrackName: &str = "Tela";
pub const monitorUnknown: u8 = 0;
pub const monitorPresent: u8 = 1;
pub const monitorMissing: u8 = 2;
const maxBackoff: Duration = Duration::from_secs(5);
const missingPoll: Duration = Duration::from_secs(2);

static nextGen: AtomicU64 = AtomicU64::new(1);

pub fn newGen() -> u64 {
    nextGen.fetch_add(1, Ordering::Relaxed)
}

#[derive(Default, Clone)]
pub struct VideoStatus {
    pub running: bool,
    pub encoder: String,
    pub method: String,
    pub monitorId: String,
    pub width: u32,
    pub height: u32,
    pub repeated: u64,
    pub late: u64,
    pub newFrames: u64,
    pub sessions: u64,
    pub error: Option<Msg>,
}

pub struct VideoShared {
    pub stop: AtomicBool,
    pub forceIdr: AtomicBool,
    pub monitor: AtomicU8,
    pub monitorId: String,
    pub status: Mutex<VideoStatus>,
}

pub struct VideoPipe {
    pub shared: Arc<VideoShared>,
    thread: Option<JoinHandle<()>>,
}

impl VideoPipe {
    pub fn start(config: VideoConfig, hub: Arc<Hub>, priority: i32) -> Result<Self> {
        let shared = Arc::new(VideoShared { stop: AtomicBool::new(false), forceIdr: AtomicBool::new(false), monitor: AtomicU8::new(monitorUnknown), monitorId: config.monitorId.clone(), status: Mutex::new(VideoStatus::default()) });
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("lance-video".into()).spawn(move || {
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY(priority));
            }
            run(config, hub, s)
        })?;
        Ok(Self { shared, thread: Some(thread) })
    }

    pub fn requestIdr(&self) {
        self.shared.forceIdr.store(true, Ordering::Release);
    }
}

impl Drop for VideoPipe {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub fn codecId(codec: VideoCodec) -> VideoCodecId {
    match codec {
        VideoCodec::H264 => VideoCodecId::H264,
        VideoCodec::Hevc => VideoCodecId::Hevc,
        VideoCodec::Av1 => VideoCodecId::Av1,
    }
}

pub fn missingMonitorError(id: &str) -> Msg {
    Msg::new("monitor.disconnected").arg(id)
}

pub fn shouldWaitForMonitor(id: &str, exists: Option<bool>) -> bool {
    !id.is_empty() && exists == Some(false)
}

pub fn monitorExists(id: &str) -> Option<bool> {
    if id.is_empty() {
        return Some(true);
    }
    lance_capture::listMonitors().ok().map(|list| list.iter().any(|m| m.id.eq_ignore_ascii_case(id)))
}

fn sleepUnlessStopped(shared: &VideoShared, d: Duration) {
    let end = Instant::now() + d;
    while !shared.stop.load(Ordering::Acquire) {
        let now = Instant::now();
        if now >= end {
            break;
        }
        std::thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

enum End {
    Stopped,
    Restart,
}

fn run(config: VideoConfig, hub: Arc<Hub>, shared: Arc<VideoShared>) {
    let mut backoff = Duration::from_millis(250);
    let mut lastError = String::new();
    let mut waiting = false;
    while !shared.stop.load(Ordering::Acquire) {
        if shouldWaitForMonitor(&config.monitorId, monitorExists(&config.monitorId)) {
            if !waiting {
                log::warn!("vídeo: monitor {} não encontrado; captura parada até ele voltar", config.monitorId);
                waiting = true;
            }
            {
                let mut st = shared.status.lock();
                st.running = false;
                st.monitorId = config.monitorId.clone();
                st.error = Some(missingMonitorError(&config.monitorId));
            }
            hub.state.lock().setVideo(None);
            sleepUnlessStopped(&shared, missingPoll);
            continue;
        }
        if waiting {
            log::info!("vídeo: monitor {} voltou", config.monitorId);
            waiting = false;
        }
        let settings = CaptureSettings { monitorId: config.monitorId.clone(), method: config.captureMethod, fps: config.fps, outputHeight: config.outputHeight, captureCursor: config.captureCursor };
        let started = Instant::now();
        match session(&config, &settings, &hub, &shared) {
            Ok(End::Stopped) => break,
            Ok(End::Restart) => {
                backoff = Duration::from_millis(250);
                continue;
            }
            Err(e) => {
                let message = format!("{e:#}");
                if message != lastError {
                    log::error!("vídeo: {message}");
                    lastError = message.clone();
                }
                {
                    let mut st = shared.status.lock();
                    st.running = false;
                    st.error = Some(friendly(&message, &config));
                }
                hub.state.lock().setVideo(None);
                if started.elapsed() > Duration::from_secs(30) {
                    backoff = Duration::from_millis(250);
                }
                sleepUnlessStopped(&shared, backoff);
                backoff = (backoff * 2).min(maxBackoff);
            }
        }
    }
    hub.state.lock().setVideo(None);
    shared.status.lock().running = false;
}

fn friendly(message: &str, config: &VideoConfig) -> Msg {
    let lower = message.to_lowercase();
    if lower.contains("nvenc") || lower.contains("nvencodeapi") {
        Msg::new("video.nvencUnavailable").arg(message)
    } else if lower.contains("monitor") || lower.contains("output") {
        if config.monitorId.is_empty() { Msg::new("video.capturePrimaryFailed").arg(message) } else { Msg::new("video.captureFailed").arg(&config.monitorId).arg(message) }
    } else {
        Msg::new("video.failed").arg(message)
    }
}

fn encoderFor(capture: &Capture, config: &VideoConfig) -> Result<NvencEncoder> {
    let (width, height) = capture.outputSize();
    let gopFrames = ((config.keyframeIntervalSeconds as f64) * config.fps as f64).round().max(1.0) as u32;
    let settings = EncoderSettings { codec: config.codec, width, height, fpsNum: config.fps, fpsDen: 1, rateControl: config.rateControl.clone(), preset: config.preset, gopFrames };
    NvencEncoder::new(&capture.device(), &settings).context("NVENC")
}

fn publish(hub: &Hub, capture: &Capture, encoder: &NvencEncoder, config: &VideoConfig) -> Result<u64> {
    let (width, height) = capture.outputSize();
    let sequenceHeader = encoder.sequenceHeader().context("video header")?;
    let generation = newGen();
    let spec = VideoTrackSpec { codec: codecId(config.codec), width, height, sequenceHeader, name: videoTrackName.into(), fps: config.fps as f64 };
    hub.state.lock().setVideo(Some(VideoInfo { generation, spec, frameHns: capture.periodHns() }));
    Ok(generation)
}

fn session(config: &VideoConfig, settings: &CaptureSettings, hub: &Hub, shared: &VideoShared) -> Result<End> {
    let mut capture = Capture::new(settings).with_context(|| format!("capturing {}", if settings.monitorId.is_empty() { "the primary monitor" } else { &settings.monitorId }))?;
    let mut encoder = encoderFor(&capture, config)?;
    let mut generation = publish(hub, &capture, &encoder, config)?;
    let period = capture.periodHns();
    let (width, height) = capture.outputSize();
    let base = {
        let mut st = shared.status.lock();
        st.running = true;
        st.encoder = encoder.name();
        st.method = capture.methodName();
        st.monitorId = capture.monitorId().to_string();
        st.width = width;
        st.height = height;
        st.sessions += 1;
        st.error = None;
        (st.repeated, st.late, st.newFrames)
    };
    log::info!("vídeo: {} {}x{} via {} ({})", encoder.name(), width, height, capture.methodName(), capture.monitorId());
    shared.monitor.store(monitorUnknown, Ordering::Release);
    let mut lastStats = Instant::now();
    let result = loop {
        if shared.stop.load(Ordering::Acquire) {
            break Ok(End::Stopped);
        }
        let event = match capture.next() {
            Ok(e) => e,
            Err(e) => break Err(anyhow!(e).context("capture")),
        };
        match event {
            CaptureEvent::Frame(f) => {
                let force = shared.forceIdr.swap(false, Ordering::AcqRel);
                let packets = match encoder.encode(&f.texture, f.ptsHns, force) {
                    Ok(p) => p,
                    Err(e) => break Err(e.context("encoding")),
                };
                if !packets.is_empty() {
                    let mut h = hub.state.lock();
                    for p in &packets {
                        h.pushVideo(generation, p.ptsHns, period, p.keyframe, &p.data);
                    }
                }
            }
            CaptureEvent::FormatChanged { width, height } => {
                log::info!("vídeo: resolução mudou para {width}x{height}; recriando o codificador");
                if let Ok(rest) = encoder.flush() {
                    let mut h = hub.state.lock();
                    for p in &rest {
                        h.pushVideo(generation, p.ptsHns, period, p.keyframe, &p.data);
                    }
                }
                drop(encoder);
                encoder = encoderFor(&capture, config)?;
                generation = publish(hub, &capture, &encoder, config)?;
                let mut st = shared.status.lock();
                st.width = width;
                st.height = height;
                st.encoder = encoder.name();
            }
        }
        if lastStats.elapsed() >= Duration::from_millis(500) {
            lastStats = Instant::now();
            let s = capture.stats();
            let mut st = shared.status.lock();
            st.repeated = base.0 + s.repeatedFrames;
            st.late = base.1 + s.lateTicks;
            st.newFrames = base.2 + s.newFrames;
        }
        if shared.monitor.load(Ordering::Acquire) == monitorMissing {
            log::warn!("vídeo: o monitor {} foi desconectado; parando a captura", config.monitorId);
            break Ok(End::Restart);
        }
    };
    if let Ok(rest) = encoder.flush() {
        let mut h = hub.state.lock();
        for p in &rest {
            h.pushVideo(generation, p.ptsHns, period, p.keyframe, &p.data);
        }
    }
    let s = capture.stats();
    {
        let mut st = shared.status.lock();
        st.repeated = base.0 + s.repeatedFrames;
        st.late = base.1 + s.lateTicks;
        st.newFrames = base.2 + s.newFrames;
    }
    drop(encoder);
    drop(capture);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onlyAnEmptyIdMeansPrimary() {
        assert!(!shouldWaitForMonitor("", Some(false)));
        assert!(shouldWaitForMonitor(r"\\.\DISPLAY7", Some(false)));
        assert!(!shouldWaitForMonitor(r"\\.\DISPLAY7", Some(true)));
        assert!(!shouldWaitForMonitor(r"\\.\DISPLAY7", None));
    }

    #[test]
    fn missingMonitorNeverStartsACapture() {
        let id = r"\\.\DISPLAY97";
        assert_eq!(monitorExists(id), Some(false), "o monitor de teste não pode existir");
        let config = VideoConfig { monitorId: id.into(), ..VideoConfig::default() };
        let hub = Hub::new();
        let pipe = VideoPipe::start(config, hub.clone(), 0).unwrap();
        std::thread::sleep(Duration::from_millis(700));
        let st = pipe.shared.status.lock().clone();
        assert!(!st.running);
        assert_eq!(st.sessions, 0);
        assert_eq!(st.monitorId, id);
        assert_eq!(st.error, Some(missingMonitorError(id)));
        assert_eq!(st.error.as_ref().map(|e| e.code), Some("monitor.disconnected"));
        assert!(hub.state.lock().video.is_none());
        drop(pipe);
    }
}
