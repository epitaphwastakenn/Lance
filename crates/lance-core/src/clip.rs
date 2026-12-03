use crate::replay::SnapshotPlan;
use anyhow::{Context, Result, bail};
use lance_ipc::{ClipMeta, ClipMix, ClipTrack, ClipTrim, ClipVideo, Trigger, sidecarVersion};
use lance_mkv::{MkvWriter, TrackSpec, VideoCodecId};
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

pub const title: &str = "Lance";

pub fn reserveName(dir: &Path, stamp: &str) -> Result<(PathBuf, File)> {
    reserveStem(dir, &format!("Lance_{stamp}"))
}

pub fn partStem(main: &Path, part: usize) -> String {
    format!("{}_parte{part}", main.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
}

pub fn reserveStem(dir: &Path, stem: &str) -> Result<(PathBuf, File)> {
    std::fs::create_dir_all(dir).with_context(|| format!("criando {}", dir.display()))?;
    for n in 1..1000 {
        let name = if n == 1 { format!("{stem}.mkv") } else { format!("{stem}-{n}.mkv") };
        let path = dir.join(name);
        match OpenOptions::new().read(true).write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("criando {}", path.display())),
        }
    }
    bail!("nomes de arquivo esgotados em {}", dir.display())
}

pub fn sidecarPath(mkv: &Path) -> PathBuf {
    let stem = mkv.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    mkv.with_file_name(format!("{stem}.lance.json"))
}

pub fn codecName(codec: VideoCodecId) -> &'static str {
    match codec {
        VideoCodecId::H264 => "h264",
        VideoCodecId::Hevc => "hevc",
        VideoCodecId::Av1 => "av1",
    }
}

pub fn buildMeta(kind: &str, trigger: Trigger, durationSeconds: f64, tracks: &[TrackSpec], ids: &[String]) -> ClipMeta {
    let mut video = ClipVideo::default();
    let mut clipTracks = Vec::new();
    let mut mix = Vec::new();
    let mut audioIndex = 0u32;
    for t in tracks {
        match t {
            TrackSpec::Video(v) => video = ClipVideo { codec: codecName(v.codec).into(), width: v.width, height: v.height, fps: v.fps },
            TrackSpec::Audio(a) => {
                let id = ids.get(audioIndex as usize).cloned().unwrap_or_else(|| format!("faixa{}", audioIndex + 1));
                clipTracks.push(ClipTrack { index: audioIndex, id: id.clone(), name: a.name.clone() });
                mix.push(ClipMix { trackId: id, volumeDb: 0.0, muted: false });
                audioIndex += 1;
            }
        }
    }
    let durationSeconds = (durationSeconds * 1000.0).round() / 1000.0;
    ClipMeta {
        version: sidecarVersion,
        createdAt: crate::util::isoNow(),
        kind: kind.into(),
        durationSeconds,
        trigger,
        video,
        tracks: clipTracks,
        trim: Some(ClipTrim { inSeconds: 0.0, outSeconds: durationSeconds }),
        mix,
    }
}

pub fn writeSidecar(mkv: &Path, meta: &ClipMeta) -> Result<PathBuf> {
    let path = sidecarPath(mkv);
    let tmp = path.with_extension(format!("json.tmp{}", std::process::id()));
    {
        let mut f = File::create(&tmp).with_context(|| format!("criando {}", tmp.display()))?;
        f.write_all(serde_json::to_string_pretty(meta)?.as_bytes())?;
        f.write_all(b"\n")?;
    }
    std::fs::rename(&tmp, &path).with_context(|| format!("renomeando {}", path.display()))?;
    Ok(path)
}

pub fn withNames(tracks: &[TrackSpec], names: &[Option<String>]) -> Vec<TrackSpec> {
    let mut audio = 0usize;
    tracks
        .iter()
        .map(|t| match t {
            TrackSpec::Video(v) => TrackSpec::Video(v.clone()),
            TrackSpec::Audio(a) => {
                let mut a = a.clone();
                if let Some(Some(n)) = names.get(audio) {
                    a.name = n.clone();
                }
                a.isDefault = audio == 0;
                audio += 1;
                TrackSpec::Audio(a)
            }
        })
        .collect()
}

pub struct Written {
    pub packets: usize,
    pub bytes: u64,
    pub durationHns: i64,
}

pub fn writePlan(plan: &SnapshotPlan<TrackSpec>, tracks: Vec<TrackSpec>, file: File) -> Result<Written> {
    let streams = tracks.len();
    let mut writer = MkvWriter::new(BufWriter::with_capacity(1 << 20, file), tracks, title)?;
    let mut reader = plan.reader();
    let mut buf = Vec::new();
    let mut packets = 0usize;
    let mut bytes = 0u64;
    let mut first = i64::MAX;
    let mut last = i64::MIN;
    while let Some(m) = reader.next(&mut buf) {
        let m = m?;
        if m.stream as usize >= streams {
            continue;
        }
        writer.writeFrame(m.stream as usize, m.ptsHns, m.keyframe, &buf)?;
        packets += 1;
        bytes += buf.len() as u64;
        first = first.min(m.ptsHns);
        last = last.max(m.ptsHns + m.durationHns);
    }
    let mut out = writer.finish()?;
    out.flush()?;
    drop(out);
    let durationHns = if packets > 0 { last - first } else { 0 };
    Ok(Written { packets, bytes, durationHns })
}
