use crate::hotkeys::{normalizeKeys, parseHotkey};
use crate::paths;
use anyhow::{Context, Result};
use lance_ipc::{AudioSource, Config, HotkeyAction, TrackConfig, WakeWord, configVersion};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const minFps: u32 = 30;
pub const maxFps: u32 = 240;
pub const minBufferSeconds: u32 = 10;
pub const maxBufferSeconds: u32 = 7200;
pub const minClipSeconds: u32 = 5;
pub const maxTracks: usize = 8;
pub const minBitrateKbps: u32 = 1_000;
pub const maxBitrateKbps: u32 = 300_000;
pub const aacBitrates: [u32; 4] = [96, 128, 160, 192];

#[derive(Debug, Clone, PartialEq)]
pub enum LoadOutcome {
    Loaded,
    Missing,
    Corrupt { backup: Option<PathBuf>, error: String },
}

pub struct DefaultDirs {
    pub clips: PathBuf,
    pub recordings: PathBuf,
    pub buffer: PathBuf,
}

impl DefaultDirs {
    pub fn system() -> Self {
        Self { clips: paths::defaultClipsDir(), recordings: paths::defaultRecordingsDir(), buffer: paths::defaultBufferDir() }
    }
}

pub fn load(path: &Path, dirs: &DefaultDirs) -> (Config, LoadOutcome, Vec<String>) {
    let (mut config, outcome) = match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), LoadOutcome::Missing),
        Err(e) => (Config::default(), LoadOutcome::Corrupt { backup: None, error: e.to_string() }),
        Ok(bytes) => {
            let text = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
            match serde_json::from_slice::<Config>(text) {
                Ok(c) => (c, LoadOutcome::Loaded),
                Err(e) => {
                    let backup = path.with_extension("json.bak");
                    let saved = std::fs::copy(path, &backup).ok().map(|_| backup);
                    (Config::default(), LoadOutcome::Corrupt { backup: saved, error: e.to_string() })
                }
            }
        }
    };
    let issues = normalize(&mut config, dirs);
    (config, outcome, issues)
}

pub fn save(path: &Path, config: &Config) -> Result<()> {
    let dir = path.parent().context("caminho de configuração sem pasta")?;
    std::fs::create_dir_all(dir).with_context(|| format!("criando {}", dir.display()))?;
    let text = serde_json::to_string_pretty(config)?;
    let tmp = path.with_extension(format!("json.tmp{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp).with_context(|| format!("criando {}", tmp.display()))?;
        f.write_all(text.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("substituindo {}", path.display()));
    }
    Ok(())
}

pub fn checkHotkeys(config: &Config) -> Result<(), String> {
    let mut seen = Vec::new();
    for b in &config.hotkeys {
        let hk = parseHotkey(&b.keys).map_err(|e| format!("Atalho inválido: {e}"))?;
        if seen.contains(&hk) {
            return Err(format!("O atalho {} está repetido", b.keys.trim()));
        }
        seen.push(hk);
    }
    Ok(())
}

fn clampGain(g: &mut f32) {
    *g = if g.is_finite() { g.clamp(0.0, 4.0) } else { 1.0 };
}

fn uniqueId(base: &str, used: &[String]) -> String {
    let base = if base.is_empty() { "faixa" } else { base };
    if !used.iter().any(|u| u == base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}{n}")).find(|c| !used.contains(c)).unwrap_or_else(|| base.to_string())
}

fn slug(text: &str) -> String {
    text.trim().chars().filter_map(|c| if c.is_ascii_alphanumeric() { Some(c.to_ascii_lowercase()) } else if c == '-' || c == '_' { Some(c) } else { None }).collect()
}

fn fixDir(value: &mut String, default: &Path, issues: &mut Vec<String>, what: &str) {
    let trimmed = value.trim().to_string();
    if trimmed.is_empty() {
        *value = default.to_string_lossy().into_owned();
        return;
    }
    let p = Path::new(&trimmed);
    if !p.is_absolute() {
        issues.push(format!("{what}: caminho relativo \"{trimmed}\" trocado pelo padrão"));
        *value = default.to_string_lossy().into_owned();
        return;
    }
    *value = trimmed;
}

pub fn normalize(c: &mut Config, dirs: &DefaultDirs) -> Vec<String> {
    let mut issues = Vec::new();
    c.version = configVersion;

    let v = &mut c.video;
    if !(minFps..=maxFps).contains(&v.fps) {
        issues.push(format!("fps {} fora de {minFps}..{maxFps}", v.fps));
        v.fps = v.fps.clamp(minFps, maxFps);
    }
    if v.outputHeight != 0 {
        let h = v.outputHeight.clamp(360, 4320) & !1;
        if h != v.outputHeight {
            issues.push(format!("altura de saída {} ajustada para {h}", v.outputHeight));
            v.outputHeight = h;
        }
    }
    v.preset = v.preset.clamp(1, 7);
    if !v.keyframeIntervalSeconds.is_finite() {
        v.keyframeIntervalSeconds = 1.0;
    }
    v.keyframeIntervalSeconds = v.keyframeIntervalSeconds.clamp(0.25, 10.0);
    v.monitorId = v.monitorId.trim().to_string();
    let rc = &mut v.rateControl;
    if !(minBitrateKbps..=maxBitrateKbps).contains(&rc.bitrateKbps) {
        issues.push(format!("bitrate {} kbps fora de {minBitrateKbps}..{maxBitrateKbps}", rc.bitrateKbps));
        rc.bitrateKbps = rc.bitrateKbps.clamp(minBitrateKbps, maxBitrateKbps);
    }
    let maxCap = (rc.bitrateKbps.saturating_mul(4)).min(maxBitrateKbps * 2);
    rc.maxBitrateKbps = rc.maxBitrateKbps.clamp(rc.bitrateKbps, maxCap);
    rc.quality = rc.quality.clamp(1, 51);

    let b = &mut c.buffer;
    if !(minBufferSeconds..=maxBufferSeconds).contains(&b.seconds) {
        issues.push(format!("buffer de {} s fora de {minBufferSeconds}..{maxBufferSeconds}", b.seconds));
        b.seconds = b.seconds.clamp(minBufferSeconds, maxBufferSeconds);
    }
    fixDir(&mut b.directory, &dirs.buffer, &mut issues, "buffer");

    let a = &mut c.audio;
    if a.sampleRate != 48_000 {
        issues.push(format!("taxa de amostragem {} trocada para 48000", a.sampleRate));
        a.sampleRate = 48_000;
    }
    let nearest = *aacBitrates.iter().min_by_key(|&&r| (r as i64 - a.bitrateKbps as i64).abs()).unwrap_or(&192);
    if nearest != a.bitrateKbps {
        issues.push(format!("bitrate de áudio {} ajustado para {nearest}", a.bitrateKbps));
        a.bitrateKbps = nearest;
    }
    if a.tracks.len() > maxTracks {
        issues.push(format!("{} faixas de áudio; máximo {maxTracks}", a.tracks.len()));
        a.tracks.truncate(maxTracks);
    }
    let mut used: Vec<String> = Vec::with_capacity(a.tracks.len());
    for (i, t) in a.tracks.iter_mut().enumerate() {
        let base = slug(&t.id);
        let base = if base.is_empty() { format!("faixa{}", i + 1) } else { base };
        let id = uniqueId(&base, &used);
        if id != t.id {
            issues.push(format!("id de faixa \"{}\" trocado para \"{id}\"", t.id));
            t.id = id.clone();
        }
        used.push(id);
        t.name = t.name.trim().to_string();
        if t.name.is_empty() {
            t.name = format!("Faixa {}", i + 1);
        }
        for s in t.sources.iter_mut() {
            match s {
                AudioSource::SystemOutput { deviceId, gain } | AudioSource::Microphone { deviceId, gain } => {
                    clampGain(gain);
                    if deviceId.as_deref().is_some_and(|d| d.trim().is_empty()) {
                        *deviceId = None;
                    }
                }
                AudioSource::App { exeName, displayName, gain } => {
                    clampGain(gain);
                    *exeName = exeName.trim().to_string();
                    if displayName.trim().is_empty() {
                        *displayName = exeName.trim_end_matches(".exe").to_string();
                    }
                }
                AudioSource::OtherApps { gain } => clampGain(gain),
            }
        }
        t.sources.retain(|s| !matches!(s, AudioSource::App { exeName, .. } if exeName.is_empty()));
    }
    if a.tracks.is_empty() {
        issues.push("nenhuma faixa de áudio; criada uma faixa padrão".into());
        a.tracks.push(TrackConfig { id: "geral".into(), name: "Jogo e sistema".into(), sources: vec![AudioSource::OtherApps { gain: 1.0 }] });
    }

    let mut seenKeys = Vec::new();
    let mut seenIds: Vec<String> = Vec::new();
    let mut kept = Vec::with_capacity(c.hotkeys.len());
    for mut h in std::mem::take(&mut c.hotkeys) {
        match normalizeKeys(&h.keys) {
            Ok(k) => {
                if seenKeys.contains(&k) {
                    issues.push(format!("atalho {k} repetido removido"));
                    continue;
                }
                seenKeys.push(k.clone());
                h.keys = k;
            }
            Err(e) => {
                issues.push(format!("atalho removido: {e}"));
                continue;
            }
        }
        if let HotkeyAction::Clip { seconds } = &mut h.action {
            *seconds = (*seconds).clamp(minClipSeconds, maxBufferSeconds);
        }
        let base = slug(&h.id);
        let base = if base.is_empty() { "atalho".to_string() } else { base };
        h.id = uniqueId(&base, &seenIds);
        seenIds.push(h.id.clone());
        kept.push(h);
    }
    c.hotkeys = kept;

    let vo = &mut c.voice;
    if !vo.sensitivity.is_finite() {
        vo.sensitivity = 0.6;
    }
    vo.sensitivity = vo.sensitivity.clamp(0.0, 1.0);
    vo.defaultClipSeconds = vo.defaultClipSeconds.clamp(minClipSeconds, maxBufferSeconds);
    vo.cooldownMs = vo.cooldownMs.min(60_000);
    if vo.micDeviceId.as_deref().is_some_and(|d| d.trim().is_empty()) {
        vo.micDeviceId = None;
    }
    let mut words: Vec<WakeWord> = Vec::new();
    for w in std::mem::take(&mut vo.wakeWords) {
        let word = w.word.trim().to_string();
        if word.is_empty() {
            continue;
        }
        let mut aliases: Vec<String> = Vec::new();
        for a in w.aliases {
            let a = a.trim().to_lowercase();
            if !a.is_empty() && !aliases.contains(&a) {
                aliases.push(a);
            }
        }
        if aliases.is_empty() {
            aliases.push(word.to_lowercase());
        }
        words.push(WakeWord { word, aliases });
    }
    if words.is_empty() {
        words = lance_ipc::VoiceConfig::default().wakeWords;
    }
    vo.wakeWords = words;

    fixDir(&mut c.output.clipsDirectory, &dirs.clips, &mut issues, "clipes");
    fixDir(&mut c.output.recordingsDirectory, &dirs.recordings, &mut issues, "gravações");

    let g = &mut c.general;
    if !g.soundVolume.is_finite() {
        g.soundVolume = 0.6;
    }
    g.soundVolume = g.soundVolume.clamp(0.0, 1.0);
    if g.language.trim().is_empty() {
        g.language = "pt-BR".into();
    }
    issues
}

pub struct ConfigStore {
    pub path: PathBuf,
    pub dirs: DefaultDirs,
}

impl ConfigStore {
    pub fn system() -> Self {
        Self { path: paths::configPath(), dirs: DefaultDirs::system() }
    }

    pub fn loadOrDefault(&self) -> Config {
        let (config, outcome, issues) = load(&self.path, &self.dirs);
        match &outcome {
            LoadOutcome::Loaded => log::info!("configuração carregada de {}", self.path.display()),
            LoadOutcome::Missing => log::info!("sem configuração em {}; usando padrões", self.path.display()),
            LoadOutcome::Corrupt { backup, error } => log::warn!("configuração corrompida ({error}); cópia em {:?}; usando padrões", backup),
        }
        for i in &issues {
            log::warn!("configuração: {i}");
        }
        if outcome != LoadOutcome::Loaded || !issues.is_empty() {
            if let Err(e) = save(&self.path, &config) {
                log::error!("falha ao salvar configuração: {e:#}");
            }
        }
        config
    }

    pub fn apply(&self, mut config: Config) -> Result<(Config, Vec<String>), String> {
        checkHotkeys(&config)?;
        let issues = normalize(&mut config, &self.dirs);
        save(&self.path, &config).map_err(|e| format!("Não foi possível salvar a configuração: {e:#}"))?;
        Ok((config, issues))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lance_ipc::{HotkeyBinding, VideoCodec};

    fn dirs(base: &Path) -> DefaultDirs {
        DefaultDirs { clips: base.join("clips"), recordings: base.join("clips").join("Gravacoes"), buffer: base.join("buffer") }
    }

    #[test]
    fn missingFileGivesDefaults() {
        let dir = crate::util::testDir("cfg-missing");
        let (c, outcome, issues) = load(&dir.join("config.json"), &dirs(&dir));
        assert_eq!(outcome, LoadOutcome::Missing);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(c.video.fps, 60);
        assert_eq!(c.output.clipsDirectory, dir.join("clips").to_string_lossy());
        assert_eq!(c.output.recordingsDirectory, dir.join("clips").join("Gravacoes").to_string_lossy());
        assert_eq!(c.buffer.directory, dir.join("buffer").to_string_lossy());
        assert_eq!(c.hotkeys.len(), 3);
    }

    #[test]
    fn corruptFileIsBackedUp() {
        let dir = crate::util::testDir("cfg-corrupt");
        let path = dir.join("config.json");
        std::fs::write(&path, "{ \"video\": { \"fps\": \"muito\" ").unwrap();
        let (c, outcome, _) = load(&path, &dirs(&dir));
        match outcome {
            LoadOutcome::Corrupt { backup: Some(b), .. } => assert_eq!(std::fs::read_to_string(b).unwrap(), "{ \"video\": { \"fps\": \"muito\" "),
            other => panic!("{other:?}"),
        }
        assert_eq!(c.video.fps, 60);
    }

    #[test]
    fn normalizesRanges() {
        let dir = crate::util::testDir("cfg-norm");
        let mut c = Config::default();
        c.video.fps = 500;
        c.video.rateControl.bitrateKbps = 10;
        c.video.rateControl.maxBitrateKbps = 5;
        c.video.outputHeight = 1081;
        c.buffer.seconds = 3;
        c.audio.bitrateKbps = 170;
        c.general.soundVolume = f32::NAN;
        c.voice.sensitivity = 7.0;
        let issues = normalize(&mut c, &dirs(&dir));
        assert!(!issues.is_empty());
        assert_eq!(c.video.fps, 240);
        assert_eq!(c.video.rateControl.bitrateKbps, minBitrateKbps);
        assert_eq!(c.video.rateControl.maxBitrateKbps, minBitrateKbps);
        assert_eq!(c.video.outputHeight, 1080);
        assert_eq!(c.buffer.seconds, 10);
        assert_eq!(c.audio.bitrateKbps, 160);
        assert_eq!(c.general.soundVolume, 0.6);
        assert_eq!(c.voice.sensitivity, 1.0);
        c.video.fps = 10;
        c.buffer.seconds = 99_999;
        normalize(&mut c, &dirs(&dir));
        assert_eq!(c.video.fps, 30);
        assert_eq!(c.buffer.seconds, 7200);
    }

    #[test]
    fn tracksAreUniqueAndLimited() {
        let dir = crate::util::testDir("cfg-tracks");
        let mut c = Config::default();
        c.audio.tracks = (0..11).map(|i| TrackConfig { id: if i % 2 == 0 { "dup".into() } else { String::new() }, name: String::new(), sources: vec![AudioSource::OtherApps { gain: 9.0 }] }).collect();
        normalize(&mut c, &dirs(&dir));
        assert_eq!(c.audio.tracks.len(), 8);
        let ids: Vec<&str> = c.audio.tracks.iter().map(|t| t.id.as_str()).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 8, "{ids:?}");
        assert_eq!(ids[0], "dup");
        assert_eq!(ids[2], "dup2");
        assert!(c.audio.tracks.iter().all(|t| !t.name.is_empty()));
        assert!(matches!(c.audio.tracks[0].sources[0], AudioSource::OtherApps { gain } if gain == 4.0));
        c.audio.tracks.clear();
        normalize(&mut c, &dirs(&dir));
        assert_eq!(c.audio.tracks.len(), 1);
    }

    #[test]
    fn hotkeysNormalizeAndValidate() {
        let dir = crate::util::testDir("cfg-hk");
        let mut c = Config::default();
        c.hotkeys = vec![
            HotkeyBinding { id: "a".into(), keys: "alt+f10".into(), action: HotkeyAction::Clip { seconds: 1 } },
            HotkeyBinding { id: "a".into(), keys: "Alt+F10".into(), action: HotkeyAction::ToggleRecording },
            HotkeyBinding { id: "c".into(), keys: "Alt+Nada".into(), action: HotkeyAction::ToggleRecording },
            HotkeyBinding { id: "a".into(), keys: "ctrl+shift+r".into(), action: HotkeyAction::ToggleRecording },
        ];
        assert!(checkHotkeys(&c).is_err());
        normalize(&mut c, &dirs(&dir));
        assert_eq!(c.hotkeys.len(), 2);
        assert_eq!(c.hotkeys[0].keys, "Alt+F10");
        assert_eq!(c.hotkeys[0].action, HotkeyAction::Clip { seconds: 5 });
        assert_eq!(c.hotkeys[1].keys, "Ctrl+Shift+R");
        assert_eq!(c.hotkeys[1].id, "a2");
        assert!(checkHotkeys(&c).is_ok());
    }

    #[test]
    fn saveIsAtomicAndRoundTrips() {
        let dir = crate::util::testDir("cfg-save");
        let path = dir.join("sub").join("config.json");
        let store = ConfigStore { path: path.clone(), dirs: dirs(&dir) };
        let first = store.loadOrDefault();
        assert!(path.exists());
        let mut changed = first.clone();
        changed.video.codec = VideoCodec::Av1;
        changed.video.fps = 144;
        let (saved, _) = store.apply(changed).unwrap();
        let again = store.loadOrDefault();
        assert_eq!(saved, again);
        assert_eq!(again.video.fps, 144);
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        assert_eq!(leftovers.len(), 1, "{leftovers:?}");
        let mut bad = again.clone();
        bad.hotkeys[0].keys = "Alt+Xyz".into();
        assert!(store.apply(bad).is_err());
        assert_eq!(store.loadOrDefault(), again);
    }
}
