use crate::clip::{sidecarPath, writeSidecar};
use anyhow::{Context, Result, bail};
use lance_ipc::{ClipMeta, ClipTrim};
use lance_mkv::ebml::{idCluster, idDuration, idEbml, idInfo, idSegment, idSimpleBlock, idTimestamp, idVoid, putFloat};
use std::fs::{File, OpenOptions};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const journalSuffix: &str = ".lance.partial";
const sharingViolation: i32 = 32;
const maxInfoBytes: u64 = 64 * 1024;
const maxClusterBytes: u64 = 512 * 1024 * 1024;
const ticksPerSecond: f64 = 10_000.0;

#[derive(Debug, PartialEq)]
pub enum Recovered {
    Repaired { seconds: f64 },
    Empty,
    Busy,
    Finished,
}

pub struct Scan {
    pub durationSlot: Option<u64>,
    pub lastTick: Option<i64>,
    pub clusters: u64,
}

pub fn journalPath(mkv: &Path) -> PathBuf {
    let stem = mkv.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    mkv.with_file_name(format!("{stem}{journalSuffix}"))
}

pub fn writeJournal(mkv: &Path, meta: &ClipMeta) -> Result<()> {
    let path = journalPath(mkv);
    std::fs::write(&path, serde_json::to_vec_pretty(meta)?).with_context(|| format!("criando {}", path.display()))
}

fn elementId(data: &[u8]) -> Option<(u32, usize)> {
    let first = *data.first()?;
    let len = first.leading_zeros() as usize + 1;
    if len > 4 || data.len() < len {
        return None;
    }
    Some((data[..len].iter().fold(0u32, |v, b| (v << 8) | *b as u32), len))
}

fn elementSize(data: &[u8]) -> Option<(Option<u64>, usize)> {
    let first = *data.first()?;
    let len = first.leading_zeros() as usize + 1;
    if len > 8 || data.len() < len {
        return None;
    }
    let value = data[1..len].iter().fold((first as u64) & (0xFFu64 >> len), |v, b| (v << 8) | *b as u64);
    let unknown = value == (1u64 << (7 * len)) - 1;
    Some(((!unknown).then_some(value), len))
}

fn header(data: &[u8]) -> Option<(u32, usize, Option<u64>)> {
    let (id, a) = elementId(data)?;
    let (size, b) = elementSize(&data[a..])?;
    Some((id, a + b, size))
}

fn readAt(f: &File, mut pos: u64, buf: &mut [u8]) -> Result<usize> {
    let mut done = 0;
    while done < buf.len() {
        let n = f.seek_read(&mut buf[done..], pos)?;
        if n == 0 {
            break;
        }
        done += n;
        pos += n as u64;
    }
    Ok(done)
}

fn readExact(f: &File, pos: u64, len: u64) -> Result<Vec<u8>> {
    let mut buf = vec![0u8; len as usize];
    if readAt(f, pos, &mut buf)? != buf.len() {
        bail!("fim do arquivo na posição {pos}");
    }
    Ok(buf)
}

fn durationSlot(data: &[u8], base: u64) -> Option<u64> {
    let mut pos = 0;
    while pos < data.len() {
        let (id, h, size) = header(&data[pos..])?;
        let total = h + size? as usize;
        if (id == idVoid || id == idDuration) && total == 11 {
            return Some(base + pos as u64);
        }
        pos += total;
    }
    None
}

fn lastTick(data: &[u8]) -> Option<i64> {
    let mut pos = 0;
    let mut clusterTime = 0i64;
    let mut last = None;
    while pos < data.len() {
        let Some((id, h, Some(size))) = header(&data[pos..]) else { break };
        let body = pos + h;
        let end = body + size as usize;
        if end > data.len() {
            break;
        }
        if id == idTimestamp {
            clusterTime = data[body..end].iter().fold(0i64, |v, b| (v << 8) | *b as i64);
        } else if id == idSimpleBlock {
            if let Some((_, n)) = elementSize(&data[body..end]) {
                if body + n + 2 <= end {
                    let rel = i16::from_be_bytes([data[body + n], data[body + n + 1]]) as i64;
                    last = Some(last.map_or(clusterTime + rel, |l: i64| l.max(clusterTime + rel)));
                }
            }
        }
        pos = end;
    }
    last
}

pub fn scan(f: &File) -> Result<Scan> {
    let len = f.metadata()?.len();
    let mut head = [0u8; 12];
    let n = readAt(f, 0, &mut head)?;
    let (id, h, size) = header(&head[..n]).context("cabeçalho ilegível")?;
    if id != idEbml {
        bail!("não é um arquivo Matroska");
    }
    let mut pos = h as u64 + size.context("cabeçalho EBML sem tamanho")?;
    let n = readAt(f, pos, &mut head)?;
    let (id, h, _) = header(&head[..n]).context("segmento ilegível")?;
    if id != idSegment {
        bail!("segmento Matroska ausente");
    }
    pos += h as u64;
    let mut slot = None;
    let mut last: Option<(u64, u64)> = None;
    let mut clusters = 0;
    while pos < len {
        let n = readAt(f, pos, &mut head)?;
        let Some((id, h, Some(size))) = header(&head[..n]) else { break };
        let body = pos + h as u64;
        let end = body + size;
        if end > len {
            break;
        }
        if id == idInfo && size <= maxInfoBytes {
            slot = durationSlot(&readExact(f, body, size)?, body);
        } else if id == idCluster {
            clusters += 1;
            last = Some((body, size));
        }
        pos = end;
    }
    let lastTick = match last {
        Some((body, size)) if size <= maxClusterBytes => lastTick(&readExact(f, body, size)?),
        _ => None,
    };
    Ok(Scan { durationSlot: slot, lastTick, clusters })
}

pub fn recover(mkv: &Path) -> Result<Recovered> {
    let journal = journalPath(mkv);
    if sidecarPath(mkv).exists() {
        let _ = std::fs::remove_file(&journal);
        return Ok(Recovered::Finished);
    }
    let file = match OpenOptions::new().read(true).write(true).share_mode(0).open(mkv) {
        Ok(f) => f,
        Err(e) if e.raw_os_error() == Some(sharingViolation) => return Ok(Recovered::Busy),
        Err(e) => return Err(e).with_context(|| format!("abrindo {}", mkv.display())),
    };
    if sidecarPath(mkv).exists() {
        let _ = std::fs::remove_file(&journal);
        return Ok(Recovered::Finished);
    }
    let mut meta: ClipMeta = serde_json::from_slice(&std::fs::read(&journal)?).context("arquivo de recuperação ilegível")?;
    let found = scan(&file)?;
    let Some(tick) = found.lastTick else {
        drop(file);
        std::fs::remove_file(mkv).with_context(|| format!("apagando {}", mkv.display()))?;
        let _ = std::fs::remove_file(&journal);
        return Ok(Recovered::Empty);
    };
    let frameTicks = if meta.video.fps > 0.0 { (ticksPerSecond / meta.video.fps).round() as i64 } else { 0 };
    let endTicks = (tick + frameTicks).max(0);
    if let Some(slot) = found.durationSlot {
        let mut patch = Vec::with_capacity(11);
        putFloat(&mut patch, idDuration, endTicks as f64);
        if patch.len() == 11 {
            file.seek_write(&patch, slot)?;
        }
    }
    file.sync_all()?;
    drop(file);
    let seconds = (endTicks as f64 / ticksPerSecond * 1000.0).round() / 1000.0;
    meta.durationSeconds = seconds;
    meta.trim = Some(ClipTrim { inSeconds: 0.0, outSeconds: seconds });
    writeSidecar(mkv, &meta)?;
    let _ = std::fs::remove_file(&journal);
    Ok(Recovered::Repaired { seconds })
}

pub fn recoverDir(dir: &Path) -> Vec<(PathBuf, Result<Recovered>)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(stem) = name.strip_suffix(journalSuffix) else { continue };
        let mkv = dir.join(format!("{stem}.mkv"));
        if !mkv.exists() {
            let _ = std::fs::remove_file(e.path());
            continue;
        }
        let result = recover(&mkv);
        out.push((mkv, result));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::buildMeta;
    use lance_ipc::Trigger;
    use lance_mkv::{MkvWriter, TrackSpec, VideoCodecId, VideoTrackSpec};
    use std::io::BufWriter;

    fn tracks() -> Vec<TrackSpec> {
        let seq = vec![0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1F, 0xAC, 0, 0, 0, 1, 0x68, 0xCE, 0x38, 0x80];
        vec![TrackSpec::Video(VideoTrackSpec { codec: VideoCodecId::H264, width: 640, height: 360, sequenceHeader: seq, name: "Tela".into(), fps: 30.0 })]
    }

    fn crashed(dir: &Path, frames: i64) -> PathBuf {
        let path = dir.join("Lance_teste.mkv");
        let file = File::create(&path).unwrap();
        let mut w = MkvWriter::new(BufWriter::new(file), tracks(), "Lance").unwrap();
        for i in 0..frames {
            w.writeFrame(0, i * 333_333, i % 30 == 0, &[0, 0, 0, 1, 0x65, 0x88, i as u8]).unwrap();
        }
        writeJournal(&path, &buildMeta("recording", Trigger::Hotkey, 0.0, &tracks(), &[])).unwrap();
        drop(w);
        path
    }

    #[test]
    fn crashedRecordingGetsDurationAndSidecar() {
        let dir = crate::util::testDir("recovery-crash");
        let path = crashed(&dir, 100);
        let results = recoverDir(&dir);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].1.as_ref().unwrap(), &Recovered::Repaired { seconds: 3.0 });
        assert!(!journalPath(&path).exists());
        let meta: ClipMeta = serde_json::from_slice(&std::fs::read(sidecarPath(&path)).unwrap()).unwrap();
        assert_eq!(meta.durationSeconds, 3.0);
        assert_eq!(meta.kind, "recording");
        assert_eq!(meta.trim.unwrap().outSeconds, 3.0);
        let f = File::open(&path).unwrap();
        let s = scan(&f).unwrap();
        assert_eq!(s.clusters, 3);
        let slot = s.durationSlot.unwrap();
        let bytes = readExact(&f, slot, 11).unwrap();
        assert_eq!(&bytes[..3], &[0x44, 0x89, 0x88]);
        assert_eq!(f64::from_be_bytes(bytes[3..].try_into().unwrap()), 30_000.0);
        drop(f);
        assert!(recoverDir(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn openRecordingIsLeftAlone() {
        let dir = crate::util::testDir("recovery-busy");
        let path = crashed(&dir, 40);
        let held = OpenOptions::new().read(true).write(true).open(&path).unwrap();
        assert_eq!(recover(&path).unwrap(), Recovered::Busy);
        assert!(journalPath(&path).exists() && !sidecarPath(&path).exists());
        drop(held);
        assert!(matches!(recover(&path).unwrap(), Recovered::Repaired { .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn recordingWithoutClustersIsDeleted() {
        let dir = crate::util::testDir("recovery-empty");
        let path = crashed(&dir, 0);
        assert_eq!(recover(&path).unwrap(), Recovered::Empty);
        assert!(!path.exists() && !journalPath(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn otherMkvFilesAreNotTouched() {
        let dir = crate::util::testDir("recovery-foreign");
        let foreign = dir.join("obs.mkv");
        std::fs::write(&foreign, b"not ours").unwrap();
        assert!(recoverDir(&dir).is_empty());
        assert_eq!(std::fs::read(&foreign).unwrap(), b"not ours");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
