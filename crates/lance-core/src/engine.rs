use crate::audiopipe::AudioPipe;
use crate::clip;
use crate::config::{ConfigStore, maxBufferSeconds, minClipSeconds};
use crate::hub::{Hub, RecLink};
use crate::ipcserver::{ApiHandler, ApiResult, EventBus};
use crate::monitors;
use crate::recorder::{Finished, Recorder};
use crate::recovery::{Recovered, recoverDir};
use crate::hub::Progress;
use crate::replay::{ReplayBuffer, SnapshotPlan};
use crate::sounds::{Cue, Sounds};
use crate::tray::{TrayCommand, TrayHandle, TrayMenuState};
use crate::uilaunch;
use crate::video::{VideoPipe, monitorExists, monitorMissing, monitorPresent, shouldWaitForMonitor};
use crate::voice::{CommandFn, HeardFn, TestFn, WavFeeder, startEngine};
use crossbeam_channel::{Sender, bounded, unbounded};
use lance_ipc::time::nowHns;
use lance_ipc::{AudioConfig, AudioSource, BufferStorage, CalibrateParams, CalibrationProgress, CheckWordsParams, ClipParams, ClipSaved, Config, EnabledParams, EngineState, HotkeyAction, HotkeyBinding, Status, TrackStatus, Trigger, VoiceConfig, VoiceHeard, VoiceState, events};
use lance_mkv::TrackSpec;
use lance_voice::{VoiceCommand, VoiceEngine};
use parking_lot::Mutex;
use serde::Serialize;
use serde_json::Value;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::GetCurrentProcess;

pub type ConfigListener = Box<dyn Fn(&Config) -> Vec<String> + Send + Sync>;
pub type QuitListener = Box<dyn Fn() + Send + Sync>;

pub const bufferOff: &str = "O buffer de replay está desligado";
pub const bufferStarting: &str = "O buffer de replay ainda está iniciando";
pub const notRecording: &str = "Não há gravação em andamento";
const freshWait: Duration = Duration::from_millis(400);
const stopWait: Duration = Duration::from_millis(600);
const retryEvery: Duration = Duration::from_secs(5);
const monitorCheckEvery: Duration = Duration::from_secs(3);
const stallLimit: Duration = Duration::from_secs(8);
const defaultVideoPriority: i32 = 1;
const voiceTestTimeout: Duration = Duration::from_secs(300);
pub const quitClipWait: Duration = Duration::from_secs(600);
pub const endSessionClipWait: Duration = Duration::from_secs(3);

pub enum Action {
    Hotkey(HotkeyBinding),
    Tray(TrayCommand),
    Voice(VoiceCommand),
    Stop,
}

enum Ctl {
    Reconcile,
    Stop,
}

#[derive(Default)]
struct Hooks {
    onConfig: Option<ConfigListener>,
    onQuit: Option<QuitListener>,
    tray: Option<TrayHandle>,
}

#[derive(Clone, PartialEq)]
struct AudioKey {
    tracks: Vec<(String, Vec<AudioSource>)>,
    bitrateKbps: u32,
}

impl AudioKey {
    fn of(a: &AudioConfig) -> Self {
        Self { tracks: a.tracks.iter().map(|t| (t.id.clone(), t.sources.clone())).collect(), bitrateKbps: a.bitrateKbps }
    }
}

#[derive(Default)]
struct Pipes {
    video: Option<VideoPipe>,
    audio: Option<AudioPipe>,
    voice: Option<Arc<VoiceEngine>>,
    feeder: Option<WavFeeder>,
}

#[derive(Default)]
struct Plan {
    videoKey: Option<lance_ipc::VideoConfig>,
    audioKey: Option<AudioKey>,
    audioError: Option<String>,
    audioRetryAt: Option<Instant>,
    bufferKey: Option<(BufferStorage, String)>,
    bufferError: Option<String>,
    bufferRetryAt: Option<Instant>,
    voiceKey: Option<VoiceConfig>,
    voiceError: Option<String>,
    lastMonitorCheck: Option<Instant>,
    videoProgress: Option<Progress>,
    audioProgress: Option<Progress>,
    stallError: Option<String>,
}

struct Meter {
    at: Instant,
    cycles: u64,
    tsc: u64,
    encoded: u64,
    cpu: f64,
    fps: f64,
}

pub struct Engine {
    me: Weak<Engine>,
    store: ConfigStore,
    config: Mutex<Config>,
    bus: EventBus,
    sounds: Arc<Sounds>,
    hooks: Mutex<Hooks>,
    ticker: Mutex<Option<(Sender<()>, JoinHandle<()>)>>,
    applyLock: Mutex<()>,
    hub: Arc<Hub>,
    pipes: Mutex<Pipes>,
    plan: Mutex<Plan>,
    reconcileLock: Mutex<()>,
    supervisor: Mutex<Option<(Sender<Ctl>, JoinHandle<()>)>>,
    actions: Mutex<Option<(Sender<Action>, JoinHandle<()>)>>,
    recorder: Mutex<Option<Recorder>>,
    recordLock: Mutex<()>,
    recordingWanted: AtomicBool,
    voiceTestMode: AtomicBool,
    voiceTestOwner: Mutex<Option<(u64, Instant)>>,
    activeClips: AtomicUsize,
    clipFiles: Mutex<Vec<PathBuf>>,
    abandonClips: AtomicBool,
    stopping: AtomicBool,
    meter: Mutex<Meter>,
    lastClip: Mutex<Option<String>>,
    ipcError: Mutex<Option<String>>,
    videoPriority: i32,
}

pub fn clipSeconds(requested: Option<u32>, fallback: u32) -> u32 {
    requested.filter(|&s| s > 0).unwrap_or(fallback).clamp(minClipSeconds, maxBufferSeconds)
}

struct ClipFile<'a> {
    files: &'a Mutex<Vec<PathBuf>>,
    path: PathBuf,
}

impl<'a> ClipFile<'a> {
    fn track(files: &'a Mutex<Vec<PathBuf>>, path: &Path) -> Self {
        files.lock().push(path.to_path_buf());
        Self { files, path: path.to_path_buf() }
    }
}

impl Drop for ClipFile<'_> {
    fn drop(&mut self) {
        let mut files = self.files.lock();
        if let Some(i) = files.iter().position(|p| *p == self.path) {
            files.remove(i);
        }
    }
}

fn toValue<T: Serialize>(v: &T) -> ApiResult {
    serde_json::to_value(v).map_err(|e| format!("Erro interno: {e}"))
}

fn memoryMb() -> f64 {
    let mut c = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
    if unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) }.is_ok() { c.WorkingSetSize as f64 / (1024.0 * 1024.0) } else { 0.0 }
}

fn keepHns(c: &Config) -> i64 {
    ((c.buffer.seconds as f64 + c.video.keyframeIntervalSeconds as f64) * 1e7).round() as i64
}

fn bufferKeyOf(c: &Config) -> Option<(BufferStorage, String)> {
    if !c.buffer.enabled {
        return None;
    }
    let dir = if c.buffer.storage == BufferStorage::Disk { c.buffer.directory.clone() } else { String::new() };
    Some((c.buffer.storage, dir))
}

fn formatClock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

struct ClipGuard<'a>(&'a AtomicUsize);

impl Drop for ClipGuard<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Engine {
    pub fn new(store: ConfigStore, config: Config, bus: EventBus, sounds: Arc<Sounds>) -> Arc<Self> {
        let videoPriority = std::env::var("LANCE_VIDEO_PRIORITY").ok().and_then(|v| v.trim().parse::<i32>().ok()).map_or(defaultVideoPriority, |p| p.clamp(-2, 2));
        let meter = Meter { at: Instant::now(), cycles: crate::util::processCycles(), tsc: crate::util::tsc(), encoded: 0, cpu: 0.0, fps: 0.0 };
        let engine = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            store,
            config: Mutex::new(config),
            bus,
            sounds,
            hooks: Mutex::new(Hooks::default()),
            ticker: Mutex::new(None),
            applyLock: Mutex::new(()),
            hub: Hub::new(),
            pipes: Mutex::new(Pipes::default()),
            plan: Mutex::new(Plan::default()),
            reconcileLock: Mutex::new(()),
            supervisor: Mutex::new(None),
            actions: Mutex::new(None),
            recorder: Mutex::new(None),
            recordLock: Mutex::new(()),
            recordingWanted: AtomicBool::new(false),
            voiceTestMode: AtomicBool::new(false),
            voiceTestOwner: Mutex::new(None),
            activeClips: AtomicUsize::new(0),
            clipFiles: Mutex::new(Vec::new()),
            abandonClips: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            meter: Mutex::new(meter),
            lastClip: Mutex::new(None),
            ipcError: Mutex::new(None),
            videoPriority,
        });
        engine.startActions();
        engine
    }

    fn arc(&self) -> Option<Arc<Self>> {
        self.me.upgrade()
    }

    fn startActions(&self) {
        let (tx, rx) = unbounded::<Action>();
        let weak = self.me.clone();
        let spawned = std::thread::Builder::new().name("lance-actions".into()).spawn(move || {
            crate::util::setThreadBelowNormal();
            while let Ok(a) = rx.recv() {
                let Some(engine) = weak.upgrade() else { break };
                match a {
                    Action::Hotkey(b) => engine.handleHotkey(&b),
                    Action::Tray(c) => engine.handleTray(c),
                    Action::Voice(v) => engine.handleVoice(v),
                    Action::Stop => break,
                }
            }
        });
        match spawned {
            Ok(h) => *self.actions.lock() = Some((tx, h)),
            Err(e) => log::error!("não foi possível iniciar a fila de ações: {e}"),
        }
    }

    pub fn post(&self, action: Action) {
        if let Some((tx, _)) = self.actions.lock().as_ref() {
            let _ = tx.send(action);
        }
    }

    pub fn start(&self) {
        let (tx, rx) = unbounded::<Ctl>();
        let weak = self.me.clone();
        let spawned = std::thread::Builder::new().name("lance-engine".into()).spawn(move || {
            crate::util::setThreadBelowNormal();
            loop {
                let msg = rx.recv_timeout(Duration::from_secs(1));
                if matches!(msg, Ok(Ctl::Stop) | Err(crossbeam_channel::RecvTimeoutError::Disconnected)) {
                    break;
                }
                let Some(engine) = weak.upgrade() else { break };
                while let Ok(m) = rx.try_recv() {
                    if matches!(m, Ctl::Stop) {
                        return;
                    }
                }
                engine.reconcile();
                engine.periodic();
            }
        });
        match spawned {
            Ok(h) => {
                *self.supervisor.lock() = Some((tx.clone(), h));
                let _ = tx.send(Ctl::Reconcile);
            }
            Err(e) => log::error!("não foi possível iniciar o motor: {e}"),
        }
        self.recoverRecordings();
    }

    fn recoverRecordings(&self) {
        let dir = PathBuf::from(&self.config.lock().output.recordingsDirectory);
        let spawned = std::thread::Builder::new().name("lance-recovery".into()).spawn(move || {
            crate::util::setThreadBelowNormal();
            for (path, result) in recoverDir(&dir) {
                match result {
                    Ok(Recovered::Repaired { seconds }) => log::warn!("gravação interrompida recuperada: {} ({seconds:.1} s)", path.display()),
                    Ok(Recovered::Empty) => log::warn!("gravação interrompida sem vídeo apagada: {}", path.display()),
                    Ok(Recovered::Busy) => log::info!("gravação {} ainda está aberta; recuperação adiada", path.display()),
                    Ok(Recovered::Finished) => {}
                    Err(e) => log::error!("não foi possível recuperar {}: {e:#}", path.display()),
                }
            }
        });
        if let Err(e) = spawned {
            log::error!("não foi possível iniciar a recuperação de gravações: {e}");
        }
    }

    fn setVoiceTest(&self, enabled: bool) {
        self.voiceTestMode.store(enabled, Ordering::Release);
        if let Some(v) = self.pipes.lock().voice.as_ref() {
            v.setTestMode(enabled);
        }
        self.kick();
    }

    fn endVoiceTest(&self, why: &str, owner: impl Fn(u64, Instant) -> bool) {
        let ended = {
            let mut o = self.voiceTestOwner.lock();
            if o.is_some_and(|(c, t)| owner(c, t)) {
                *o = None;
                true
            } else {
                false
            }
        };
        if ended {
            log::info!("voz: modo de teste desligado ({why})");
            self.setVoiceTest(false);
        }
    }

    pub fn voiceTestActive(&self) -> bool {
        self.voiceTestMode.load(Ordering::Acquire)
    }

    pub fn setIpcError(&self, error: Option<String>) {
        *self.ipcError.lock() = error;
        self.refreshTray();
    }

    fn kick(&self) {
        if let Some((tx, _)) = self.supervisor.lock().as_ref() {
            let _ = tx.send(Ctl::Reconcile);
        }
    }

    pub fn setConfigListener(&self, listener: ConfigListener) {
        self.hooks.lock().onConfig = Some(listener);
    }

    pub fn setQuitListener(&self, listener: QuitListener) {
        self.hooks.lock().onQuit = Some(listener);
    }

    pub fn setTray(&self, tray: TrayHandle) {
        self.hooks.lock().tray = Some(tray);
        self.refreshTray();
    }

    pub fn config(&self) -> Config {
        self.config.lock().clone()
    }

    pub fn bus(&self) -> &EventBus {
        &self.bus
    }

    fn reconcile(&self) {
        if self.stopping.load(Ordering::Acquire) {
            return;
        }
        let _guard = self.reconcileLock.lock();
        let c = self.config();
        let need = c.buffer.enabled || self.recordingWanted.load(Ordering::Acquire);
        self.reconcileBuffer(&c);
        self.reconcileVideo(&c, need);
        self.reconcileAudio(&c, need);
        self.reconcileVoice(&c);
    }

    fn reconcileBuffer(&self, c: &Config) {
        let want = bufferKeyOf(c);
        let keep = keepHns(c);
        let (current, retryAt) = {
            let p = self.plan.lock();
            (p.bufferKey.clone(), p.bufferRetryAt)
        };
        if want == current {
            if want.is_some() {
                if let Some(b) = self.hub.state.lock().buffer.as_mut() {
                    if b.keepHns() != keep {
                        b.setKeep(keep);
                    }
                }
            }
            return;
        }
        if retryAt.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let created = match &want {
            None => Ok(None),
            Some((storage, dir)) => {
                let dir = (*storage == BufferStorage::Disk).then(|| PathBuf::from(dir));
                ReplayBuffer::new(dir, *storage, keep).map(Some)
            }
        };
        match created {
            Ok(buffer) => {
                let enabled = buffer.is_some();
                let old = self.hub.state.lock().setBuffer(buffer);
                drop(old);
                let mut p = self.plan.lock();
                p.bufferKey = want.clone();
                p.bufferError = None;
                p.bufferRetryAt = None;
                if enabled {
                    log::info!("buffer: {:?} em {:?}, guardando {:.0} s", want.as_ref().map(|w| w.0), want.as_ref().map(|w| w.1.as_str()), keep as f64 / 1e7);
                }
            }
            Err(e) => {
                let message = format!("Não foi possível criar o buffer de replay: {e:#}");
                log::error!("{message}");
                let old = self.hub.state.lock().setBuffer(None);
                drop(old);
                let mut p = self.plan.lock();
                p.bufferKey = None;
                p.bufferError = Some(message);
                p.bufferRetryAt = Some(Instant::now() + retryEvery * 2);
            }
        }
    }

    fn reconcileVideo(&self, c: &Config, need: bool) {
        let want = need.then(|| c.video.clone());
        if self.plan.lock().videoKey == want {
            return;
        }
        let old = self.pipes.lock().video.take();
        drop(old);
        let started = match &want {
            Some(v) => match VideoPipe::start(v.clone(), self.hub.clone(), self.videoPriority) {
                Ok(p) => Some(p),
                Err(e) => {
                    log::error!("vídeo: não foi possível iniciar: {e:#}");
                    None
                }
            },
            None => None,
        };
        let running = started.is_some();
        self.pipes.lock().video = started;
        let mut p = self.plan.lock();
        p.videoKey = if running || want.is_none() { want } else { None };
        p.lastMonitorCheck = None;
    }

    fn reconcileAudio(&self, c: &Config, need: bool) {
        let want = need.then(|| AudioKey::of(&c.audio));
        let (current, retry, running) = {
            let p = self.plan.lock();
            (p.audioKey.clone(), p.audioRetryAt, self.pipes.lock().audio.is_some())
        };
        let due = want.is_some() && !running && retry.is_some_and(|t| Instant::now() >= t);
        if want == current && !due {
            if running {
                let names: Vec<String> = c.audio.tracks.iter().map(|t| t.name.clone()).collect();
                self.hub.state.lock().renameAudio(&names);
            }
            return;
        }
        let mut p = self.plan.lock();
        p.audioKey = want.clone();
        p.audioProgress = None;
        if want.is_none() {
            p.audioError = None;
            p.audioRetryAt = None;
            drop(p);
            let old = self.pipes.lock().audio.take();
            drop(old);
            return;
        }
        drop(p);
        let result = AudioPipe::start(&c.audio, self.hub.clone(), self.bus.clone());
        let old = self.pipes.lock().audio.take();
        drop(old);
        let mut p = self.plan.lock();
        match result {
            Ok(pipe) => {
                let mut pipes = self.pipes.lock();
                pipes.audio = Some(pipe);
                if let Some(v) = pipes.video.as_ref() {
                    v.requestIdr();
                }
                p.audioError = None;
                p.audioRetryAt = None;
            }
            Err(e) => {
                let message = format!("Áudio indisponível: {e:#}");
                if p.audioError.as_deref() != Some(message.as_str()) {
                    log::error!("{message}");
                }
                p.audioError = Some(message);
                p.audioRetryAt = Some(Instant::now() + retryEvery);
            }
        }
    }

    fn voiceCallbacks(&self) -> (CommandFn, HeardFn) {
        let weak = self.me.clone();
        let onCommand: CommandFn = Arc::new(move |cmd| {
            if let Some(e) = weak.upgrade() {
                e.post(Action::Voice(cmd));
            }
        });
        let weak = self.me.clone();
        let onHeard: HeardFn = Arc::new(move |heard| {
            if let Some(e) = weak.upgrade() {
                e.voiceHeard(heard);
            }
        });
        (onCommand, onHeard)
    }

    fn voiceHeard(&self, heard: VoiceHeard) {
        log::info!("voz: '{}' conf {:.2} aceito {} {:?}", heard.text, heard.confidence, heard.accepted, heard.reason);
        if heard.accepted && self.config.lock().voice.confirmationSound {
            self.sounds.play(Cue::VoiceHeard);
        }
        self.bus.emit(events::voiceHeard, &heard);
    }

    fn reconcileVoice(&self, c: &Config) {
        let test = self.voiceTestMode.load(Ordering::Acquire);
        let want = (c.voice.enabled || test).then(|| VoiceConfig { enabled: true, ..c.voice.clone() });
        if self.plan.lock().voiceKey == want {
            if let Some(v) = self.pipes.lock().voice.as_ref() {
                v.setTestMode(test);
            }
            return;
        }
        let (oldVoice, oldFeeder) = {
            let mut p = self.pipes.lock();
            (p.voice.take(), p.feeder.take())
        };
        drop(oldFeeder);
        drop(oldVoice);
        let mut error = None;
        if let Some(v) = &want {
            let (onCommand, onHeard) = self.voiceCallbacks();
            match startEngine(v, onCommand.clone(), onHeard.clone()) {
                Ok(engine) => {
                    engine.setTestMode(self.voiceTestMode.load(Ordering::Acquire));
                    let weak = self.me.clone();
                    let isTest: TestFn = Arc::new(move || weak.upgrade().is_some_and(|e| e.voiceTestMode.load(Ordering::Acquire)));
                    let feeder = WavFeeder::fromEnv(v, onCommand, onHeard, isTest);
                    let mut p = self.pipes.lock();
                    p.voice = Some(Arc::new(engine));
                    p.feeder = feeder;
                }
                Err(e) => {
                    log::error!("voz: {e}");
                    error = Some(e);
                }
            }
        }
        let mut p = self.plan.lock();
        p.voiceKey = want;
        p.voiceError = error;
    }

    fn watchStalls(&self) {
        let c = self.config();
        let need = c.buffer.enabled || self.recordingWanted.load(Ordering::Acquire);
        let now = Instant::now();
        let (videoPackets, audioPackets) = {
            let h = self.hub.state.lock();
            (h.videoPackets, h.audioPackets)
        };
        let (videoRunning, audioRunning) = {
            let pipes = self.pipes.lock();
            (pipes.video.as_ref().is_some_and(|v| v.shared.status.lock().running), pipes.audio.is_some() && !c.audio.tracks.is_empty())
        };
        let mut p = self.plan.lock();
        let videoIdle = match (need && videoRunning, p.videoProgress.as_mut()) {
            (true, Some(g)) => g.idleFor(videoPackets, now),
            (true, None) => {
                p.videoProgress = Some(Progress::new(videoPackets, now));
                Duration::ZERO
            }
            (false, _) => {
                p.videoProgress = None;
                Duration::ZERO
            }
        };
        let audioIdle = match (need && audioRunning, p.audioProgress.as_mut()) {
            (true, Some(g)) => g.idleFor(audioPackets, now),
            (true, None) => {
                p.audioProgress = Some(Progress::new(audioPackets, now));
                Duration::ZERO
            }
            (false, _) => {
                p.audioProgress = None;
                Duration::ZERO
            }
        };
        let videoStalled = videoIdle >= stallLimit;
        let audioStalled = audioIdle >= stallLimit;
        if !videoStalled && !audioStalled {
            if videoIdle.is_zero() && audioIdle.is_zero() {
                p.stallError = None;
            }
            return;
        }
        let message = if videoStalled { format!("O vídeo parou de chegar há {} s; reiniciando a captura", videoIdle.as_secs()) } else { format!("O áudio parou de chegar há {} s; reiniciando o áudio", audioIdle.as_secs()) };
        log::error!("{message}");
        p.stallError = Some(message);
        if videoStalled {
            p.videoKey = None;
            p.videoProgress = None;
        }
        if audioStalled {
            p.audioKey = None;
            p.audioProgress = None;
        }
        drop(p);
        let (video, audio) = {
            let mut pipes = self.pipes.lock();
            (if videoStalled { pipes.video.take() } else { None }, if audioStalled { pipes.audio.take() } else { None })
        };
        let spawned = std::thread::Builder::new().name("lance-reaper".into()).spawn(move || {
            drop(video);
            drop(audio);
        });
        if let Err(e) = spawned {
            log::error!("não foi possível descartar o pipeline travado: {e}");
        }
        self.kick();
    }

    fn periodic(&self) {
        self.watchStalls();
        self.endVoiceTest("tempo esgotado", |_, since| since.elapsed() >= voiceTestTimeout);
        let due = {
            let mut p = self.plan.lock();
            let due = p.lastMonitorCheck.is_none_or(|t| t.elapsed() >= monitorCheckEvery);
            if due {
                p.lastMonitorCheck = Some(Instant::now());
            }
            due
        };
        if !due {
            return;
        }
        let shared = self.pipes.lock().video.as_ref().map(|v| v.shared.clone());
        if let Some(s) = shared {
            if !s.monitorId.is_empty() {
                let next = match monitorExists(&s.monitorId) {
                    Some(true) => monitorPresent,
                    Some(false) => monitorMissing,
                    None => return,
                };
                let previous = s.monitor.swap(next, Ordering::AcqRel);
                if previous != next && next == monitorMissing {
                    log::warn!("monitor {} sumiu da lista de saídas", s.monitorId);
                }
            }
        }
    }

    fn voiceState(&self, c: &Config) -> VoiceState {
        let wanted = c.voice.enabled || self.voiceTestMode.load(Ordering::Acquire);
        if !wanted {
            return VoiceState::Off;
        }
        if let Some(v) = self.pipes.lock().voice.as_ref() {
            return v.state();
        }
        if self.plan.lock().voiceError.is_some() { VoiceState::Unavailable } else { VoiceState::Off }
    }

    fn sampleMeter(&self, encoded: u64) -> (f64, f64) {
        let mut m = self.meter.lock();
        let elapsed = m.at.elapsed().as_secs_f64();
        if elapsed >= 0.5 {
            let cycles = crate::util::processCycles();
            let tsc = crate::util::tsc();
            let dt = tsc.saturating_sub(m.tsc);
            if dt > 0 {
                m.cpu = cycles.saturating_sub(m.cycles) as f64 / dt as f64 * 100.0;
            }
            m.fps = encoded.saturating_sub(m.encoded) as f64 / elapsed;
            m.at = Instant::now();
            m.cycles = cycles;
            m.tsc = tsc;
            m.encoded = encoded;
        }
        ((m.cpu * 100.0).round() / 100.0, (m.fps * 10.0).round() / 10.0)
    }

    pub fn status(&self) -> Status {
        let c = self.config();
        let need = c.buffer.enabled || self.recordingWanted.load(Ordering::Acquire);
        let (buffered, bufferBytes, dropped, writeError, recNewest, recFirst, videoPackets) = {
            let h = self.hub.state.lock();
            let (buffered, bytes, dropped, err) = match h.buffer.as_ref() {
                Some(b) => (b.bufferedHns(), b.bytes(), b.droppedPackets(), b.health().or_else(|| h.pushHealth())),
                None => (0, 0, 0, None),
            };
            let rec = h.recording.as_ref();
            (buffered, bytes, dropped + rec.map_or(0, |r| r.dropped), err, rec.map(|r| r.newestPts), rec.and_then(|r| r.firstPts), h.videoPackets)
        };
        let buffered = buffered.min(c.buffer.seconds as i64 * 10_000_000);
        let (video, audioTracks) = {
            let p = self.pipes.lock();
            (p.video.as_ref().map(|v| v.shared.status.lock().clone()), p.audio.as_ref().map(|a| a.trackStatus()))
        };
        let voice = self.voiceState(&c);
        let (recordingPath, recError) = match self.recorder.lock().as_ref() {
            Some(r) => (Some(r.path.lock().to_string_lossy().into_owned()), r.error.lock().clone()),
            None => (None, None),
        };
        let recording = recordingPath.is_some();
        let recordingSeconds = match (recFirst, recNewest) {
            (Some(f), Some(n)) if n > f => (n - f) as f64 / 1e7,
            _ => 0.0,
        };
        let v = video.clone().unwrap_or_default();
        let (cpuPercent, fps) = self.sampleMeter(videoPackets);
        let plan = self.plan.lock();
        let state = if !need {
            EngineState::Paused
        } else if v.running {
            EngineState::Running
        } else if v.error.is_some() || plan.videoKey.is_none() {
            EngineState::Error
        } else {
            EngineState::Starting
        };
        let voiceError = if c.voice.enabled { plan.voiceError.clone() } else { None };
        let lastError = v.error.clone().or_else(|| plan.stallError.clone()).or_else(|| plan.audioError.clone()).or_else(|| plan.bufferError.clone()).or(writeError).or(recError).or(voiceError);
        let audioTracks = audioTracks.filter(|t| !t.is_empty()).unwrap_or_else(|| c.audio.tracks.iter().map(|t| TrackStatus { id: t.id.clone(), name: t.name.clone(), activeSources: Vec::new() }).collect());
        Status {
            state,
            bufferEnabled: c.buffer.enabled,
            bufferedSeconds: (buffered as f64 / 1e6).round() / 10.0,
            bufferTargetSeconds: c.buffer.seconds,
            bufferBytes,
            recording,
            recordingSeconds: (recordingSeconds * 10.0).round() / 10.0,
            recordingPath,
            voice,
            voiceTestMode: self.voiceTestActive(),
            encoder: v.encoder.clone(),
            captureMethod: v.method.clone(),
            monitorId: if v.monitorId.is_empty() { c.video.monitorId.clone() } else { v.monitorId.clone() },
            width: v.width,
            height: v.height,
            fps: if v.running { fps } else { 0.0 },
            repeatedFrames: v.repeated,
            droppedFrames: v.late + dropped,
            cpuPercent,
            memoryMb: (memoryMb() * 10.0).round() / 10.0,
            audioTracks,
            lastError,
        }
    }

    pub fn tooltip(&self) -> String {
        let clips = self.activeClips.load(Ordering::Acquire);
        if self.stopping.load(Ordering::Acquire) && clips > 0 {
            return format!("Lance\nSalvando {clips} clipe(s) antes de sair…");
        }
        let c = self.config();
        let buffered = self.hub.state.lock().buffer.as_ref().map_or(0, |b| b.bufferedHns()) as f64 / 1e7;
        let buffer = if !c.buffer.enabled {
            "Buffer pausado".to_string()
        } else {
            let target = c.buffer.seconds as f64 / 60.0;
            format!("Buffer: {:.1} de {:.0} min", (buffered / 60.0).min(target), target).replace('.', ",")
        };
        let recSeconds = if self.recorder.lock().is_some() { self.hub.state.lock().recording.as_ref().map(|r| match r.firstPts { Some(f) if r.newestPts > f => (r.newestPts - f) as f64 / 1e7, _ => 0.0 }) } else { None };
        let recText = recSeconds.map(|s| format!(" · Gravando {}", formatClock(s))).unwrap_or_default();
        let voice = match self.voiceState(&c) {
            VoiceState::Off => "Voz: desligada",
            VoiceState::Unavailable => "Voz: indisponível",
            _ => "Voz: ligada",
        };
        let mut text = format!("Lance\n{buffer}{recText}\n{voice}");
        if self.ipcError.lock().is_some() {
            text = format!("Lance\nApp não consegue conectar (pipe ocupado)\n{buffer}{recText}");
        } else if let Some(last) = self.lastClip.lock().as_ref() {
            text.push_str(&format!("\nÚltimo clipe: {last}"));
        }
        text.chars().take(120).collect()
    }

    pub fn menuState(&self) -> TrayMenuState {
        let c = self.config.lock().clone();
        TrayMenuState { recording: self.recorder.lock().is_some(), voiceEnabled: c.voice.enabled, bufferEnabled: c.buffer.enabled }
    }

    fn refreshTray(&self) {
        let tray = self.hooks.lock().tray.clone();
        if let Some(t) = tray {
            t.setTooltip(&self.tooltip());
        }
    }

    pub fn emitStatus(&self) {
        if self.bus.wants(events::status) {
            self.bus.emit(events::status, &self.status());
        }
    }

    pub fn startTicker(self: &Arc<Self>) {
        let (tx, rx) = bounded::<()>(1);
        let weak = Arc::downgrade(self);
        let handle = std::thread::Builder::new().name("lance-status".into()).spawn(move || {
            crate::util::setThreadBelowNormal();
            let mut n = 0u64;
            while let Err(crossbeam_channel::RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_secs(1)) {
                let Some(engine) = weak.upgrade() else { break };
                engine.emitStatus();
                n += 1;
                if n.is_multiple_of(5) {
                    engine.refreshTray();
                }
            }
        });
        match handle {
            Ok(h) => *self.ticker.lock() = Some((tx, h)),
            Err(e) => log::error!("não foi possível iniciar o status periódico: {e}"),
        }
    }

    pub fn stop(&self) {
        self.stopWithin(quitClipWait);
    }

    fn claimClip(&self, path: &Path) -> bool {
        let mut files = self.clipFiles.lock();
        if self.abandonClips.load(Ordering::Acquire) {
            return false;
        }
        if let Some(i) = files.iter().position(|p| p == path) {
            files.remove(i);
        }
        true
    }

    fn waitForClips(&self, limit: Duration) {
        let deadline = Instant::now() + limit;
        let mut nextNote = Instant::now();
        while self.activeClips.load(Ordering::Acquire) > 0 && Instant::now() < deadline {
            if Instant::now() >= nextNote {
                log::info!("encerramento: aguardando {} clipe(s) terminar(em) de salvar", self.activeClips.load(Ordering::Acquire));
                self.refreshTray();
                nextNote = Instant::now() + Duration::from_secs(5);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if self.activeClips.load(Ordering::Acquire) == 0 {
            return;
        }
        let files = {
            let mut f = self.clipFiles.lock();
            self.abandonClips.store(true, Ordering::Release);
            std::mem::take(&mut *f)
        };
        for path in files {
            match std::fs::remove_file(&path) {
                Ok(()) => log::warn!("encerramento: clipe incompleto apagado: {}", path.display()),
                Err(e) => log::error!("encerramento: não foi possível apagar o clipe incompleto {}: {e}", path.display()),
            }
        }
    }

    pub fn stopWithin(&self, clipWait: Duration) {
        if self.stopping.swap(true, Ordering::AcqRel) {
            return;
        }
        let t0 = Instant::now();
        if let Some((tx, h)) = self.ticker.lock().take() {
            let _ = tx.send(());
            let _ = h.join();
        }
        if self.recorder.lock().is_some() {
            match self.stopRecordingInner(Trigger::Ui) {
                Ok(saved) => log::info!("gravação finalizada no encerramento: {}", saved.path),
                Err(e) => log::error!("falha ao finalizar a gravação no encerramento: {e}"),
            }
        }
        if let Some((tx, h)) = self.supervisor.lock().take() {
            let _ = tx.send(Ctl::Stop);
            let _ = h.join();
        }
        if let Some((tx, h)) = self.actions.lock().take() {
            let _ = tx.send(Action::Stop);
            if h.thread().id() != std::thread::current().id() {
                let _ = h.join();
            }
        }
        self.waitForClips(clipWait);
        let pipes = std::mem::take(&mut *self.pipes.lock());
        drop(pipes);
        let old = self.hub.state.lock().setBuffer(None);
        drop(old);
        log::info!("motor parado em {} ms", t0.elapsed().as_millis());
    }

    fn applyConfig(&self, config: Config) -> Result<Config, String> {
        let _guard = self.applyLock.lock();
        self.applyLocked(config)
    }

    fn applyLocked(&self, config: Config) -> Result<Config, String> {
        let (saved, issues) = self.store.apply(config)?;
        for i in &issues {
            log::info!("configuração ajustada: {i}");
        }
        let previousMonitor = std::mem::replace(&mut *self.config.lock(), saved.clone()).video.monitorId;
        if saved.video.monitorId != previousMonitor && shouldWaitForMonitor(&saved.video.monitorId, monitorExists(&saved.video.monitorId)) {
            log::warn!("configuração: monitor {} não está conectado", saved.video.monitorId);
            self.bus.emitError(&format!("O monitor {} não está conectado; a captura fica parada até ele voltar", saved.video.monitorId));
        }
        self.sounds.configure(saved.general.soundVolume, saved.general.playSounds);
        let warnings = {
            let hooks = self.hooks.lock();
            hooks.onConfig.as_ref().map(|f| f(&saved)).unwrap_or_default()
        };
        for w in warnings {
            self.bus.emitError(&w);
        }
        self.kick();
        self.bus.emit(events::configChanged, &saved);
        self.emitStatus();
        self.refreshTray();
        Ok(saved)
    }

    fn mutateConfig(&self, f: impl FnOnce(&mut Config)) -> Result<Config, String> {
        let _guard = self.applyLock.lock();
        let mut c = self.config();
        f(&mut c);
        self.applyLocked(c)
    }

    fn reportFailure(&self, what: &str, error: &str) {
        log::warn!("{what}: {error}");
        self.sounds.play(Cue::Error);
        self.bus.emitError(error);
    }

    pub fn clipFrom(&self, seconds: u32, trigger: Trigger) -> ApiResult {
        match self.makeClip(seconds, trigger) {
            Ok(saved) => toValue(&saved),
            Err(e) => {
                if trigger != Trigger::Ui {
                    self.reportFailure("clipe", &e);
                } else {
                    log::warn!("clipe: {e}");
                }
                Err(e)
            }
        }
    }

    pub fn clipAsync(&self, seconds: u32, trigger: Trigger) {
        let Some(engine) = self.arc() else { return };
        let spawned = std::thread::Builder::new().name("lance-clip".into()).spawn(move || {
            let _ = engine.clipFrom(seconds, trigger);
        });
        if let Err(e) = spawned {
            self.reportFailure("clipe", &format!("Não foi possível iniciar o clipe: {e}"));
        }
    }

    fn makeClip(&self, seconds: u32, trigger: Trigger) -> Result<ClipSaved, String> {
        if self.stopping.load(Ordering::Acquire) {
            return Err("O Lance está encerrando".into());
        }
        self.activeClips.fetch_add(1, Ordering::AcqRel);
        let _guard = ClipGuard(&self.activeClips);
        crate::util::setThreadBelowNormal();
        let requested = Instant::now();
        let now = nowHns();
        let c = self.config();
        if !c.buffer.enabled {
            return Err(bufferOff.into());
        }
        let seconds = seconds.clamp(minClipSeconds, maxBufferSeconds);
        let target = c.buffer.seconds.max(1);
        let capped = seconds >= target;
        let seconds = seconds.min(target);
        if self.hub.state.lock().buffer.is_none() {
            return Err(self.plan.lock().bufferError.clone().unwrap_or_else(|| bufferStarting.into()));
        }
        let deadline = Instant::now() + freshWait;
        loop {
            let fresh = self.hub.state.lock().freshUntil();
            if fresh.is_some_and(|f| f >= now) || Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let waited = requested.elapsed();
        let view = self.hub.state.lock().buffer.as_ref().ok_or_else(|| bufferOff.to_string())?.view().map_err(|e| format!("{e:#}"))?;
        let mut plans = view.snapshotPlans(now - seconds as i64 * 10_000_000, now, capped).map_err(|e| format!("{e:#}"))?;
        drop(view);
        let mut idList: Vec<Vec<String>> = {
            let h = self.hub.state.lock();
            plans.iter().map(|p| h.idsFor(p.epoch)).collect()
        };
        let (Some(plan), Some(ids)) = (plans.pop(), idList.pop()) else { return Err("O buffer ainda não tem vídeo".into()) };
        if plan.packetCount() == 0 {
            return Err("O buffer ainda não tem vídeo".into());
        }
        let dir = PathBuf::from(&c.output.clipsDirectory);
        let (path, file) = clip::reserveName(&dir, &crate::util::localTime().fileStamp()).map_err(|e| format!("Não foi possível criar o arquivo do clipe: {e:#}"))?;
        let t = Instant::now();
        let (saved, written) = self.writeClip(&plan, &ids, &c, &path, file, trigger)?;
        let writeMs = t.elapsed().as_millis();
        let startHns = plan.startHns;
        drop(plan);
        let duration = written.durationHns as f64 / 1e7;
        let (mib, waitMs) = (written.bytes as f64 / 1048576.0, waited.as_millis());
        log::info!("clipe salvo: {} ({duration:.2} s pedidos {seconds} s, {} pacotes, {mib:.1} MiB, espera {waitMs} ms, escrita {writeMs} ms, startHns {startHns}, pedido em {now}, {trigger:?}, {} parte(s) anterior(es))", path.display(), written.packets, plans.len());
        self.bus.emit(events::clipSaved, &saved);
        self.sounds.play(Cue::ClipSaved);
        let stamp = crate::util::localTime();
        *self.lastClip.lock() = Some(format!("{:02}:{:02} ({:.0} s)", stamp.hour, stamp.minute, duration));
        self.refreshTray();
        if !plans.is_empty() {
            self.writeOlderParts(plans, idList, path, c, trigger);
        }
        Ok(saved)
    }

    fn writeClip(&self, plan: &SnapshotPlan<TrackSpec>, ids: &[String], c: &Config, path: &Path, file: File, trigger: Trigger) -> Result<(ClipSaved, clip::Written), String> {
        let names: Vec<Option<String>> = ids.iter().map(|id| c.audio.tracks.iter().find(|t| &t.id == id).map(|t| t.name.clone())).collect();
        let tracks = clip::withNames(&plan.tracks, &names);
        let _tracked = ClipFile::track(&self.clipFiles, path);
        let written = match clip::writePlan(plan, tracks.clone(), file) {
            Ok(w) => w,
            Err(e) => {
                let _ = std::fs::remove_file(path);
                return Err(format!("Não foi possível salvar o clipe: {e:#}"));
            }
        };
        if !self.claimClip(path) {
            let _ = std::fs::remove_file(path);
            return Err("O Lance encerrou antes de terminar o clipe".into());
        }
        let meta = clip::buildMeta("clip", trigger, written.durationHns as f64 / 1e7, &tracks, ids);
        let sidecar = clip::writeSidecar(path, &meta).map_err(|e| format!("Não foi possível salvar os dados do clipe: {e:#}"))?;
        let saved = ClipSaved { path: path.to_string_lossy().into_owned(), sidecarPath: sidecar.to_string_lossy().into_owned(), seconds: meta.durationSeconds, trigger };
        Ok((saved, written))
    }

    fn writeOlderParts(&self, plans: Vec<SnapshotPlan<TrackSpec>>, idList: Vec<Vec<String>>, main: PathBuf, c: Config, trigger: Trigger) {
        let Some(engine) = self.arc() else { return };
        self.activeClips.fetch_add(1, Ordering::AcqRel);
        let spawned = std::thread::Builder::new().name("lance-clip-parts".into()).spawn(move || {
            let _guard = ClipGuard(&engine.activeClips);
            crate::util::setThreadBelowNormal();
            let dir = main.parent().map(Path::to_path_buf).unwrap_or_default();
            for (i, (plan, ids)) in plans.into_iter().zip(idList).enumerate() {
                let t = Instant::now();
                let result = clip::reserveStem(&dir, &clip::partStem(&main, i + 1)).map_err(|e| format!("Não foi possível criar o arquivo do clipe: {e:#}")).and_then(|(path, file)| engine.writeClip(&plan, &ids, &c, &path, file, trigger).map(|r| (path, r)));
                match result {
                    Ok((path, (saved, written))) => {
                        log::info!("clipe salvo (parte anterior {}): {} ({:.2} s, {} pacotes, época {}, escrita {} ms)", i + 1, path.display(), written.durationHns as f64 / 1e7, written.packets, plan.epoch, t.elapsed().as_millis());
                        engine.bus.emit(events::clipSaved, &saved);
                    }
                    Err(e) => engine.reportFailure("clipe (parte anterior)", &e),
                }
            }
        });
        if let Err(e) = spawned {
            self.activeClips.fetch_sub(1, Ordering::AcqRel);
            self.reportFailure("clipe", &format!("Não foi possível salvar a parte anterior do clipe: {e}"));
        }
    }

    fn startRecordingInner(&self, trigger: Trigger) -> Result<String, String> {
        let _g = self.recordLock.lock();
        if self.stopping.load(Ordering::Acquire) {
            return Err("O Lance está encerrando".into());
        }
        if let Some(r) = self.recorder.lock().as_ref() {
            return Ok(r.path.lock().to_string_lossy().into_owned());
        }
        self.recordingWanted.store(true, Ordering::Release);
        self.kick();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (video, audio) = {
                let h = self.hub.state.lock();
                (h.video.is_some(), h.audio.is_some())
            };
            let audioFailed = self.plan.lock().audioError.is_some();
            if video && (audio || audioFailed) {
                break;
            }
            if Instant::now() >= deadline || self.stopping.load(Ordering::Acquire) {
                self.recordingWanted.store(false, Ordering::Release);
                self.kick();
                let detail = self.status().lastError.unwrap_or_else(|| "o vídeo não iniciou".into());
                return Err(format!("Não foi possível começar a gravar: {detail}"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let c = self.config();
        let (tracks, ids) = self.hub.state.lock().layout().ok_or_else(|| "O vídeo parou antes de começar a gravar".to_string())?;
        let names: Vec<Option<String>> = ids.iter().map(|id| c.audio.tracks.iter().find(|t| &t.id == id).map(|t| t.name.clone())).collect();
        let tracks = clip::withNames(&tracks, &names);
        let bus = self.bus.clone();
        let sounds = self.sounds.clone();
        let onSegment = Box::new(move |saved: ClipSaved| {
            bus.emit(events::recordingSaved, &saved);
            sounds.play(Cue::RecordingStop);
        });
        let dir = PathBuf::from(&c.output.recordingsDirectory);
        let recorder = match Recorder::start(&dir, tracks.clone(), ids, trigger, onSegment) {
            Ok(r) => r,
            Err(e) => {
                self.recordingWanted.store(false, Ordering::Release);
                self.kick();
                return Err(format!("Não foi possível criar o arquivo da gravação: {e:#}"));
            }
        };
        let video = tracks.iter().find_map(|t| if let TrackSpec::Video(v) = t { Some(v.clone()) } else { None });
        let audio = tracks.iter().filter_map(|t| if let TrackSpec::Audio(a) = t { Some(a.clone()) } else { None }).collect();
        self.hub.state.lock().attachRecording(RecLink::new(recorder.tx.clone(), recorder.queued.clone(), video, audio));
        if let Some(v) = self.pipes.lock().video.as_ref() {
            v.requestIdr();
        }
        let path = recorder.path.lock().to_string_lossy().into_owned();
        *self.recorder.lock() = Some(recorder);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !self.hub.state.lock().recording.as_ref().is_some_and(|r| r.started()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        log::info!("gravação iniciada: {path} ({trigger:?})");
        self.sounds.play(Cue::RecordingStart);
        self.emitStatus();
        self.refreshTray();
        Ok(path)
    }

    fn stopRecordingInner(&self, trigger: Trigger) -> Result<ClipSaved, String> {
        let _g = self.recordLock.lock();
        let Some(recorder) = self.recorder.lock().take() else { return Err(notRecording.into()) };
        let stopAt = nowHns();
        if let Some(r) = self.hub.state.lock().recording.as_mut() {
            r.stopAt = Some(stopAt);
        }
        let deadline = Instant::now() + stopWait;
        while Instant::now() < deadline {
            if self.hub.state.lock().freshUntil().is_none_or(|f| f >= stopAt) {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let link = self.hub.state.lock().recording.take();
        drop(link);
        let result = recorder.finish();
        self.recordingWanted.store(false, Ordering::Release);
        self.kick();
        self.refreshTray();
        match result {
            Ok(Finished { mut saved, fresh }) => {
                saved.trigger = trigger;
                if fresh {
                    self.bus.emit(events::recordingSaved, &saved);
                }
                self.sounds.play(Cue::RecordingStop);
                self.emitStatus();
                Ok(saved)
            }
            Err(e) => {
                self.reportFailure("gravação", &e);
                Err(e)
            }
        }
    }

    pub fn toggleRecording(&self, trigger: Trigger) -> ApiResult {
        if self.recorder.lock().is_some() {
            let saved = self.stopRecordingInner(trigger)?;
            toValue(&saved)
        } else {
            let path = self.startRecordingInner(trigger)?;
            Ok(serde_json::json!({ "path": path }))
        }
    }

    pub fn isRecording(&self) -> bool {
        self.recorder.lock().is_some()
    }

    pub fn handleHotkey(&self, binding: &HotkeyBinding) {
        log::info!("atalho {} ({:?})", binding.keys, binding.action);
        let result = match &binding.action {
            HotkeyAction::Clip { seconds } => {
                self.clipAsync(*seconds, Trigger::Hotkey);
                Ok(())
            }
            HotkeyAction::ToggleRecording => self.toggleRecording(Trigger::Hotkey).map(|_| ()),
            HotkeyAction::ToggleVoice => self.mutateConfig(|c| c.voice.enabled = !c.voice.enabled).map(|_| ()),
            HotkeyAction::ToggleBuffer => self.mutateConfig(|c| c.buffer.enabled = !c.buffer.enabled).map(|_| ()),
        };
        if let Err(e) = result {
            self.reportFailure(&format!("atalho {}", binding.keys), &e);
        }
    }

    pub fn handleTray(&self, command: TrayCommand) {
        let result = match command {
            TrayCommand::OpenUi => uilaunch::launchUi().map(|_| ()).map_err(|e| e.to_string()),
            TrayCommand::ClipNow => {
                self.clipAsync(crate::tray::clipNowSeconds, Trigger::Tray);
                Ok(())
            }
            TrayCommand::ToggleRecording => self.toggleRecording(Trigger::Tray).map(|_| ()),
            TrayCommand::ToggleVoice => self.mutateConfig(|c| c.voice.enabled = !c.voice.enabled).map(|_| ()),
            TrayCommand::ToggleBuffer => self.mutateConfig(|c| c.buffer.enabled = !c.buffer.enabled).map(|_| ()),
            TrayCommand::Exit => {
                self.requestQuit();
                Ok(())
            }
        };
        if let Err(e) = result {
            self.reportFailure(&format!("bandeja {command:?}"), &e);
        }
    }

    pub fn handleVoice(&self, command: VoiceCommand) {
        log::info!("comando de voz: {}", command.label());
        let result = match command {
            VoiceCommand::Clip { seconds } => {
                self.clipAsync(seconds, Trigger::Voice);
                Ok(())
            }
            VoiceCommand::ClipDefault => {
                let seconds = self.config.lock().voice.defaultClipSeconds;
                self.clipAsync(seconds, Trigger::Voice);
                Ok(())
            }
            VoiceCommand::StartRecording => {
                if self.isRecording() {
                    Ok(())
                } else {
                    self.startRecordingInner(Trigger::Voice).map(|_| ())
                }
            }
            VoiceCommand::StopRecording => {
                if self.isRecording() {
                    self.stopRecordingInner(Trigger::Voice).map(|_| ())
                } else {
                    Ok(())
                }
            }
        };
        if let Err(e) = result {
            self.reportFailure("comando de voz", &e);
        }
    }

    pub fn announceShutdown(&self) {
        self.bus.emit(events::shuttingDown, &Value::Null);
    }

    pub fn requestQuit(&self) {
        self.announceShutdown();
        let hooks = self.hooks.lock();
        if let Some(q) = hooks.onQuit.as_ref() {
            q();
        }
    }

    fn withVoice<T>(&self, f: impl FnOnce(&VoiceEngine) -> Result<T, String>) -> Result<T, String> {
        let running = self.pipes.lock().voice.clone();
        if let Some(v) = running {
            return f(&v);
        }
        let c = self.config();
        let noop: CommandFn = Arc::new(|_| {});
        let (_, onHeard) = self.voiceCallbacks();
        let temp = startEngine(&c.voice, noop, onHeard)?;
        let r = f(&temp);
        drop(temp);
        r
    }
}

impl ApiHandler for Engine {
    fn getStatus(&self) -> ApiResult {
        toValue(&self.status())
    }

    fn getConfig(&self) -> ApiResult {
        toValue(&*self.config.lock())
    }

    fn setConfig(&self, config: Config) -> ApiResult {
        let saved = self.applyConfig(config)?;
        toValue(&saved)
    }

    fn listMonitors(&self) -> ApiResult {
        let list = monitors::listMonitors().map_err(|e| format!("Não foi possível listar os monitores: {e}"))?;
        toValue(&list)
    }

    fn listAudioDevices(&self) -> ApiResult {
        let list = lance_audio::listDevices().map_err(|e| format!("Não foi possível listar os dispositivos de áudio: {e:#}"))?;
        toValue(&list)
    }

    fn listAudioApps(&self) -> ApiResult {
        let list = lance_audio::listAudioApps().map_err(|e| format!("Não foi possível listar os aplicativos com áudio: {e:#}"))?;
        toValue(&list)
    }

    fn clip(&self, params: ClipParams) -> ApiResult {
        let seconds = clipSeconds(params.seconds, self.config.lock().voice.defaultClipSeconds);
        self.clipFrom(seconds, Trigger::Ui)
    }

    fn startRecording(&self) -> ApiResult {
        let path = self.startRecordingInner(Trigger::Ui)?;
        Ok(serde_json::json!({ "path": path }))
    }

    fn stopRecording(&self) -> ApiResult {
        let saved = self.stopRecordingInner(Trigger::Ui)?;
        toValue(&saved)
    }

    fn setBufferEnabled(&self, params: EnabledParams) -> ApiResult {
        self.mutateConfig(|c| c.buffer.enabled = params.enabled)?;
        toValue(&self.status())
    }

    fn setVoiceEnabled(&self, params: EnabledParams) -> ApiResult {
        self.mutateConfig(|c| c.voice.enabled = params.enabled)?;
        toValue(&self.status())
    }

    fn voiceTest(&self, params: EnabledParams) -> ApiResult {
        self.voiceTestFrom(params, 0)
    }

    fn voiceTestFrom(&self, params: EnabledParams, client: u64) -> ApiResult {
        *self.voiceTestOwner.lock() = params.enabled.then(|| (client, Instant::now()));
        self.setVoiceTest(params.enabled);
        Ok(Value::Null)
    }

    fn clientGone(&self, client: u64) {
        self.endVoiceTest(&format!("cliente IPC {client} desconectou"), |owner, _| owner == client);
    }

    fn calibrateWakeWord(&self, params: CalibrateParams) -> ApiResult {
        let bus = self.bus.clone();
        let samples = if params.samples == 0 { 3 } else { params.samples };
        let onProgress = move |p: CalibrationProgress| {
            bus.emit(events::calibrationProgress, &p);
        };
        let result = self.withVoice(|v| v.calibrate(&params.word, samples, &onProgress).map_err(|e| format!("{e:#}")))?;
        toValue(&result)
    }

    fn checkWords(&self, params: CheckWordsParams) -> ApiResult {
        let result = self.withVoice(|v| Ok(v.checkWords(&params.words)))?;
        toValue(&result)
    }

    fn shutdown(&self) -> ApiResult {
        log::info!("encerramento pedido via IPC");
        self.requestQuit();
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipSecondsTreatsZeroAsDefaultAndClamps() {
        assert_eq!(clipSeconds(None, 60), 60);
        assert_eq!(clipSeconds(Some(0), 60), 60);
        assert_eq!(clipSeconds(Some(3), 60), minClipSeconds);
        assert_eq!(clipSeconds(Some(30), 60), 30);
        assert_eq!(clipSeconds(Some(99_999), 60), maxBufferSeconds);
    }
}
