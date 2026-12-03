use crate::i18n::{Lang, Msg};
use lance_ipc::{Config, VoiceConfig, VoiceHeard};
use lance_voice::{VoiceCommand, VoiceEngine, VoiceLang, VoiceSettings, WavRecognizer};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

pub type CommandFn = Arc<dyn Fn(VoiceCommand) + Send + Sync>;
pub type HeardFn = Arc<dyn Fn(VoiceHeard) + Send + Sync>;
pub type TestFn = Arc<dyn Fn() -> bool + Send + Sync>;

fn modelLooksValid(model: &Path) -> bool {
    model.is_dir() && (model.join("final.mdl").is_file() || model.join("am").join("final.mdl").is_file())
}

pub fn effectiveVoiceLanguage(c: &Config) -> String {
    let tag = if c.voice.language.trim().is_empty() { &c.general.language } else { &c.voice.language };
    Lang::parse(tag).tag().to_string()
}

pub fn modelFolder(lang: VoiceLang) -> &'static str {
    match lang {
        VoiceLang::PtBr => "vosk-pt",
        VoiceLang::En => "vosk-en",
    }
}

pub fn candidates(lang: VoiceLang) -> Vec<(PathBuf, PathBuf)> {
    candidatesIn(&crate::paths::exeDir(), lang)
}

pub fn candidatesIn(exe: &Path, lang: VoiceLang) -> Vec<(PathBuf, PathBuf)> {
    #[allow(unused_mut)]
    let mut list = vec![(exe.join("models").join(modelFolder(lang)), exe.join("vosk"))];
    #[cfg(debug_assertions)]
    {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("third_party");
        let model = match lang {
            VoiceLang::PtBr => "vosk-model",
            VoiceLang::En => "vosk-model-en",
        };
        list.push((repo.join(model), repo.join("vosk")));
    }
    list
}

pub fn voiceDirs(lang: VoiceLang) -> Result<(PathBuf, PathBuf), Msg> {
    voiceDirsIn(&candidates(lang))
}

pub fn voiceDirsIn(list: &[(PathBuf, PathBuf)]) -> Result<(PathBuf, PathBuf), Msg> {
    for (model, vosk) in list {
        if vosk.join("libvosk.dll").is_file() && modelLooksValid(model) {
            return Ok((model.clone(), vosk.clone()));
        }
    }
    let Some((model, vosk)) = list.first() else { return Err(Msg::new("voice.modelMissing")) };
    if !modelLooksValid(model) {
        return Err(Msg::new("voice.modelMissingAt").arg(model.display()));
    }
    Err(Msg::new("voice.libMissing").arg(vosk.join("libvosk.dll").display()))
}

pub fn settingsFor(config: &VoiceConfig) -> Result<VoiceSettings, Msg> {
    let language = VoiceLang::parse(&config.language);
    let (modelDir, voskDir) = voiceDirs(language)?;
    Ok(VoiceSettings { config: config.clone(), modelDir, voskDir, language })
}

pub fn startEngine(config: &VoiceConfig, onCommand: CommandFn, onHeard: HeardFn) -> Result<VoiceEngine, Msg> {
    let settings = settingsFor(config)?;
    let c = onCommand.clone();
    let h = onHeard.clone();
    VoiceEngine::start(settings, Box::new(move |cmd| c(cmd)), Box::new(move |heard| h(heard))).map_err(|e| Msg::new("voice.unavailable").arg(format!("{e:#}")))
}

pub fn localizeHeard(heard: &mut VoiceHeard, lang: Lang) {
    let Some(code) = heard.reasonCode.as_deref() else { return };
    let args: Vec<String> = if code == "voice.reason.lowWake" { heard.reasonArgs.iter().map(|a| a.parse::<f64>().map_or_else(|_| a.clone(), |v| lang.decimal(v, 2))).collect() } else { heard.reasonArgs.clone() };
    if let Some(m) = Msg::fromCode(code, &args) {
        heard.reason = Some(m.text(lang));
    }
}

pub fn markTestMode(heard: &mut VoiceHeard) {
    heard.accepted = false;
    heard.reasonCode = Some("voice.reason.testMode".into());
    heard.reasonArgs = Vec::new();
    heard.reason = Some(Msg::new("voice.reason.testMode").text(Lang::En));
}

pub struct WavFeeder {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl WavFeeder {
    pub fn fromEnv(config: &VoiceConfig, onCommand: CommandFn, onHeard: HeardFn, isTest: TestFn) -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("LANCE_VOICE_WAV").filter(|v| !v.is_empty())?);
        let settings = settingsFor(config).ok()?;
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        log::info!("voz: lendo comandos de arquivos WAV em {} (LANCE_VOICE_WAV)", dir.display());
        let thread = std::thread::Builder::new().name("lance-voice-wav".into()).spawn(move || feed(dir, settings, s, onCommand, onHeard, isTest)).ok()?;
        Some(Self { stop, thread: Some(thread) })
    }
}

impl Drop for WavFeeder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn feed(dir: PathBuf, settings: VoiceSettings, stop: Arc<AtomicBool>, onCommand: CommandFn, onHeard: HeardFn, isTest: TestFn) {
    crate::util::setThreadBelowNormal();
    while !stop.load(Ordering::Acquire) {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav"))).collect()).unwrap_or_default();
        files.sort();
        for f in files {
            let test = isTest();
            let result = WavRecognizer::new(&settings).and_then(|mut r| {
                r.setTestMode(test);
                Ok(r.recognizeSamples(&lance_voice::readWav16k(&f)?))
            });
            match result {
                Ok(reports) => {
                    for mut r in reports {
                        if test && r.heard.accepted {
                            markTestMode(&mut r.heard);
                        }
                        log::info!("voz (wav {}): '{}' conf {:.2} aceito {}", f.display(), r.heard.text, r.heard.confidence, r.heard.accepted);
                        onHeard(r.heard.clone());
                        if r.heard.accepted {
                            if let Some(cmd) = r.command {
                                onCommand(cmd);
                            }
                        }
                    }
                }
                Err(e) => log::warn!("voz: falha lendo {}: {e:#}", f.display()),
            }
            let _ = std::fs::rename(&f, f.with_extension("wav.done"));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missingModelIsReportedAndFallbackIsUsed() {
        let base = std::env::temp_dir().join(format!("lance-voice-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (emptyModel, emptyVosk) = (base.join("a").join("model"), base.join("a").join("vosk"));
        let (model, vosk) = (base.join("b").join("model"), base.join("b").join("vosk"));
        std::fs::create_dir_all(&emptyModel).unwrap();
        std::fs::create_dir_all(model.join("am")).unwrap();
        std::fs::create_dir_all(&vosk).unwrap();
        let err = voiceDirsIn(&[(emptyModel.clone(), emptyVosk.clone())]).unwrap_err();
        assert_eq!(err.code, "voice.modelMissingAt", "{err}");
        assert!(err.text(Lang::PtBr).starts_with("Modelo de voz não encontrado"), "{err}");
        assert!(err.text(Lang::En).starts_with("Voice model not found in"), "{err}");
        assert_eq!(voiceDirsIn(&[]).unwrap_err().code, "voice.modelMissing");
        std::fs::write(model.join("am").join("final.mdl"), b"x").unwrap();
        assert!(voiceDirsIn(&[(emptyModel.clone(), emptyVosk.clone()), (model.clone(), vosk.clone())]).is_err());
        assert_eq!(voiceDirsIn(&[(model.clone(), emptyVosk.clone())]).unwrap_err().code, "voice.libMissing");
        std::fs::write(vosk.join("libvosk.dll"), b"x").unwrap();
        assert_eq!(voiceDirsIn(&[(emptyModel, emptyVosk), (model.clone(), vosk.clone())]).unwrap(), (model, vosk));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn modelIsLookedUpNextToTheExe() {
        let exe = crate::paths::exeDir();
        let pt = candidates(VoiceLang::PtBr);
        assert_eq!(pt[0], (exe.join("models").join("vosk-pt"), exe.join("vosk")));
        assert_eq!(pt.len(), if cfg!(debug_assertions) { 2 } else { 1 });
        let en = candidates(VoiceLang::En);
        assert_eq!(en[0], (exe.join("models").join("vosk-en"), exe.join("vosk")));
        if cfg!(debug_assertions) {
            assert!(pt[1].0.ends_with("vosk-model") && en[1].0.ends_with("vosk-model-en"), "{pt:?} {en:?}");
            assert_eq!(pt[1].1, en[1].1);
        }
        let base = std::env::temp_dir().join(format!("lance-voice-msg-{}", std::process::id()));
        let err = voiceDirsIn(&[(base.join("models").join("vosk-pt"), base.join("vosk"))]).unwrap_err();
        let text = err.text(Lang::PtBr);
        assert!(text.contains("vosk-pt") && text.contains("Reinstale"), "{text}");
        let err = voiceDirsIn(&candidatesIn(&base, VoiceLang::En)[..1]).unwrap_err();
        assert_eq!(err.code, "voice.modelMissingAt");
        let text = err.text(Lang::En);
        assert!(text.contains("vosk-en") && text.contains("Reinstall Lance"), "{text}");
    }

    #[test]
    fn englishModelIsPickedWhenPresent() {
        let base = std::env::temp_dir().join(format!("lance-voice-en-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for folder in ["vosk-pt", "vosk-en"] {
            std::fs::create_dir_all(base.join("models").join(folder).join("am")).unwrap();
            std::fs::write(base.join("models").join(folder).join("am").join("final.mdl"), b"x").unwrap();
        }
        std::fs::create_dir_all(base.join("vosk")).unwrap();
        std::fs::write(base.join("vosk").join("libvosk.dll"), b"x").unwrap();
        assert_eq!(voiceDirsIn(&candidatesIn(&base, VoiceLang::En)).unwrap().0, base.join("models").join("vosk-en"));
        assert_eq!(voiceDirsIn(&candidatesIn(&base, VoiceLang::PtBr)).unwrap().0, base.join("models").join("vosk-pt"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn voiceLanguageFollowsTheApp() {
        let mut c = Config::default();
        assert_eq!(effectiveVoiceLanguage(&c), "en");
        c.general.language = "pt-BR".into();
        assert_eq!(effectiveVoiceLanguage(&c), "pt-BR");
        c.voice.language = "en".into();
        assert_eq!(effectiveVoiceLanguage(&c), "en");
        c.general.language = "en".into();
        c.voice.language = "pt-BR".into();
        assert_eq!(effectiveVoiceLanguage(&c), "pt-BR");
    }

    #[test]
    fn testModeIsMarkedWithACode() {
        let mut h = VoiceHeard { accepted: true, ..Default::default() };
        markTestMode(&mut h);
        assert!(!h.accepted);
        assert_eq!(h.reasonCode.as_deref(), Some("voice.reason.testMode"));
        assert_eq!(h.reason.as_deref(), Some("test mode"));
        localizeHeard(&mut h, Lang::PtBr);
        assert_eq!(h.reason.as_deref(), Some("modo de teste"));
    }

    #[test]
    fn heardReasonsAreRenderedInTheAppLanguage() {
        let mut h = VoiceHeard { reason: Some("low confidence in the wake word (0.41 < 0.60)".into()), reasonCode: Some("voice.reason.lowWake".into()), reasonArgs: vec!["0.41".into(), "0.60".into()], ..Default::default() };
        localizeHeard(&mut h, Lang::PtBr);
        assert_eq!(h.reason.as_deref(), Some("confiança baixa na palavra de ativação (0,41 < 0,60)"));
        localizeHeard(&mut h, Lang::En);
        assert_eq!(h.reason.as_deref(), Some("low confidence in the wake word (0.41 < 0.60)"));
        let mut unknown = VoiceHeard { reason: Some("something new".into()), reasonCode: Some(["voice", "reason", "x"].join(".")), ..Default::default() };
        localizeHeard(&mut unknown, Lang::PtBr);
        assert_eq!(unknown.reason.as_deref(), Some("something new"));
        let mut none = VoiceHeard { reason: Some("legacy".into()), ..Default::default() };
        localizeHeard(&mut none, Lang::PtBr);
        assert_eq!(none.reason.as_deref(), Some("legacy"));
    }
}
