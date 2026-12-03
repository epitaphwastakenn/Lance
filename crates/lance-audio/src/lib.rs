mod aac;
mod capture;
mod com;
mod fifo;
mod format;
mod mixer;
mod process;
mod sessions;
mod source;

use anyhow::{anyhow, Result};
use lance_ipc::{AudioSource, TrackConfig, TrackLevel, TrackStatus};
use parking_lot::Mutex;
use source::{SourceHandle, SourceKind};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub use aac::{adtsHeader, allowedBitrates, clampBitrate, AacEncoder};
pub use sessions::{listAudioApps, listDevices};

pub const sampleRate: u32 = 48_000;
pub const channels: u16 = 2;
pub const samplesPerPacket: u32 = 1024;
pub const encoderDelaySamples: i64 = 0;
pub const encoderDelayHns: i64 = encoderDelaySamples * 10_000_000 / sampleRate as i64;
pub const mixLatencyHns: i64 = mixer::latencyHns;
pub const blockHns: i64 = mixer::blockHns;

pub fn packetPts(startHns: i64, index: u64) -> i64 {
    startHns + (index as i128 * samplesPerPacket as i128 * 10_000_000 / sampleRate as i128) as i64
}

pub struct AudioEngineSettings {
    pub tracks: Vec<TrackConfig>,
    pub sampleRate: u32,
    pub bitrateKbps: u32,
}

#[derive(Clone, Debug)]
pub struct AudioPacket {
    pub track: usize,
    pub data: Vec<u8>,
    pub ptsHns: i64,
    pub durationHns: i64,
}

pub type PacketSink = Box<dyn Fn(AudioPacket) + Send + Sync>;
pub type LevelSink = Box<dyn Fn(Vec<TrackLevel>) + Send + Sync>;

#[derive(Clone, Debug, Default)]
pub struct SourceStats {
    pub track: usize,
    pub label: String,
    pub pid: u32,
    pub active: bool,
    pub finished: bool,
    pub packets: u64,
    pub silentPackets: u64,
    pub discontinuities: u64,
    pub timestampErrors: u64,
    pub frames: u64,
    pub errors: u64,
    pub opens: u64,
    pub maxLateHns: i64,
    pub minLateHns: i64,
    pub driftErrorHns: f64,
    pub seeks: u64,
    pub leads: u64,
    pub jumps: u64,
    pub overflows: u64,
    pub bufferedFrames: usize,
    pub inputRate: u32,
    pub lastError: String,
}

pub(crate) struct TrackShared {
    pub id: String,
    pub name: String,
    pub sources: Mutex<Vec<Arc<SourceHandle>>>,
}

pub(crate) struct Shared {
    pub stop: AtomicBool,
    pub stopEvent: com::Event,
    pub tracks: Vec<TrackShared>,
}

pub struct AudioEngine {
    shared: Arc<Shared>,
    startHns: i64,
    codecPrivate: Vec<u8>,
    bitrateKbps: u32,
    statics: Vec<Arc<SourceHandle>>,
    threads: Vec<JoinHandle<()>>,
    watcher: Option<JoinHandle<()>>,
    mixer: Option<JoinHandle<()>>,
}

fn deviceKey(id: &Option<String>) -> Option<String> {
    id.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl AudioEngine {
    pub fn start(settings: AudioEngineSettings, onPacket: PacketSink, onLevels: LevelSink) -> Result<Self> {
        if settings.sampleRate != 0 && settings.sampleRate != sampleRate {
            log::warn!("audio: sample rate {} not supported, using {sampleRate}", settings.sampleRate);
        }
        let bitrateKbps = clampBitrate(settings.bitrateKbps);
        let tracks = settings.tracks.iter().map(|t| TrackShared { id: t.id.clone(), name: t.name.clone(), sources: Mutex::new(Vec::new()) }).collect();
        let shared = Arc::new(Shared { stop: AtomicBool::new(false), stopEvent: com::Event::new(true)?, tracks });
        let mut statics = Vec::new();
        let mut specs = Vec::new();
        let mut assigned = HashSet::new();
        for (ti, track) in settings.tracks.iter().enumerate() {
            for source in &track.sources {
                match source {
                    AudioSource::SystemOutput { deviceId, gain } => {
                        let h = SourceHandle::new(SourceKind::SystemOutput { deviceId: deviceKey(deviceId) }, *gain, "Saída do sistema".into())?;
                        statics.push((ti, Arc::new(h)));
                    }
                    AudioSource::Microphone { deviceId, gain } => {
                        let h = SourceHandle::new(SourceKind::Microphone { deviceId: deviceKey(deviceId) }, *gain, "Microfone".into())?;
                        statics.push((ti, Arc::new(h)));
                    }
                    AudioSource::App { exeName, displayName, gain } => {
                        let exe = sessions::normalizeExe(exeName);
                        if exe.is_empty() {
                            continue;
                        }
                        assigned.insert(exe.clone());
                        specs.push(sessions::DynamicSpec { track: ti, kind: sessions::DynKind::App { exe }, gain: *gain, display: displayName.clone() });
                    }
                    AudioSource::OtherApps { gain } => {
                        specs.push(sessions::DynamicSpec { track: ti, kind: sessions::DynKind::OtherApps, gain: *gain, display: String::new() });
                    }
                }
            }
        }
        let t0 = lance_ipc::time::nowHns();
        let startHns = t0 - encoderDelayHns;
        let (tx, rx) = std::sync::mpsc::channel();
        let cfg = mixer::MixerConfig { shared: shared.clone(), t0, startHns, bitrateKbps, onPacket, onLevels };
        let mixerThread = std::thread::Builder::new().name("lance-audio-mixer".into()).spawn(move || mixer::runMixer(cfg, tx))?;
        let codecPrivate = match rx.recv() {
            Ok(Ok(asc)) => asc,
            Ok(Err(e)) => {
                _ = mixerThread.join();
                return Err(e);
            }
            Err(_) => {
                _ = mixerThread.join();
                return Err(anyhow!("audio mixer failed to start"));
            }
        };
        let mut engine = Self { shared, startHns, codecPrivate, bitrateKbps, statics: Vec::new(), threads: Vec::new(), watcher: None, mixer: Some(mixerThread) };
        for (ti, h) in statics {
            engine.shared.tracks[ti].sources.lock().push(h.clone());
            let worker = h.clone();
            engine.threads.push(std::thread::Builder::new().name("lance-audio-device".into()).spawn(move || capture::runDeviceSource(worker))?);
            engine.statics.push(h);
        }
        let (wShared, wStatics) = (engine.shared.clone(), engine.statics.clone());
        let notify = Arc::new(com::Event::new(false)?);
        let spawn = move || sessions::Watcher::new(wShared, specs, wStatics, assigned, notify).run();
        engine.watcher = Some(std::thread::Builder::new().name("lance-audio-sessions".into()).spawn(spawn)?);
        Ok(engine)
    }

    pub fn codecPrivate(&self) -> Vec<u8> {
        self.codecPrivate.clone()
    }

    pub fn startHns(&self) -> i64 {
        self.startHns
    }

    pub fn bitrateKbps(&self) -> u32 {
        self.bitrateKbps
    }

    pub fn trackStatus(&self) -> Vec<TrackStatus> {
        self.shared
            .tracks
            .iter()
            .map(|t| {
                let activeSources = t
                    .sources
                    .lock()
                    .iter()
                    .filter(|s| s.active.load(Ordering::Relaxed) && !s.finished.load(Ordering::Relaxed))
                    .map(|s| s.label.lock().clone())
                    .collect();
                TrackStatus { id: t.id.clone(), name: t.name.clone(), activeSources }
            })
            .collect()
    }

    pub fn sourceStats(&self) -> Vec<SourceStats> {
        let mut out = Vec::new();
        for (ti, t) in self.shared.tracks.iter().enumerate() {
            for s in t.sources.lock().iter() {
                let f = s.fifo.lock();
                let fs = f.stats();
                let c = &s.counters;
                out.push(SourceStats {
                    track: ti,
                    label: s.label.lock().clone(),
                    pid: if let SourceKind::Process { pid } = s.kind { pid } else { 0 },
                    active: s.active.load(Ordering::Relaxed),
                    finished: s.finished.load(Ordering::Relaxed),
                    packets: c.packets.load(Ordering::Relaxed),
                    silentPackets: c.silentPackets.load(Ordering::Relaxed),
                    discontinuities: c.discontinuities.load(Ordering::Relaxed),
                    timestampErrors: c.timestampErrors.load(Ordering::Relaxed),
                    frames: c.frames.load(Ordering::Relaxed),
                    errors: c.errors.load(Ordering::Relaxed),
                    opens: c.opens.load(Ordering::Relaxed),
                    maxLateHns: c.maxLateHns.load(Ordering::Relaxed),
                    minLateHns: c.minLateHns.load(Ordering::Relaxed),
                    driftErrorHns: fs.lastErrHns,
                    seeks: fs.seeks,
                    leads: fs.leads,
                    jumps: fs.jumps,
                    overflows: fs.overflows,
                    bufferedFrames: fs.bufferedFrames,
                    inputRate: f.inRate(),
                    lastError: s.lastError.lock().clone(),
                });
            }
        }
        out
    }

    pub fn stop(self) {}

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.stopEvent.set();
        for s in &self.statics {
            s.requestStop();
        }
        if let Some(w) = self.watcher.take() {
            _ = w.join();
        }
        for t in self.threads.drain(..) {
            _ = t.join();
        }
        if let Some(m) = self.mixer.take() {
            _ = m.join();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

