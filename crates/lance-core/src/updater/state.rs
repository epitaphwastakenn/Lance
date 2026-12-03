use super::release::Ver;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const schema: u32 = 1;
pub const fileName: &str = "state.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Latest {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub publishedAt: String,
    pub pageUrl: String,
    pub setupUrl: String,
    pub setupSize: u64,
    pub sha256: String,
}

impl Latest {
    pub fn ver(&self) -> Option<Ver> {
        self.version.parse().ok()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Downloaded {
    pub version: String,
    pub file: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Installing {
    pub version: String,
    pub from: String,
    pub attemptId: String,
    pub installerPid: u32,
    pub startedUnix: u64,
    pub trigger: String,
    pub relaunchUi: bool,
    pub exe: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attempt {
    pub installs: u32,
    pub lastInstallUnix: u64,
    pub downloads: u32,
    pub downloadDay: u64,
    pub lastError: String,
    pub errorCode: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JustUpdated {
    pub from: String,
    pub to: String,
    pub atUnix: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateFile {
    pub schema: u32,
    pub lastCheckUnix: u64,
    pub nextCheckUnix: u64,
    pub etag: String,
    pub failures: u32,
    pub latest: Option<Latest>,
    pub downloaded: Option<Downloaded>,
    pub installing: Option<Installing>,
    pub attempts: BTreeMap<String, Attempt>,
    pub justUpdated: Option<JustUpdated>,
}

impl Default for UpdateFile {
    fn default() -> Self {
        Self { schema, lastCheckUnix: 0, nextCheckUnix: 0, etag: String::new(), failures: 0, latest: None, downloaded: None, installing: None, attempts: BTreeMap::new(), justUpdated: None }
    }
}

impl UpdateFile {
    pub fn attempt(&mut self, version: &str) -> &mut Attempt {
        self.attempts.entry(version.to_string()).or_default()
    }

    pub fn attemptOf(&self, version: &str) -> Attempt {
        self.attempts.get(version).cloned().unwrap_or_default()
    }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join(fileName)
}

pub fn load(dir: &Path) -> UpdateFile {
    let p = path(dir);
    let bytes = match std::fs::read(&p) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return UpdateFile::default(),
        Err(e) => {
            log::warn!("update: can't read {}: {e}", p.display());
            return UpdateFile::default();
        }
    };
    let text = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
    match serde_json::from_slice::<UpdateFile>(text) {
        Ok(mut f) => {
            f.schema = schema;
            f
        }
        Err(e) => {
            let backup = p.with_extension("json.bak");
            let moved = std::fs::rename(&p, &backup).is_ok();
            log::warn!("update: {} is corrupt ({e}); moved to .bak: {moved}; using defaults", p.display());
            UpdateFile::default()
        }
    }
}

pub fn save(dir: &Path, file: &UpdateFile) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let p = path(dir);
    let text = serde_json::to_string_pretty(file)?;
    let tmp = dir.join(format!("{fileName}.tmp{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        f.write_all(text.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
    }
    if let Err(e) = std::fs::rename(&tmp, &p) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("replacing {}", p.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> UpdateFile {
        let mut f = UpdateFile { lastCheckUnix: 1_765_360_000, nextCheckUnix: 1_765_381_600, etag: "W/\"6a1f\"".into(), failures: 1, ..Default::default() };
        f.latest = Some(Latest { version: "1.1.0".into(), tag: "v1.1.0".into(), notes: "### Added\n- é".into(), publishedAt: "2026-12-10T12:00:00Z".into(), pageUrl: "https://github.com/o/r/releases/tag/v1.1.0".into(), setupUrl: "https://github.com/o/r/releases/download/v1.1.0/Lance-Setup.exe".into(), setupSize: 121_705_130, sha256: "ab".repeat(32) });
        f.downloaded = Some(Downloaded { version: "1.1.0".into(), file: "Lance-Setup-1.1.0.exe".into(), sha256: "ab".repeat(32), size: 121_705_130 });
        f.installing = Some(Installing { version: "1.1.0".into(), from: "1.0.0".into(), attemptId: "0011223344556677".into(), installerPid: 4242, startedUnix: 1_765_361_000, trigger: "manual".into(), relaunchUi: true, exe: String::new() });
        f.attempt("1.1.0").installs = 1;
        f.justUpdated = Some(JustUpdated { from: "0.9.0".into(), to: "1.0.0".into(), atUnix: 1_765_300_000 });
        f
    }

    #[test]
    fn stateRoundTripsAtomically() {
        let dir = crate::util::testDir("updater-state");
        let f = sample();
        save(&dir, &f).unwrap();
        assert_eq!(load(&dir), f);
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["state.json".to_string()]);
        let text = std::fs::read_to_string(path(&dir)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["attempts"]["1.1.0"]["installs"], 1);
        assert_eq!(v["installing"]["installerPid"], 4242);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corruptStateIsBackedUp() {
        let dir = crate::util::testDir("updater-state-bad");
        std::fs::write(path(&dir), b"{ not json").unwrap();
        assert_eq!(load(&dir), UpdateFile::default());
        assert!(dir.join("state.json.bak").is_file());
        assert!(!path(&dir).exists());
        std::fs::write(path(&dir), b"\xEF\xBB\xBF{ \"failures\": 2, \"unknown\": 1 }").unwrap();
        assert_eq!(load(&dir).failures, 2);
        assert_eq!(load(&dir.join("missing")), UpdateFile::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
