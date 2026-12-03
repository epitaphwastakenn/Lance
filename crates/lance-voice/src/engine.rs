use crate::audio::{Mic, defaultCaptureId, deviceActive};
use crate::calib::{SampleHeard, freeAlternatives};
use crate::detect::{Listener, SegEvent, Segmenter, frameLen, setReason};
use crate::vosk::{Model, Recognizer};
use crate::{CalibrationError, CommandSink, HeardSink};
use crossbeam_channel::{Receiver, Sender};
use parking_lot::{Condvar, Mutex};
use lance_ipc::VoiceState;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};

const pollInterval: Duration = Duration::from_millis(40);
const reopenDelay: Duration = Duration::from_secs(3);
const defaultCheckEvery: Duration = Duration::from_secs(3);
pub(crate) const calibrationTimeout: Duration = Duration::from_secs(30);

pub(crate) trait MicSource {
    fn id(&self) -> &str;
    fn isDirect(&self) -> bool;
    fn read(&mut self, out: &mut Vec<i16>) -> anyhow::Result<()>;
}

impl MicSource for Mic {
    fn id(&self) -> &str {
        Mic::id(self)
    }

    fn isDirect(&self) -> bool {
        Mic::isDirect(self)
    }

    fn read(&mut self, out: &mut Vec<i16>) -> anyhow::Result<()> {
        Mic::read(self, out)
    }
}

pub(crate) type MicOpener = Box<dyn FnMut(Option<&str>) -> anyhow::Result<Box<dyn MicSource>> + Send>;

pub(crate) fn systemMic() -> MicOpener {
    Box::new(|id| Ok(Box::new(Mic::open(id)?) as Box<dyn MicSource>))
}

pub(crate) struct Shared {
    pub stop: AtomicBool,
    pub testMode: AtomicBool,
    pub state: AtomicU8,
    pub frames: AtomicU64,
    pub utterances: AtomicU64,
    pub peak: AtomicU32,
    ready: Mutex<bool>,
    readyCv: Condvar
}

impl Shared {
    pub fn new(state: VoiceState) -> Shared {
        Shared { stop: AtomicBool::new(false), testMode: AtomicBool::new(false), state: AtomicU8::new(stateCode(state)), frames: AtomicU64::new(0), utterances: AtomicU64::new(0), peak: AtomicU32::new(0), ready: Mutex::new(false), readyCv: Condvar::new() }
    }

    pub fn starting() -> Shared {
        let s = Shared::new(VoiceState::Off);
        s.state.store(startingCode, Ordering::Relaxed);
        s
    }

    pub fn setState(&self, s: VoiceState) {
        self.state.store(stateCode(s), Ordering::Relaxed);
    }

    pub fn markReady(&self) {
        let mut r = self.ready.lock();
        if !*r {
            *r = true;
            self.readyCv.notify_all();
        }
    }

    pub fn waitReady(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut r = self.ready.lock();
        while !*r {
            if self.readyCv.wait_until(&mut r, deadline).timed_out() {
                break;
            }
        }
        *r
    }
}

pub(crate) const startingCode: u8 = 4;

pub(crate) fn stateCode(s: VoiceState) -> u8 {
    match s {
        VoiceState::Off => 0,
        VoiceState::Listening => 1,
        VoiceState::Hearing => 2,
        VoiceState::Unavailable => 3
    }
}

pub(crate) fn stateFromCode(c: u8) -> VoiceState {
    match c {
        1 => VoiceState::Listening,
        2 => VoiceState::Hearing,
        3 => VoiceState::Unavailable,
        _ => VoiceState::Off
    }
}

pub(crate) enum CalMsg {
    Sample(SampleHeard),
    Failed(CalibrationError)
}

pub(crate) struct CalJob {
    pub samples: u32,
    pub reply: Sender<CalMsg>
}

pub(crate) struct CalState {
    free: Recognizer,
    remaining: u32,
    reply: Sender<CalMsg>,
    since: Instant,
    freePrefix: String,
    audio: Vec<i16>
}

pub(crate) fn newCalState(model: &Arc<Model>, samples: u32, reply: Sender<CalMsg>) -> anyhow::Result<CalState> {
    let free = Recognizer::newFree(model, 16000.0, 5)?;
    Ok(CalState { free, remaining: samples.max(1), reply, since: Instant::now(), freePrefix: String::new(), audio: Vec::new() })
}

pub(crate) struct Worker {
    pub shared: Arc<Shared>,
    pub model: Arc<Model>,
    pub listener: Listener,
    pub micId: Option<String>,
    pub cooldown: Duration,
    pub onCommand: CommandSink,
    pub onHeard: HeardSink,
    pub control: Receiver<CalJob>,
    pub opener: MicOpener,
    pub micWait: Duration
}

impl Worker {
    pub fn run(mut self) {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        let mut seg = Segmenter::new();
        let mut mic: Option<Box<dyn MicSource>> = None;
        let mut nextOpen = Instant::now();
        let mut lastDefaultCheck = Instant::now();
        let mut pending: Vec<i16> = Vec::with_capacity(32000);
        let mut cal: Option<CalState> = None;
        let mut lastAccepted: Option<Instant> = None;
        let mut loggedFailure = false;
        let mut waiting: Option<(CalJob, Instant)> = None;
        while !self.shared.stop.load(Ordering::Relaxed) {
            let now = Instant::now();
            if mic.is_none() && now >= nextOpen {
                match (self.opener)(self.micId.as_deref()) {
                    Ok(m) => {
                        log::info!("voice: microphone opened ({}), conversion {}", m.id(), if m.isDirect() { "by Windows" } else { "own" });
                        mic = Some(m);
                        loggedFailure = false;
                        lastDefaultCheck = now;
                        self.shared.setState(VoiceState::Listening);
                    }
                    Err(e) => {
                        if !loggedFailure {
                            log::warn!("voice: microphone unavailable: {e:#}");
                            loggedFailure = true;
                        }
                        nextOpen = Instant::now() + reopenDelay;
                        self.shared.setState(VoiceState::Unavailable);
                    }
                }
                self.shared.markReady();
            }
            if cal.is_none() && waiting.is_none() {
                if let Ok(job) = self.control.try_recv() {
                    waiting = Some((job, Instant::now()));
                }
            }
            if let Some((job, since)) = waiting.take() {
                if mic.is_some() {
                    cal = self.startCalibration(job);
                    seg.reset();
                    self.listener.discard();
                    self.shared.setState(VoiceState::Listening);
                } else if since.elapsed() >= self.micWait || self.shared.stop.load(Ordering::Relaxed) {
                    let _ = job.reply.send(CalMsg::Failed(CalibrationError::NoMic));
                } else {
                    waiting = Some((job, since));
                }
            }
            if mic.is_some() && now.duration_since(lastDefaultCheck) >= defaultCheckEvery {
                lastDefaultCheck = now;
                if self.shouldReopen(mic.as_ref().map(|m| m.id()).unwrap_or_default()) {
                    log::info!("voice: microphone device changed, reopening");
                    mic = None;
                    nextOpen = now;
                    pending.clear();
                    seg.reset();
                    self.listener.discard();
                    continue;
                }
            }
            if let Some(m) = mic.as_mut() {
                if let Err(e) = m.read(&mut pending) {
                    log::warn!("voice: microphone capture error: {e:#}");
                    mic = None;
                    nextOpen = now + Duration::from_millis(500);
                    pending.clear();
                    seg.reset();
                    self.listener.discard();
                    self.shared.setState(VoiceState::Unavailable);
                }
            }
            self.processPending(&mut seg, &mut pending, &mut cal, &mut lastAccepted);
            if let Some(c) = cal.as_ref() {
                if c.since.elapsed() >= calibrationTimeout {
                    let _ = c.reply.send(CalMsg::Failed(CalibrationError::Timeout));
                    cal = None;
                    seg.reset();
                }
            }
            std::thread::park_timeout(pollInterval);
        }
        drop(mic);
        self.shared.setState(VoiceState::Off);
        unsafe { CoUninitialize() };
    }

    pub(crate) fn processPending(&mut self, seg: &mut Segmenter, pending: &mut Vec<i16>, cal: &mut Option<CalState>, lastAccepted: &mut Option<Instant>) {
        let mut off = 0;
        let mut peak = 0u16;
        while pending.len() - off >= frameLen {
            let frame = &pending[off..off + frameLen];
            peak = frame.iter().fold(peak, |m, s| m.max(s.unsigned_abs()));
            match cal.as_mut() {
                Some(c) => {
                    if Self::calibrationFrame(Some(&self.shared), seg, c, frame) {
                        *cal = None;
                    }
                }
                None => self.commandFrame(seg, frame, lastAccepted)
            }
            off += frameLen;
        }
        if off > 0 {
            self.shared.frames.fetch_add((off / frameLen) as u64, Ordering::Relaxed);
            self.shared.peak.fetch_max(peak as u32, Ordering::Relaxed);
        }
        pending.drain(..off);
    }

    fn shouldReopen(&self, current: &str) -> bool {
        match self.micId.as_deref().filter(|s| !s.is_empty()) {
            Some(wanted) => wanted != current && deviceActive(wanted),
            None => defaultCaptureId().map(|d| d != current).unwrap_or(false)
        }
    }

    fn startCalibration(&mut self, job: CalJob) -> Option<CalState> {
        match newCalState(&self.model, job.samples, job.reply.clone()) {
            Ok(c) => Some(c),
            Err(e) => {
                let _ = job.reply.send(CalMsg::Failed(CalibrationError::Other(format!("{e:#}"))));
                None
            }
        }
    }

    pub(crate) fn calibrationFrame(shared: Option<&Shared>, seg: &mut Segmenter, c: &mut CalState, frame: &[i16]) -> bool {
        let feed = |c: &mut CalState, s: &[i16]| {
            if s.is_empty() {
                return;
            }
            if c.free.accept(s) {
                if let Some(t) = freeAlternatives(&c.free.result()).into_iter().next() {
                    c.freePrefix.push_str(&t);
                    c.freePrefix.push(' ');
                }
            }
            c.audio.extend_from_slice(s);
        };
        match seg.push(frame) {
            SegEvent::Idle => {}
            SegEvent::Start => {
                if let Some(sh) = shared {
                    sh.setState(VoiceState::Hearing);
                }
                let (a, b) = seg.preroll();
                feed(c, a);
                feed(c, b);
            }
            SegEvent::Speech => feed(c, frame),
            SegEvent::End { valid } => {
                if let Some(sh) = shared {
                    sh.setState(VoiceState::Listening);
                }
                if !valid {
                    c.free.clear();
                    c.freePrefix.clear();
                    c.audio.clear();
                    return false;
                }
                let freeTexts: Vec<String> = freeAlternatives(&c.free.finalResult()).into_iter().map(|t| format!("{}{}", c.freePrefix, t).trim().to_string()).collect();
                c.free.reset();
                c.freePrefix.clear();
                let sample = SampleHeard { freeTexts, audio: std::mem::take(&mut c.audio) };
                if c.reply.send(CalMsg::Sample(sample)).is_err() {
                    return true;
                }
                c.remaining -= 1;
                c.since = Instant::now();
                return c.remaining == 0;
            }
        }
        false
    }

    fn commandFrame(&mut self, seg: &mut Segmenter, frame: &[i16], lastAccepted: &mut Option<Instant>) {
        let testMode = self.shared.testMode.load(Ordering::Relaxed);
        match seg.push(frame) {
            SegEvent::Idle => {}
            SegEvent::Start => {
                self.shared.setState(VoiceState::Hearing);
                self.listener.allowAbort = !testMode;
                self.listener.begin(seg.clock(), seg.onsetFrame());
                let (a, b) = seg.preroll();
                self.listener.feed(a);
                self.listener.feed(b);
            }
            SegEvent::Speech => self.listener.feedFrame(frame),
            SegEvent::End { valid } => {
                self.shared.setState(VoiceState::Listening);
                self.shared.utterances.fetch_add(1, Ordering::Relaxed);
                if !valid || self.listener.aborted() {
                    self.listener.discard();
                    return;
                }
                let mut out = self.listener.finish(seg.clock());
                if testMode {
                    if out.heard.accepted {
                        out.heard.accepted = false;
                        setReason(&mut out.heard, "voice.reason.testMode", Vec::new());
                    }
                    (self.onHeard)(out.heard);
                    return;
                }
                let Some(cmd) = out.command else {
                    if out.wake {
                        (self.onHeard)(out.heard);
                    }
                    return;
                };
                if let Some(t) = lastAccepted {
                    if t.elapsed() < self.cooldown {
                        out.heard.accepted = false;
                        setReason(&mut out.heard, "voice.reason.cooldown", Vec::new());
                        (self.onHeard)(out.heard);
                        return;
                    }
                }
                *lastAccepted = Some(Instant::now());
                log::info!("voice: command accepted '{}' -> {}", out.heard.text, cmd.label());
                (self.onHeard)(out.heard);
                (self.onCommand)(cmd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::resolveAliases;
    use parking_lot::Mutex;
    use std::path::PathBuf;

    fn wav(dir: &PathBuf, name: &str) -> Vec<i16> {
        crate::audio::readWav(&dir.join(format!("{name}.wav"))).unwrap()
    }

    #[test]
    #[ignore]
    fn workerPipeline() {
        let root = PathBuf::from(std::env::var("LANCE_ROOT").unwrap());
        let out = PathBuf::from(std::env::var("LANCE_OUT").unwrap());
        let model = Model::load(&root.join("third_party/vosk"), &root.join("third_party/vosk-model")).unwrap();
        let config = lance_ipc::VoiceConfig::default();
        let aliases = resolveAliases(&model, &config, crate::VoiceLang::PtBr);
        let listener = Listener::new(&model, aliases, config.sensitivity, crate::VoiceLang::PtBr).unwrap();
        let commands: Arc<Mutex<Vec<crate::VoiceCommand>>> = Arc::new(Mutex::new(Vec::new()));
        let heard: Arc<Mutex<Vec<lance_ipc::VoiceHeard>>> = Arc::new(Mutex::new(Vec::new()));
        let (c2, h2) = (commands.clone(), heard.clone());
        let shared = Arc::new(Shared::new(VoiceState::Listening));
        let (_tx, rx) = crossbeam_channel::unbounded();
        let cooldown = Duration::from_millis(3000);
        let mut w = Worker { shared: shared.clone(), model: model.clone(), listener, micId: None, cooldown, onCommand: Box::new(move |c| c2.lock().push(c)), onHeard: Box::new(move |h| h2.lock().push(h)), control: rx, opener: systemMic(), micWait: Duration::from_secs(1) };
        let mut seg = Segmenter::new();
        let mut cal = None;
        let mut last = None;
        let silence = |ms: usize| vec![0i16; ms * 16];
        let mut run = |w: &mut Worker, samples: Vec<i16>| {
            let mut p = samples;
            p.extend(silence(1000));
            w.processPending(&mut seg, &mut p, &mut cal, &mut last);
        };
        let take = |h: &Arc<Mutex<Vec<lance_ipc::VoiceHeard>>>| std::mem::take(&mut *h.lock());
        run(&mut w, wav(&out, "p02"));
        run(&mut w, wav(&out, "p06"));
        assert_eq!(*commands.lock(), vec![crate::VoiceCommand::ClipDefault]);
        let h = take(&heard);
        println!("cooldown: {h:?}");
        assert_eq!(h.len(), 2);
        assert!(h[0].accepted && !h[1].accepted);
        std::thread::sleep(cooldown + Duration::from_millis(100));
        run(&mut w, wav(&out, "p06"));
        assert_eq!(commands.lock().last().copied(), Some(crate::VoiceCommand::Clip { seconds: 90 }));
        take(&heard);
        run(&mut w, wav(&out, "n06"));
        assert!(take(&heard).is_empty());
        assert_eq!(commands.lock().len(), 2);
        std::thread::sleep(cooldown + Duration::from_millis(100));
        let mut armed = wav(&out.join("cal"), "j6");
        armed.extend(silence(200));
        armed.extend(wav(&out, "n06"));
        run(&mut w, armed);
        let h = take(&heard);
        println!("armed: {h:?}");
        assert_eq!(commands.lock().last().copied(), Some(crate::VoiceCommand::Clip { seconds: 30 }));
        std::thread::sleep(cooldown + Duration::from_millis(100));
        let mut late = wav(&out.join("cal"), "j6");
        late.extend(silence(3500));
        late.extend(wav(&out, "n06"));
        run(&mut w, late);
        assert_eq!(commands.lock().len(), 3);
        take(&heard);
        shared.testMode.store(true, Ordering::Relaxed);
        run(&mut w, wav(&out, "p01"));
        run(&mut w, wav(&out, "n03"));
        let h = take(&heard);
        println!("test mode: {h:?}");
        assert_eq!(commands.lock().len(), 3);
        assert_eq!(h.len(), 2);
        assert!(!h[0].accepted && h[0].command.as_deref() == Some("clip:300") && h[0].reasonCode.as_deref() == Some("voice.reason.testMode"));
        assert_eq!(h[1].reasonCode.as_deref(), Some("voice.reason.noWake"));
    }
}
