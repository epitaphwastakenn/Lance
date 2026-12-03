use super::hash::{sameHash, sha256File};
use super::release::Ver;
use super::state::{Latest, UpdateFile};
use crate::util::wide;
use crate::winhttp::Http;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

pub const chunkBytes: usize = 256 * 1024;
pub const spareBytes: u64 = 512 * 1024 * 1024;
const quickRetries: u32 = 3;
const partMaxAge: Duration = Duration::from_secs(14 * 86_400);
const resultMaxAge: Duration = Duration::from_secs(30 * 86_400);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    Blocked(&'static str),
    Stopped,
    NoSpace { need: u64, free: u64 },
    Checksum(String),
    Network(String),
}

pub trait Control {
    fn blocker(&self) -> Option<&'static str>;
    fn stopped(&self) -> bool;
    fn unpaced(&self) -> bool;
    fn progress(&self, done: u64, total: u64);
    fn cancelFlag(&self) -> Option<&AtomicBool> {
        None
    }
}

pub fn setupName(version: &str) -> String {
    format!("Lance-Setup-{version}.exe")
}

pub fn partName(version: &str) -> String {
    format!("Lance-Setup-{version}.exe.part")
}

pub fn freeSpace(dir: &Path) -> Option<u64> {
    let w = wide(&dir.to_string_lossy());
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(w.pcwstr(), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

pub fn verify(path: &Path, size: u64, sha: &str, cancel: Option<&AtomicBool>) -> Result<(), String> {
    let len = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.len();
    if len != size {
        return Err(format!("size {len} != {size}"));
    }
    let got = sha256File(path, cancel).map_err(|e| format!("{e:#}"))?;
    if sameHash(&got, sha) { Ok(()) } else { Err(format!("sha256 {got} != {}", sha.to_ascii_lowercase())) }
}

fn pause(ctl: &dyn Control, d: Duration) -> bool {
    let until = Instant::now() + d;
    while Instant::now() < until {
        if ctl.stopped() {
            return false;
        }
        std::thread::sleep((until - Instant::now()).min(Duration::from_millis(50)));
    }
    true
}

enum Transfer {
    Done,
    Short(String),
}

pub fn download(http: &Http, dir: &Path, latest: &Latest, bytesPerSecond: u64, ctl: &dyn Control) -> Result<PathBuf, DownloadError> {
    let size = latest.setupSize;
    let fin = dir.join(setupName(&latest.version));
    let part = dir.join(partName(&latest.version));
    std::fs::create_dir_all(dir).map_err(|e| DownloadError::Network(format!("creating {}: {e}", dir.display())))?;
    if fin.exists() {
        match verify(&fin, size, &latest.sha256, ctl.cancelFlag()) {
            Ok(()) => return Ok(fin),
            Err(e) => {
                log::info!("update: discarding {} ({e})", fin.display());
                let _ = std::fs::remove_file(&fin);
            }
        }
    }
    let need = size.saturating_add(spareBytes);
    if let Some(free) = freeSpace(dir) {
        if free < need {
            return Err(DownloadError::NoSpace { need, free });
        }
    }
    let mut restarted = false;
    let mut retries = 0;
    loop {
        if ctl.stopped() {
            return Err(DownloadError::Stopped);
        }
        if let Some(b) = ctl.blocker() {
            return Err(DownloadError::Blocked(b));
        }
        let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if have > size {
            let _ = std::fs::remove_file(&part);
            have = 0;
        }
        if have == size && size > 0 {
            break;
        }
        let range = format!("bytes={have}-");
        let mut headers = vec![("Accept", "application/octet-stream")];
        if have > 0 {
            headers.push(("Range", range.as_str()));
        }
        let mut resp = http.get(&latest.setupUrl, &headers, false).map_err(|e| DownloadError::Network(format!("{e:#}")))?;
        let append = match resp.status {
            206 => {
                let cr = resp.header("Content-Range").unwrap_or_default();
                if have == 0 || !cr.trim().to_ascii_lowercase().starts_with(&format!("bytes {have}-")) {
                    return Err(DownloadError::Network(format!("unexpected Content-Range {cr:?} for {range}")));
                }
                true
            }
            200 => false,
            416 if !restarted => {
                restarted = true;
                drop(resp);
                let _ = std::fs::remove_file(&part);
                continue;
            }
            s => return Err(DownloadError::Network(format!("HTTP {s} for {}", resp.finalUrl))),
        };
        if !append {
            have = 0;
        }
        let mut out = OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(&part).map_err(|e| DownloadError::Network(format!("opening {}: {e}", part.display())))?;
        let started = Instant::now();
        let mut sent = 0u64;
        let mut done = have;
        let mut buf = vec![0u8; chunkBytes];
        let transfer = loop {
            if ctl.stopped() {
                let _ = out.flush();
                return Err(DownloadError::Stopped);
            }
            if let Some(b) = ctl.blocker() {
                let _ = out.flush();
                return Err(DownloadError::Blocked(b));
            }
            let left = (size - done) as usize;
            let want = if left == 0 { 1 } else { left.min(chunkBytes) };
            let n = match resp.read(&mut buf[..want]) {
                Ok(n) => n,
                Err(e) => break Transfer::Short(format!("{e:#}")),
            };
            if n == 0 {
                break if done == size { Transfer::Done } else { Transfer::Short(format!("connection closed at {done} of {size} bytes")) };
            }
            if left == 0 {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Err(DownloadError::Checksum(format!("the server sent more than {size} bytes")));
            }
            out.write_all(&buf[..n]).map_err(|e| DownloadError::Network(format!("writing {}: {e}", part.display())))?;
            done += n as u64;
            sent += n as u64;
            ctl.progress(done, size);
            if bytesPerSecond > 0 && !ctl.unpaced() {
                let due = Duration::from_secs_f64(sent as f64 / bytesPerSecond as f64);
                let elapsed = started.elapsed();
                if due > elapsed && !pause(ctl, due - elapsed) {
                    let _ = out.flush();
                    return Err(DownloadError::Stopped);
                }
            }
        };
        let _ = out.flush();
        drop(out);
        drop(resp);
        match transfer {
            Transfer::Done => break,
            Transfer::Short(why) => {
                if done > have && retries < quickRetries {
                    retries += 1;
                    log::info!("update: transfer interrupted ({why}); resuming at {done} bytes");
                    if !pause(ctl, Duration::from_secs(1)) {
                        return Err(DownloadError::Stopped);
                    }
                    continue;
                }
                return Err(DownloadError::Network(why));
            }
        }
    }
    if let Err(e) = verify(&part, size, &latest.sha256, ctl.cancelFlag()) {
        let _ = std::fs::remove_file(&part);
        return Err(DownloadError::Checksum(e));
    }
    std::fs::rename(&part, &fin).map_err(|e| DownloadError::Network(format!("renaming {}: {e}", part.display())))?;
    Ok(fin)
}

fn versionOf<'a>(name: &'a str, suffix: &str) -> Option<&'a str> {
    name.strip_prefix("Lance-Setup-")?.strip_suffix(suffix)
}

fn olderThan(path: &Path, age: Duration, now: SystemTime) -> bool {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d > age)
}

pub fn cleanup(dir: &Path, current: Ver, file: &UpdateFile, now: SystemTime) -> Vec<String> {
    let latest = file.latest.as_ref().map(|l| l.version.as_str());
    let downloaded = file.downloaded.as_ref().map(|d| d.version.as_str());
    let mut removed = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return removed };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let drop = if let Some(v) = versionOf(&name, ".exe.part") {
            latest != Some(v) || olderThan(&p, partMaxAge, now)
        } else if let Some(v) = versionOf(&name, ".exe") {
            match v.parse::<Ver>() {
                Ok(ver) if ver > current => latest != Some(v) && downloaded != Some(v),
                _ => true,
            }
        } else if name.starts_with("result-") && name.ends_with(".json") {
            olderThan(&p, resultMaxAge, now)
        } else {
            false
        };
        if drop && std::fs::remove_file(&p).is_ok() {
            removed.push(name);
        }
    }
    removed.sort();
    removed
}

#[cfg(test)]
mod tests {
    use super::super::state::Downloaded;
    use super::*;

    #[test]
    fn cleanupKeepsOnlyWhatIsNeeded() {
        let dir = crate::util::testDir("updater-cleanup");
        for name in ["Lance-Setup-0.9.0.exe", "Lance-Setup-1.0.0.exe", "Lance-Setup-1.1.0.exe", "Lance-Setup-1.2.0.exe", "Lance-Setup-1.2.0.exe.part", "Lance-Setup-1.1.5.exe.part", "Lance-Setup-x.exe", "result-aa.json", "state.json", "notes.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let mut f = UpdateFile::default();
        f.latest = Some(Latest { version: "1.2.0".into(), ..Default::default() });
        f.downloaded = Some(Downloaded { version: "1.1.0".into(), ..Default::default() });
        let removed = cleanup(&dir, "1.0.0".parse().unwrap(), &f, SystemTime::now());
        assert_eq!(removed, vec!["Lance-Setup-0.9.0.exe", "Lance-Setup-1.0.0.exe", "Lance-Setup-1.1.5.exe.part", "Lance-Setup-x.exe"]);
        let later = SystemTime::now() + Duration::from_secs(40 * 86_400);
        let removed = cleanup(&dir, "1.1.0".parse().unwrap(), &f, later);
        assert_eq!(removed, vec!["Lance-Setup-1.1.0.exe", "Lance-Setup-1.2.0.exe.part", "result-aa.json"]);
        assert!(!dir.join("Lance-Setup-1.1.0.exe").exists() && dir.join("Lance-Setup-1.2.0.exe").exists() && dir.join("state.json").exists() && dir.join("notes.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn freeSpaceIsReported() {
        let dir = crate::util::testDir("updater-space");
        assert!(freeSpace(&dir).is_some_and(|f| f > 0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
