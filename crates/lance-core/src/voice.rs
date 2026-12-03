use lance_ipc::{VoiceConfig, VoiceHeard};
use lance_voice::{VoiceCommand, VoiceEngine, VoiceSettings, WavRecognizer};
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

pub fn candidates() -> Vec<(PathBuf, PathBuf)> {
    let exe = crate::paths::exeDir();
    #[allow(unused_mut)]
    let mut list = vec![(exe.join("models").join("vosk-pt"), exe.join("vosk"))];
    #[cfg(debug_assertions)]
    {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("third_party");
        list.push((repo.join("vosk-model"), repo.join("vosk")));
    }
    list
}

pub fn voiceDirs() -> Result<(PathBuf, PathBuf), String> {
    voiceDirsIn(&candidates())
}

pub fn voiceDirsIn(list: &[(PathBuf, PathBuf)]) -> Result<(PathBuf, PathBuf), String> {
    for (model, vosk) in list {
        if vosk.join("libvosk.dll").is_file() && modelLooksValid(model) {
            return Ok((model.clone(), vosk.clone()));
        }
    }
    let Some((model, vosk)) = list.first() else { return Err("Modelo de voz não encontrado.".into()) };
    if !modelLooksValid(model) {
        return Err(format!("Modelo de voz não encontrado em {}. Reinstale o Lance para usar os comandos de voz.", model.display()));
    }
    Err(format!("Modelo de voz não encontrado: falta {}. Reinstale o Lance para usar os comandos de voz.", vosk.join("libvosk.dll").display()))
}

pub fn settingsFor(config: &VoiceConfig) -> Result<VoiceSettings, String> {
    let (modelDir, voskDir) = voiceDirs()?;
    Ok(VoiceSettings { config: config.clone(), modelDir, voskDir })
}

pub fn startEngine(config: &VoiceConfig, onCommand: CommandFn, onHeard: HeardFn) -> Result<VoiceEngine, String> {
    let settings = settingsFor(config)?;
    let c = onCommand.clone();
    let h = onHeard.clone();
    VoiceEngine::start(settings, Box::new(move |cmd| c(cmd)), Box::new(move |heard| h(heard))).map_err(|e| format!("Reconhecimento de voz indisponível: {e:#}"))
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
                            r.heard.accepted = false;
                            r.heard.reason = Some("modo de teste".into());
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
        assert!(err.starts_with("Modelo de voz não encontrado"), "{err}");
        std::fs::write(model.join("am").join("final.mdl"), b"x").unwrap();
        assert!(voiceDirsIn(&[(emptyModel.clone(), emptyVosk.clone()), (model.clone(), vosk.clone())]).is_err());
        std::fs::write(vosk.join("libvosk.dll"), b"x").unwrap();
        assert_eq!(voiceDirsIn(&[(emptyModel, emptyVosk), (model.clone(), vosk.clone())]).unwrap(), (model, vosk));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn modelIsLookedUpNextToTheExe() {
        let list = candidates();
        let exe = crate::paths::exeDir();
        assert_eq!(list[0], (exe.join("models").join("vosk-pt"), exe.join("vosk")));
        assert_eq!(list.len(), if cfg!(debug_assertions) { 2 } else { 1 });
        let base = std::env::temp_dir().join(format!("lance-voice-msg-{}", std::process::id()));
        let err = voiceDirsIn(&[(base.join("models").join("vosk-pt"), base.join("vosk"))]).unwrap_err();
        assert!(err.contains("vosk-pt") && err.contains("Reinstale"), "{err}");
    }
}
