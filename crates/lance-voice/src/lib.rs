mod audio;
mod calib;
mod detect;
mod engine;
mod parse;
mod vosk;

use anyhow::Result;
use crossbeam_channel::{RecvTimeoutError, Sender, bounded, unbounded};
use detect::{Listener, SegEvent, Segmenter, frameLen, resolveAliases, vocabPhrase};
use engine::{CalJob, CalMsg, MicOpener, Shared, Worker, calibrationTimeout, stateFromCode};
use lance_ipc::{CalibrationProgress, CalibrationResult, CheckWordsResult, VoiceConfig, VoiceHeard, VoiceState};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use vosk::Model;

pub use detect::{reasonText, setReason};
pub use parse::{VoiceCommand, VoiceLang, maxClipSeconds, normalizeWord, parseCommand, parseCommandIn, stripAccents};

const startWait: Duration = Duration::from_secs(2);
const micWait: Duration = Duration::from_secs(4);

#[derive(Debug, Clone)]
pub struct VoiceSettings {
    pub config: VoiceConfig,
    pub modelDir: PathBuf,
    pub voskDir: PathBuf,
    pub language: VoiceLang
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalibrationError {
    EmptyWord,
    Inactive,
    Stopped,
    Timeout,
    NoMic,
    Other(String)
}

impl CalibrationError {
    pub fn code(&self) -> &'static str {
        match self {
            CalibrationError::EmptyWord => "voice.calibrate.emptyWord",
            CalibrationError::Inactive => "voice.calibrate.inactive",
            CalibrationError::Stopped => "voice.calibrate.stopped",
            CalibrationError::Timeout => "voice.calibrate.timeout",
            CalibrationError::NoMic => "voice.calibrate.noMic",
            CalibrationError::Other(_) => "voice.unavailable"
        }
    }

    pub fn args(&self) -> Vec<String> {
        match self {
            CalibrationError::Other(detail) => vec![detail.clone()],
            _ => Vec::new()
        }
    }
}

impl std::fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CalibrationError::EmptyWord => f.write_str("Type the wake word."),
            CalibrationError::Inactive => f.write_str("Speech recognition isn't running."),
            CalibrationError::Stopped => f.write_str("Speech recognition was turned off."),
            CalibrationError::Timeout => f.write_str("Timed out waiting for the word."),
            CalibrationError::NoMic => f.write_str("Microphone unavailable."),
            CalibrationError::Other(detail) => write!(f, "Speech recognition unavailable: {detail}")
        }
    }
}

impl std::error::Error for CalibrationError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceStats {
    pub framesProcessed: u64,
    pub utterances: u64,
    pub peakDbfs: f32
}

pub type CommandSink = Box<dyn Fn(VoiceCommand) + Send + Sync>;
pub type HeardSink = Box<dyn Fn(VoiceHeard) + Send + Sync>;

pub struct VoiceEngine {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    model: Arc<Model>,
    control: Sender<CalJob>,
    aliases: Vec<String>,
    sensitivity: f32,
    language: VoiceLang
}

impl VoiceEngine {
    pub fn start(settings: VoiceSettings, onCommand: CommandSink, onHeard: HeardSink) -> Result<Self> {
        Self::startWith(settings, onCommand, onHeard, engine::systemMic(), startWait, micWait)
    }

    pub(crate) fn startWith(settings: VoiceSettings, onCommand: CommandSink, onHeard: HeardSink, opener: MicOpener, readyWait: Duration, micTimeout: Duration) -> Result<Self> {
        let model = Model::load(&settings.voskDir, &settings.modelDir)?;
        let language = settings.language;
        let aliases = resolveAliases(&model, &settings.config, language);
        if aliases.is_empty() {
            log::warn!("voice: no usable wake word; voice commands will not be accepted");
        }
        let sensitivity = settings.config.sensitivity.clamp(0.0, 1.0);
        let listener = Listener::new(&model, aliases.clone(), sensitivity, language)?;
        let shared = Arc::new(Shared::starting());
        let (control, controlRx) = unbounded();
        let worker = Worker {
            shared: shared.clone(),
            model: model.clone(),
            listener,
            micId: settings.config.micDeviceId.clone().filter(|s| !s.is_empty()),
            cooldown: Duration::from_millis(settings.config.cooldownMs as u64),
            onCommand,
            onHeard,
            control: controlRx,
            opener,
            micWait: micTimeout
        };
        let thread = std::thread::Builder::new().name("lance-voice".into()).spawn(move || worker.run())?;
        let engine = VoiceEngine { shared, thread: Some(thread), model, control, aliases, sensitivity, language };
        engine.shared.waitReady(readyWait);
        log::info!("voice: started ({}), aliases {:?}, sensitivity {:.2}", language.tag(), engine.aliases, engine.sensitivity);
        Ok(engine)
    }

    pub fn setTestMode(&self, on: bool) {
        self.shared.testMode.store(on, Ordering::Relaxed);
    }

    pub fn state(&self) -> VoiceState {
        stateFromCode(self.shared.state.load(Ordering::Relaxed))
    }

    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    pub fn language(&self) -> VoiceLang {
        self.language
    }

    pub fn stats(&self) -> VoiceStats {
        let peak = self.shared.peak.swap(0, Ordering::Relaxed);
        let peakDbfs = if peak == 0 { -120.0 } else { 20.0 * (peak as f32 / 32768.0).log10() };
        VoiceStats { framesProcessed: self.shared.frames.load(Ordering::Relaxed), utterances: self.shared.utterances.load(Ordering::Relaxed), peakDbfs }
    }

    pub fn micReady(&self) -> bool {
        matches!(self.state(), VoiceState::Listening | VoiceState::Hearing)
    }

    pub fn waitReady(&self, timeout: Duration) -> VoiceState {
        self.shared.waitReady(timeout);
        self.state()
    }

    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    pub fn checkWords(&self, words: &[String]) -> CheckWordsResult {
        let mut r = CheckWordsResult::default();
        for w in words {
            if w.trim().is_empty() {
                continue;
            }
            if vocabPhrase(&self.model, w).is_some() { r.known.push(w.clone()) } else { r.unknown.push(w.clone()) }
        }
        r
    }

    pub fn calibrate(&self, word: &str, samples: u32, onProgress: &dyn Fn(CalibrationProgress)) -> std::result::Result<CalibrationResult, CalibrationError> {
        let word = word.trim();
        if word.is_empty() {
            return Err(CalibrationError::EmptyWord);
        }
        let total = samples.clamp(1, 10);
        let (tx, rx) = bounded(16);
        self.control.send(CalJob { samples: total, reply: tx }).map_err(|_| CalibrationError::Inactive)?;
        if let Some(t) = self.thread.as_ref() {
            t.thread().unpark();
        }
        let mut heard = Vec::new();
        let mut collected = Vec::new();
        for i in 1..=total {
            onProgress(CalibrationProgress { sample: i, total, state: "listening".into(), heard: String::new() });
            match rx.recv_timeout(calibrationTimeout + Duration::from_secs(5)) {
                Ok(CalMsg::Sample(s)) => {
                    let text = sampleText(&s);
                    onProgress(CalibrationProgress { sample: i, total, state: "heard".into(), heard: text.clone() });
                    heard.push(text);
                    collected.push(s);
                }
                Ok(CalMsg::Failed(e)) => return Err(e),
                Err(RecvTimeoutError::Disconnected) => return Err(CalibrationError::Stopped),
                Err(RecvTimeoutError::Timeout) => return Err(CalibrationError::Timeout)
            }
        }
        onProgress(CalibrationProgress { sample: total, total, state: "processing".into(), heard: String::new() });
        let aliases = finishCalibration(&self.model, word, &collected, self.sensitivity, self.language);
        onProgress(CalibrationProgress { sample: total, total, state: "done".into(), heard: aliases.join(", ") });
        Ok(CalibrationResult { word: word.to_string(), aliases, heard, language: self.language.tag().to_string() })
    }

    pub fn stop(self) {}
}

impl Drop for VoiceEngine {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

#[derive(Debug, Clone)]
pub struct UtteranceReport {
    pub heard: VoiceHeard,
    pub command: Option<VoiceCommand>,
    pub startMs: u32,
    pub endMs: u32,
    pub computeMs: f64,
    pub finalizeMs: f64
}

pub struct WavRecognizer {
    listener: Listener,
    testMode: bool
}

impl WavRecognizer {
    pub fn new(settings: &VoiceSettings) -> Result<Self> {
        let model = Model::load(&settings.voskDir, &settings.modelDir)?;
        let aliases = resolveAliases(&model, &settings.config, settings.language);
        let listener = Listener::new(&model, aliases, settings.config.sensitivity.clamp(0.0, 1.0), settings.language)?;
        Ok(WavRecognizer { listener, testMode: false })
    }

    pub fn aliases(&self) -> &[String] {
        self.listener.aliases()
    }

    pub fn setTestMode(&mut self, on: bool) {
        self.testMode = on;
    }

    pub fn recognizeSamples(&mut self, samples: &[i16]) -> Vec<UtteranceReport> {
        let mut seg = Segmenter::new();
        let mut reports = Vec::new();
        let tail = vec![0i16; 16000];
        let mut startFrame = 0usize;
        let mut compute = Duration::ZERO;
        self.listener.allowAbort = !self.testMode;
        self.listener.disarm();
        for (i, frame) in samples.chunks_exact(frameLen).chain(tail.chunks_exact(frameLen)).enumerate() {
            let t0 = Instant::now();
            let ev = seg.push(frame);
            match ev {
                SegEvent::Idle => continue,
                SegEvent::Start => {
                    compute = Duration::ZERO;
                    startFrame = i;
                    self.listener.begin(seg.clock(), seg.onsetFrame());
                    let (a, b) = seg.preroll();
                    self.listener.feed(a);
                    self.listener.feed(b);
                }
                SegEvent::Speech => self.listener.feedFrame(frame),
                SegEvent::End { valid } => {
                    if !valid {
                        self.listener.discard();
                        continue;
                    }
                    let f0 = Instant::now();
                    let out = self.listener.finish(seg.clock());
                    let finalize = f0.elapsed();
                    compute += t0.elapsed();
                    reports.push(UtteranceReport {
                        heard: out.heard,
                        command: out.command,
                        startMs: (startFrame * 20) as u32,
                        endMs: (i * 20) as u32,
                        computeMs: compute.as_secs_f64() * 1000.0,
                        finalizeMs: finalize.as_secs_f64() * 1000.0
                    });
                    continue;
                }
            }
            compute += t0.elapsed();
        }
        if seg.inSpeech() {
            self.listener.discard();
        }
        reports
    }

    pub fn recognizeFile(&mut self, wavPath: &Path) -> Result<VoiceHeard> {
        let samples = audio::readWav(wavPath)?;
        Ok(pickHeard(self.recognizeSamples(&samples)))
    }
}

fn pickHeard(reports: Vec<UtteranceReport>) -> VoiceHeard {
    if let Some(r) = reports.iter().find(|r| r.heard.accepted) {
        return r.heard.clone();
    }
    if let Some(r) = reports.iter().find(|r| r.heard.confidence > 0.0 && r.heard.command.is_some()) {
        return r.heard.clone();
    }
    reports.into_iter().max_by_key(|r| r.heard.text.len()).map(|r| r.heard).unwrap_or_else(|| {
        let mut heard = VoiceHeard::default();
        setReason(&mut heard, "voice.reason.nothing", Vec::new());
        heard
    })
}

fn finishCalibration(model: &Arc<Model>, word: &str, samples: &[calib::SampleHeard], sensitivity: f32, lang: VoiceLang) -> Vec<String> {
    let (candidates, derived) = calib::calibrationCandidates(model, word, samples);
    let scores = calib::scoreCandidates(model, &candidates, derived, samples, sensitivity.max(0.5), lang);
    log::info!("voice: calibration of '{word}' ({}): {:?}", lang.tag(), scores.iter().map(|s| format!("{} wins {} hits {}/{} conf {:.2}", s.word, s.wins, s.hits, samples.len(), s.meanConf)).collect::<Vec<_>>());
    calib::chooseAliases(&scores, samples.len())
}

fn sampleText(s: &calib::SampleHeard) -> String {
    s.freeTexts.first().cloned().unwrap_or_default()
}

pub fn calibrateFromWavs(settings: &VoiceSettings, word: &str, wavPaths: &[PathBuf]) -> Result<CalibrationResult> {
    let model = Model::load(&settings.voskDir, &settings.modelDir)?;
    let word = word.trim();
    let (tx, rx) = unbounded();
    let mut collected = Vec::new();
    for p in wavPaths {
        let samples = audio::readWav(p)?;
        let mut cal = engine::newCalState(&model, 1, tx.clone())?;
        let mut seg = Segmenter::new();
        let tail = vec![0i16; 16000];
        for frame in samples.chunks_exact(frameLen).chain(tail.chunks_exact(frameLen)) {
            if Worker::calibrationFrame(None, &mut seg, &mut cal, frame) {
                break;
            }
        }
        while let Ok(m) = rx.try_recv() {
            if let CalMsg::Sample(s) = m {
                collected.push(s);
            }
        }
    }
    let heard = collected.iter().map(sampleText).collect();
    let aliases = finishCalibration(&model, word, &collected, settings.config.sensitivity, settings.language);
    Ok(CalibrationResult { word: word.to_string(), aliases, heard, language: settings.language.tag().to_string() })
}

pub fn readWav16k(wavPath: &Path) -> Result<Vec<i16>> {
    audio::readWav(wavPath)
}

pub fn recognizeWav(settings: &VoiceSettings, wavPath: &Path) -> Result<VoiceHeard> {
    WavRecognizer::new(settings)?.recognizeFile(wavPath)
}

#[cfg(test)]
mod startTests {
    use super::*;
    use anyhow::anyhow;
    use engine::MicSource;

    struct FakeMic {
        id: String,
        samples: Vec<i16>,
        pos: usize,
        started: Instant
    }

    impl MicSource for FakeMic {
        fn id(&self) -> &str {
            &self.id
        }

        fn isDirect(&self) -> bool {
            true
        }

        fn read(&mut self, out: &mut Vec<i16>) -> Result<()> {
            let due = (self.started.elapsed().as_millis() as usize * 16).min(self.samples.len());
            if due > self.pos {
                out.extend_from_slice(&self.samples[self.pos..due]);
                self.pos = due;
            }
            Ok(())
        }
    }

    fn settings() -> VoiceSettings {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("third_party");
        VoiceSettings { config: VoiceConfig::default(), modelDir: root.join("vosk-model"), voskDir: root.join("vosk"), language: VoiceLang::PtBr }
    }

    fn slowMic(delay: Duration, samples: Vec<i16>) -> MicOpener {
        let mut samples = Some(samples);
        Box::new(move |_| {
            std::thread::sleep(delay);
            let id = audio::defaultCaptureId().unwrap_or_default();
            Ok(Box::new(FakeMic { id, samples: samples.take().unwrap_or_default(), pos: 0, started: Instant::now() }) as Box<dyn MicSource>)
        })
    }

    fn noMic() -> MicOpener {
        Box::new(|_| Err(anyhow!("no microphone")))
    }

    fn start(opener: MicOpener, readyWait: Duration, micTimeout: Duration) -> Arc<VoiceEngine> {
        Arc::new(VoiceEngine::startWith(settings(), Box::new(|_| {}), Box::new(|_| {}), opener, readyWait, micTimeout).unwrap())
    }

    fn calibrateAsync(engine: &Arc<VoiceEngine>) -> crossbeam_channel::Receiver<(std::result::Result<CalibrationResult, CalibrationError>, Instant)> {
        let (tx, rx) = bounded(1);
        let e = engine.clone();
        std::thread::spawn(move || {
            let r = e.calibrate("Jarvis", 1, &|_| {});
            let _ = tx.send((r, Instant::now()));
        });
        rx
    }

    #[test]
    fn stateIsNotListeningBeforeTheMicOpens() {
        let e = start(slowMic(Duration::from_millis(400), vec![0; 16000 * 5]), Duration::ZERO, micWait);
        assert_ne!(e.state(), VoiceState::Listening, "estado antes de abrir o microfone");
        assert!(!e.micReady());
        assert_eq!(e.waitReady(Duration::from_secs(5)), VoiceState::Listening);
        assert!(e.micReady());
        let e = start(noMic(), Duration::from_secs(5), micWait);
        assert_eq!(e.state(), VoiceState::Unavailable);
        assert!(!e.micReady());
    }

    #[test]
    fn calibrateRightAfterStartWaitsForTheMic() {
        let e = start(slowMic(Duration::from_millis(400), vec![0; 16000 * 30]), Duration::ZERO, micWait);
        let t0 = Instant::now();
        let rx = calibrateAsync(&e);
        let early = rx.recv_timeout(Duration::from_millis(1500));
        assert!(early.is_err(), "calibração terminou cedo em {:?}: {:?}", t0.elapsed(), early.map(|(r, _)| r.map(|c| c.aliases)));
        assert_eq!(e.state(), VoiceState::Listening);
        assert!(e.stats().framesProcessed > 0);
        e.shared.stop.store(true, Ordering::Relaxed);
        let (r, _) = rx.recv_timeout(Duration::from_secs(5)).expect("calibração não terminou após parar");
        assert_eq!(r.unwrap_err(), CalibrationError::Stopped);
    }

    #[test]
    fn calibrateWithoutMicFailsAfterWaiting() {
        let e = start(noMic(), Duration::ZERO, Duration::from_millis(600));
        let t0 = Instant::now();
        let (r, at) = calibrateAsync(&e).recv_timeout(Duration::from_secs(10)).expect("calibração travou");
        assert_eq!(r.unwrap_err(), CalibrationError::NoMic);
        assert!(at.duration_since(t0) >= Duration::from_millis(500), "{:?}", at.duration_since(t0));
        assert_eq!(e.state(), VoiceState::Unavailable);
    }

    #[test]
    #[ignore]
    fn calibrateRightAfterStartHearsTheWord() {
        let out = PathBuf::from(std::env::var("LANCE_OUT").unwrap());
        let mut samples = vec![0i16; 16000];
        samples.extend(audio::readWav(&out.join("cal").join("j6.wav")).unwrap());
        samples.extend(vec![0i16; 16000 * 2]);
        let e = start(slowMic(Duration::from_millis(400), samples), Duration::ZERO, micWait);
        let (r, _) = calibrateAsync(&e).recv_timeout(Duration::from_secs(20)).expect("calibração travou");
        let r = r.unwrap();
        println!("{r:?}");
        assert_eq!(r.heard.len(), 1);
        assert!(!r.heard[0].is_empty());
    }
}

#[cfg(test)]
mod seqTests {
    use super::*;

    #[test]
    #[ignore]
    fn sequence() {
        let root = PathBuf::from(std::env::var("LANCE_ROOT").unwrap());
        let out = PathBuf::from(std::env::var("LANCE_OUT").unwrap());
        let s = VoiceSettings { config: VoiceConfig::default(), modelDir: root.join("third_party/vosk-model"), voskDir: root.join("third_party/vosk"), language: VoiceLang::PtBr };
        for test in [false, true] {
            let mut r = WavRecognizer::new(&s).unwrap();
            r.setTestMode(test);
            for name in std::env::var("LANCE_SEQ").unwrap().split(',') {
                let samples = audio::readWav(&out.join(format!("{name}.wav"))).unwrap();
                let rep = r.recognizeSamples(&samples);
                println!("test={test} {name}: {:?}", rep.iter().map(|x| (x.heard.text.clone(), x.heard.confidence)).collect::<Vec<_>>());
            }
        }
    }

    fn accepted(r: &mut WavRecognizer, samples: &[i16]) -> (Vec<String>, String) {
        let reports = r.recognizeSamples(samples);
        let got = reports.iter().filter(|x| x.heard.accepted).filter_map(|x| x.command.map(|c| c.label())).collect();
        let heard = reports.iter().map(|x| format!("'{}' {:.2} {:?}", x.heard.text, x.heard.confidence, x.heard.reason)).collect::<Vec<_>>().join(" | ");
        (got, heard)
    }

    #[test]
    #[ignore]
    fn falseTriggers() {
        let root = PathBuf::from(std::env::var("LANCE_ROOT").unwrap());
        let out = PathBuf::from(std::env::var("LANCE_OUT").unwrap());
        let s = VoiceSettings { config: VoiceConfig::default(), modelDir: root.join("third_party/vosk-model"), voskDir: root.join("third_party/vosk"), language: VoiceLang::PtBr };
        let wav = |name: &str| audio::readWav(&out.join(format!("{name}.wav"))).unwrap();
        let negatives = ["b01", "b02", "b03", "b06", "c02", "c03", "c07", "c10", "d01", "e01", "e02", "e05"];
        let positives = [("p01", "clip:300"), ("p02", "clipDefault"), ("p03", "clipDefault"), ("p04", "clip:30"), ("p05", "clip:120"), ("p06", "clip:90"), ("p07", "clip:150"), ("p08", "clip:30"), ("p09", "startRecording"), ("p10", "stopRecording"), ("p11", "clip:45"), ("p12", "clip:60"), ("p13", "clip:120"), ("p14", "startRecording"), ("p15", "stopRecording"), ("p16", "clip:30"), ("p17", "clip:600"), ("p18", "clip:25"), ("p19", "clip:1800"), ("p20", "stopRecording"), ("e03", "clip:30"), ("e04", "clip:300"), ("e06", "clipDefault")];
        let mut reused = WavRecognizer::new(&s).unwrap();
        let mut failures = Vec::new();
        let mut borderline = Vec::new();
        let cases = negatives.iter().map(|n| (*n, None)).chain(positives.iter().map(|(n, w)| (*n, Some(w.to_string()))));
        for (name, want) in cases {
            let samples = wav(name);
            for (kind, (got, heard)) in [("novo", accepted(&mut WavRecognizer::new(&s).unwrap(), &samples)), ("reusado", accepted(&mut reused, &samples))] {
                if got != want.iter().cloned().collect::<Vec<_>>() {
                    let list = if want.is_some() && got.is_empty() && heard.contains("low confidence in the wake word (0.5") { &mut borderline } else { &mut failures };
                    list.push(format!("{name} {kind}: {got:?} != {want:?}; {heard}"));
                }
            }
        }
        let gap = vec![0i16; 16 * 300];
        for (first, want) in [("cal/j6", vec!["clip:30".to_string()]), ("c10", vec![]), ("e01", vec![]), ("e02", vec![])] {
            let mut joined = wav(first);
            joined.extend_from_slice(&gap);
            joined.extend(wav("n06"));
            let (got, heard) = accepted(&mut WavRecognizer::new(&s).unwrap(), &joined);
            if got != want {
                failures.push(format!("{first}+n06: {got:?} != {want:?}; {heard}"));
            }
        }
        println!("limítrofes: {borderline:#?}");
        assert!(failures.is_empty(), "{failures:#?}");
        assert!(borderline.len() <= 1, "{borderline:#?}");
    }
}

#[cfg(test)]
mod modelTests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(std::env::var("LANCE_ROOT").unwrap()).join("third_party")
    }

    fn settingsIn(lang: VoiceLang) -> VoiceSettings {
        let model = match lang {
            VoiceLang::PtBr => "vosk-model",
            VoiceLang::En => "vosk-model-en"
        };
        VoiceSettings { config: VoiceConfig::default(), modelDir: root().join(model), voskDir: root().join("vosk"), language: lang }
    }

    #[test]
    #[ignore]
    fn englishGrammarKeepsTheCommandWords() {
        let s = settingsIn(VoiceLang::En);
        let model = Model::load(&s.voskDir, &s.modelDir).unwrap();
        let kept = detect::grammarWords(&model, &["jarvis".to_string()], VoiceLang::En);
        let dropped: Vec<&str> = parse::grammarVocabulary(VoiceLang::En).into_iter().filter(|w| !kept.iter().any(|k| k == w)).collect();
        println!("kept {} words, dropped {dropped:?}", kept.len());
        let must = "jarvis clip save capture grab record start begin stop end finish recording second seconds minute minutes hour hours half and a an the last that this it one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety hundred";
        for w in must.split_whitespace() {
            assert!(kept.iter().any(|k| k == w), "missing {w}");
        }
        let aliases = calib::timingTests::aliasesIn(&model, "Jarvis", VoiceLang::En);
        println!("en aliases for Jarvis without calibration: {aliases:?}");
        assert_eq!(aliases.first().map(String::as_str), Some("jarvis"));
        assert_eq!(resolveAliases(&model, &s.config, VoiceLang::En), vec!["jarvis".to_string()]);
    }

    #[test]
    #[ignore]
    fn synthesizedPhrases() {
        let dir = PathBuf::from(std::env::var("LANCE_OUT").unwrap());
        let lang = VoiceLang::parse(&std::env::var("LANCE_LANG").unwrap_or_else(|_| "en".into()));
        let s = settingsIn(lang);
        let cases = std::fs::read_to_string(dir.join("cases.tsv")).unwrap().trim_start_matches('\u{feff}').to_string();
        let mut reused = WavRecognizer::new(&s).unwrap();
        let (mut positives, mut hits, mut falseAccepts) = (0, 0, Vec::new());
        let mut misses = Vec::new();
        for line in cases.lines().filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.split('\t').collect();
            let (name, want, text) = (f[0], f[1], f[2]);
            let samples = audio::readWav(&dir.join(format!("{name}.wav"))).unwrap();
            let fresh = pickHeard(WavRecognizer::new(&s).unwrap().recognizeSamples(&samples));
            let again = pickHeard(reused.recognizeSamples(&samples));
            let got = |h: &VoiceHeard| if h.accepted { h.command.clone().unwrap_or_default() } else { "-".to_string() };
            println!("{name}\twant={want}\tgot={}/{}\tconf={:.2}\treason={:?}\theard='{}'\tsaid='{text}'", got(&fresh), got(&again), fresh.confidence, fresh.reasonCode, fresh.text);
            if want == "-" {
                if fresh.accepted || again.accepted {
                    falseAccepts.push(format!("{name} '{text}' -> {} / {}", got(&fresh), got(&again)));
                }
                continue;
            }
            positives += 1;
            if got(&fresh) == want && got(&again) == want {
                hits += 1;
            } else {
                misses.push(format!("{name} '{text}' heard '{}' -> {} / {} {:?}", fresh.text, got(&fresh), got(&again), fresh.reason));
            }
        }
        println!("{}: {hits}/{positives} positives, {} false accepts; misses {misses:#?}", lang.tag(), falseAccepts.len());
        assert!(falseAccepts.is_empty(), "{falseAccepts:#?}");
        assert!(hits * 10 >= positives * 8, "{hits}/{positives}: {misses:#?}");
    }
}
