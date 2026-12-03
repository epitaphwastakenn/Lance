use crate::hotkeys::{normalizeKeys, parseHotkey};
use crate::i18n::{Lang, Msg};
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

fn parseVersioned(text: &[u8]) -> Result<(Config, u64), serde_json::Error> {
    let value: serde_json::Value = serde_json::from_slice(text)?;
    let fileVersion = value.get("version").and_then(|v| v.as_u64()).unwrap_or(1);
    Ok((serde_json::from_value::<Config>(value)?, fileVersion))
}

pub fn load(path: &Path, dirs: &DefaultDirs) -> (Config, LoadOutcome, Vec<String>) {
    let (mut config, fileVersion, outcome) = match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), configVersion as u64, LoadOutcome::Missing),
        Err(e) => (Config::default(), configVersion as u64, LoadOutcome::Corrupt { backup: None, error: e.to_string() }),
        Ok(bytes) => {
            let text = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
            match parseVersioned(text) {
                Ok((c, v)) => (c, v, LoadOutcome::Loaded),
                Err(e) => {
                    let backup = path.with_extension("json.bak");
                    let saved = std::fs::copy(path, &backup).ok().map(|_| backup);
                    (Config::default(), configVersion as u64, LoadOutcome::Corrupt { backup: saved, error: e.to_string() })
                }
            }
        }
    };
    let mut issues = migrate(&mut config, fileVersion);
    issues.extend(normalize(&mut config, dirs));
    (config, outcome, issues)
}

pub fn migrate(c: &mut Config, fileVersion: u64) -> Vec<String> {
    let mut issues = Vec::new();
    if fileVersion < 2 {
        c.general.language = Lang::En.tag().into();
        issues.push("migrated config v1 -> v2 (language en)".into());
        if c.voice.language.trim().is_empty() {
            c.voice.language = Lang::PtBr.tag().into();
            issues.push("migrated config v1 -> v2 (voice pt-BR kept)".into());
        }
    }
    issues
}

pub fn save(path: &Path, config: &Config) -> Result<()> {
    let dir = path.parent().context("configuration path has no folder")?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let text = serde_json::to_string_pretty(config)?;
    let tmp = path.with_extension(format!("json.tmp{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        f.write_all(text.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("replacing {}", path.display()));
    }
    Ok(())
}

pub fn checkHotkeys(config: &Config) -> Result<(), Msg> {
    let mut seen = Vec::new();
    for b in &config.hotkeys {
        let hk = parseHotkey(&b.keys).map_err(|e| Msg::new("config.hotkeyInvalid").inner(e))?;
        if seen.contains(&hk) {
            return Err(Msg::new("config.hotkeyDuplicate").arg(b.keys.trim()));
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
    let lang = Lang::parse(&c.general.language);
    c.general.language = lang.tag().into();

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
            t.name = Msg::new("track.numbered").arg(i + 1).text(lang);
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
        a.tracks.push(TrackConfig { id: "geral".into(), name: Msg::new("track.gameAndSystem").text(lang), sources: vec![AudioSource::OtherApps { gain: 1.0 }] });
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
    vo.language = if vo.language.trim().is_empty() { String::new() } else { Lang::parse(&vo.language).tag().into() };
    let mut words: Vec<WakeWord> = Vec::new();
    for w in std::mem::take(&mut vo.wakeWords) {
        let word = w.word.trim().to_string();
        if word.is_empty() {
            continue;
        }
        let aliases = cleanAliases(w.aliases, &word);
        let aliasesEn = cleanAliases(w.aliasesEn, &word);
        words.push(WakeWord { word, aliases, aliasesEn });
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

    let u = &mut c.updates;
    let skip = u.skipVersion.trim();
    u.skipVersion = if skip.is_empty() {
        String::new()
    } else {
        match skip.parse::<crate::updater::Ver>() {
            Ok(v) => v.to_string(),
            Err(_) => {
                issues.push(format!("versão ignorada inválida \"{skip}\" removida"));
                String::new()
            }
        }
    };
    issues
}

fn cleanAliases(list: Vec<String>, word: &str) -> Vec<String> {
    let mut aliases: Vec<String> = Vec::new();
    for a in list {
        let a = a.trim().to_lowercase();
        if !a.is_empty() && !aliases.contains(&a) {
            aliases.push(a);
        }
    }
    if aliases.is_empty() {
        aliases.push(word.to_lowercase());
    }
    aliases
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

    pub fn apply(&self, mut config: Config) -> Result<(Config, Vec<String>), Msg> {
        checkHotkeys(&config)?;
        let issues = normalize(&mut config, &self.dirs);
        save(&self.path, &config).map_err(|e| Msg::new("config.saveFailed").arg(format!("{e:#}")))?;
        Ok((config, issues))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lance_ipc::{HotkeyBinding, VideoCodec};

    fn dirs(base: &Path) -> DefaultDirs {
        DefaultDirs { clips: base.join("clips"), recordings: paths::legacy(&base.join("clips"), "Gravacoes", "Recordings"), buffer: base.join("buffer") }
    }

    #[test]
    fn missingFileGivesDefaults() {
        let dir = crate::util::testDir("cfg-missing");
        let (c, outcome, issues) = load(&dir.join("config.json"), &dirs(&dir));
        assert_eq!(outcome, LoadOutcome::Missing);
        assert!(issues.is_empty(), "{issues:?}");
        assert_eq!(c.video.fps, 60);
        assert_eq!(c.version, 2);
        assert_eq!(c.general.language, "en");
        assert_eq!(c.output.clipsDirectory, dir.join("clips").to_string_lossy());
        assert_eq!(c.output.recordingsDirectory, dir.join("clips").join("Recordings").to_string_lossy());
        assert_eq!(c.buffer.directory, dir.join("buffer").to_string_lossy());
        assert_eq!(c.hotkeys.len(), 3);
    }

    #[test]
    fn legacyRecordingsFolderIsKept() {
        let dir = crate::util::testDir("cfg-legacy");
        std::fs::create_dir_all(dir.join("clips").join("Gravacoes")).unwrap();
        let (c, _, _) = load(&dir.join("config.json"), &dirs(&dir));
        assert_eq!(c.output.recordingsDirectory, dir.join("clips").join("Gravacoes").to_string_lossy());
        assert_eq!(paths::legacy(&dir.join("clips"), "Exportados", "Exports"), dir.join("clips").join("Exports"));
    }

    fn loadText(name: &str, text: &str) -> (Config, Vec<String>, PathBuf) {
        let dir = crate::util::testDir(name);
        let path = dir.join("config.json");
        std::fs::write(&path, text).unwrap();
        let (c, outcome, issues) = load(&path, &dirs(&dir));
        assert_eq!(outcome, LoadOutcome::Loaded);
        (c, issues, dir)
    }

    #[test]
    fn v1FilesMigrateToEnglish() {
        let mut v1 = serde_json::to_value(Config::default()).unwrap();
        v1["version"] = 1.into();
        v1["general"]["language"] = "pt-BR".into();
        let (c, issues, dir) = loadText("cfg-migrate-v1", &serde_json::to_string_pretty(&v1).unwrap());
        assert_eq!(c.general.language, "en");
        assert_eq!(c.voice.language, "pt-BR");
        assert_eq!(c.version, 2);
        assert!(issues.iter().any(|i| i.contains("v1 -> v2")), "{issues:?}");
        let store = ConfigStore { path: dir.join("config.json"), dirs: dirs(&dir) };
        let saved = store.loadOrDefault();
        assert_eq!(saved.general.language, "en");
        let onDisk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("config.json")).unwrap()).unwrap();
        assert_eq!(onDisk["version"], 2);
        assert_eq!(onDisk["general"]["language"], "en");
        assert_eq!(onDisk["voice"]["language"], "pt-BR");
        let (again, issues, _) = loadText("cfg-migrate-v1b", &std::fs::read_to_string(dir.join("config.json")).unwrap());
        assert_eq!(again.general.language, "en");
        assert_eq!(again.voice.language, "pt-BR");
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn invalidSkipVersionIsCleared() {
        let (c, issues, _) = loadText("cfg-skip-bad", r#"{ "version": 2, "updates": { "check": true, "auto": false, "skipVersion": "v1.2" } }"#);
        assert_eq!(c.updates.skipVersion, "");
        assert!(!c.updates.auto && c.updates.check);
        assert!(issues.iter().any(|i| i.contains("v1.2")), "{issues:?}");
        let (c, _, _) = loadText("cfg-skip-good", r#"{ "version": 2, "updates": { "skipVersion": " v1.2.3 " } }"#);
        assert_eq!(c.updates.skipVersion, "1.2.3");
        let (c, _, _) = loadText("cfg-skip-none", r#"{ "version": 2 }"#);
        assert_eq!(c.updates, lance_ipc::UpdateConfig::default());
    }

    #[test]
    fn missingVersionCountsAsV1() {
        let (c, issues, _) = loadText("cfg-migrate-nover", r#"{ "general": { "language": "pt-BR" } }"#);
        assert_eq!(c.general.language, "en");
        assert!(issues.iter().any(|i| i.contains("v1 -> v2")), "{issues:?}");
    }

    #[test]
    fn v2FilesKeepTheirLanguage() {
        let (c, issues, _) = loadText("cfg-v2-pt", r#"{ "version": 2, "general": { "language": "pt-BR" } }"#);
        assert_eq!(c.general.language, "pt-BR");
        assert!(!issues.iter().any(|i| i.contains("v1 -> v2")), "{issues:?}");
        let (c, _, _) = loadText("cfg-v2-pt-lower", r#"{ "version": 2, "general": { "language": "pt-br" }, "voice": { "language": "EN-us" } }"#);
        assert_eq!(c.general.language, "pt-BR");
        assert_eq!(c.voice.language, "en");
        let (c, _, _) = loadText("cfg-v2-pt-short", r#"{ "version": 2, "general": { "language": "PT" }, "voice": { "language": "pt" } }"#);
        assert_eq!(c.general.language, "pt-BR");
        assert_eq!(c.voice.language, "pt-BR");
        let (c, _, _) = loadText("cfg-v2-garbage", r#"{ "version": 2, "general": { "language": "klingon" }, "voice": { "language": "  " } }"#);
        assert_eq!(c.general.language, "en");
        assert_eq!(c.voice.language, "");
        let (c, _, _) = loadText("cfg-v2-empty", r#"{ "version": 2, "general": { "language": "" } }"#);
        assert_eq!(c.general.language, "en");
    }

    #[test]
    fn aliasesArePerLanguage() {
        let dir = crate::util::testDir("cfg-aliases");
        let mut c = Config::default();
        c.voice.wakeWords = vec![
            WakeWord { word: " Sexta ".into(), aliases: vec![" Sesta ".into(), "sesta".into(), "".into()], aliasesEn: Vec::new() },
            WakeWord { word: "Jarvis".into(), aliases: Vec::new(), aliasesEn: vec!["JARVIS".into(), " jarvis ".into(), "jarvys".into()] },
        ];
        normalize(&mut c, &dirs(&dir));
        assert_eq!(c.voice.wakeWords[0].word, "Sexta");
        assert_eq!(c.voice.wakeWords[0].aliases, vec!["sesta".to_string()]);
        assert_eq!(c.voice.wakeWords[0].aliasesEn, vec!["sexta".to_string()]);
        assert_eq!(c.voice.wakeWords[1].aliases, vec!["jarvis".to_string()]);
        assert_eq!(c.voice.wakeWords[1].aliasesEn, vec!["jarvis".to_string(), "jarvys".to_string()]);
    }

    #[test]
    fn synthesizedTrackNamesFollowTheLanguage() {
        let dir = crate::util::testDir("cfg-tracknames");
        for (lang, numbered, fallback) in [("en", "Track 2", "Game and system"), ("pt-BR", "Faixa 2", "Jogo e sistema")] {
            let mut c = Config::default();
            c.general.language = lang.into();
            c.audio.tracks[1].name = "  ".into();
            normalize(&mut c, &dirs(&dir));
            assert_eq!(c.audio.tracks[1].name, numbered);
            assert_eq!(c.audio.tracks[0].name, "Game and system");
            c.audio.tracks.clear();
            normalize(&mut c, &dirs(&dir));
            assert_eq!(c.audio.tracks[0].name, fallback);
        }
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
        assert_eq!(checkHotkeys(&c).unwrap_err().code, "config.hotkeyDuplicate");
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
        let err = store.apply(bad).unwrap_err();
        assert_eq!(err.code, "config.hotkeyInvalid");
        assert_eq!(err.text(Lang::En), "Invalid shortcut: Unknown key \"Xyz\" in \"Alt+Xyz\"");
        assert_eq!(store.loadOrDefault(), again);
    }
}
