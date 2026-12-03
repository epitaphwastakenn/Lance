use crate::clip::{buildMeta, reserveName, title, writeSidecar};
use crate::recovery::{journalPath, writeJournal};
use crate::hub::RecMsg;
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender, bounded};
use lance_ipc::{ClipSaved, Trigger};
use lance_mkv::{MkvWriter, TrackSpec};
use parking_lot::Mutex;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

pub const channelSlots: usize = 8192;

pub const noVideo: &str = "A gravação não capturou vídeo";

pub type SegmentSink = Box<dyn Fn(ClipSaved) + Send>;

pub struct Finished {
    pub saved: ClipSaved,
    pub fresh: bool,
}

struct Segment {
    path: PathBuf,
    writer: Option<MkvWriter<BufWriter<File>>>,
    tracks: Vec<TrackSpec>,
    ids: Vec<String>,
    first: i64,
    last: i64,
    packets: u64,
}

impl Segment {
    fn open(path: PathBuf, file: File, tracks: Vec<TrackSpec>, ids: Vec<String>, trigger: Trigger) -> Result<Self> {
        let writer = MkvWriter::new(BufWriter::with_capacity(1 << 20, file), tracks.clone(), title)?;
        if let Err(e) = writeJournal(&path, &buildMeta("recording", trigger, 0.0, &tracks, &ids)) {
            log::warn!("gravação: não foi possível criar o arquivo de recuperação: {e:#}");
        }
        log::info!("gravação: arquivo {}", path.display());
        Ok(Self { path, writer: Some(writer), tracks, ids, first: i64::MAX, last: i64::MIN, packets: 0 })
    }

    fn write(&mut self, track: usize, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) -> Result<()> {
        let Some(w) = self.writer.as_mut() else { return Ok(()) };
        if track >= self.tracks.len() {
            return Ok(());
        }
        w.writeFrame(track, ptsHns, keyframe, data)?;
        self.packets += 1;
        self.first = self.first.min(ptsHns);
        self.last = self.last.max(ptsHns + durationHns);
        Ok(())
    }

    fn discard(&mut self) {
        drop(self.writer.take());
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(journalPath(&self.path));
        log::info!("gravação: segmento vazio descartado ({})", self.path.display());
    }

    fn finish(mut self, trigger: Trigger) -> Result<Option<ClipSaved>, String> {
        if self.packets == 0 {
            self.discard();
            return Ok(None);
        }
        let writer = self.writer.take().ok_or_else(|| "A gravação falhou".to_string())?;
        let mut out = writer.finish().map_err(|e| format!("Não foi possível finalizar a gravação: {e:#}"))?;
        out.flush().map_err(|e| format!("Não foi possível finalizar a gravação: {e}"))?;
        drop(out);
        let seconds = (self.last - self.first) as f64 / 1e7;
        let meta = buildMeta("recording", trigger, seconds, &self.tracks, &self.ids);
        let sidecar = writeSidecar(&self.path, &meta).map_err(|e| format!("Não foi possível salvar os dados da gravação: {e:#}"))?;
        let _ = std::fs::remove_file(journalPath(&self.path));
        log::info!("gravação salva: {} ({:.1} s, {} pacotes)", self.path.display(), seconds, self.packets);
        Ok(Some(ClipSaved { path: self.path.to_string_lossy().into_owned(), sidecarPath: sidecar.to_string_lossy().into_owned(), seconds: meta.durationSeconds, trigger }))
    }
}

pub struct Recorder {
    pub tx: Sender<RecMsg>,
    pub queued: Arc<AtomicU64>,
    pub path: Arc<Mutex<PathBuf>>,
    pub error: Arc<Mutex<Option<String>>>,
    pub trigger: Trigger,
    thread: Option<JoinHandle<Result<Finished, String>>>,
}

struct Loop {
    rx: Receiver<RecMsg>,
    queued: Arc<AtomicU64>,
    dir: PathBuf,
    trigger: Trigger,
    path: Arc<Mutex<PathBuf>>,
    error: Arc<Mutex<Option<String>>>,
    onSegment: SegmentSink,
}

impl Loop {
    fn run(self, mut segment: Segment) -> Result<Finished, String> {
        let mut failed = false;
        let mut lastSaved: Option<ClipSaved> = None;
        while let Ok(msg) = self.rx.recv() {
            match msg {
                RecMsg::Packet { track, ptsHns, durationHns, keyframe, data } => {
                    self.queued.fetch_sub(data.len() as u64, Ordering::AcqRel);
                    if failed {
                        continue;
                    }
                    if let Err(e) = segment.write(track, ptsHns, durationHns, keyframe, &data) {
                        failed = true;
                        let message = format!("Falha ao gravar {}: {e:#}", segment.path.display());
                        log::error!("{message}");
                        *self.error.lock() = Some(message);
                    }
                }
                RecMsg::Split { tracks, ids } => {
                    let stamp = crate::util::localTime().fileStamp();
                    let next = reserveName(&self.dir, &stamp).and_then(|(p, f)| Segment::open(p.clone(), f, tracks, ids, self.trigger).inspect_err(|_| {
                        let _ = std::fs::remove_file(&p);
                    }));
                    match next {
                        Ok(n) => {
                            let old = std::mem::replace(&mut segment, n);
                            *self.path.lock() = segment.path.clone();
                            failed = false;
                            match old.finish(self.trigger) {
                                Ok(Some(saved)) => {
                                    lastSaved = Some(saved.clone());
                                    (self.onSegment)(saved);
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    log::error!("{e}");
                                    *self.error.lock() = Some(e);
                                }
                            }
                        }
                        Err(e) => log::error!("gravação: não foi possível abrir o próximo arquivo: {e:#}"),
                    }
                }
            }
        }
        match (segment.finish(self.trigger)?, lastSaved) {
            (Some(saved), _) => Ok(Finished { saved, fresh: true }),
            (None, Some(saved)) => Ok(Finished { saved, fresh: false }),
            (None, None) => Err(noVideo.into()),
        }
    }
}

impl Recorder {
    pub fn start(dir: &Path, tracks: Vec<TrackSpec>, ids: Vec<String>, trigger: Trigger, onSegment: SegmentSink) -> Result<Self> {
        let stamp = crate::util::localTime().fileStamp();
        let (path, file) = reserveName(dir, &stamp)?;
        let segment = match Segment::open(path.clone(), file, tracks, ids, trigger) {
            Ok(s) => s,
            Err(e) => {
                let _ = std::fs::remove_file(&path);
                return Err(e);
            }
        };
        let (tx, rx) = bounded(channelSlots);
        let queued = Arc::new(AtomicU64::new(0));
        let shared = Arc::new(Mutex::new(path));
        let error = Arc::new(Mutex::new(None));
        let l = Loop { rx, queued: queued.clone(), dir: dir.to_path_buf(), trigger, path: shared.clone(), error: error.clone(), onSegment };
        let thread = std::thread::Builder::new().name("lance-recorder".into()).spawn(move || l.run(segment))?;
        Ok(Self { tx, queued, path: shared, error, trigger, thread: Some(thread) })
    }

    pub fn finish(mut self) -> Result<Finished, String> {
        let Recorder { tx, thread, .. } = &mut self;
        drop(std::mem::replace(tx, bounded(1).0));
        match thread.take().map(|t| t.join()) {
            Some(Ok(r)) => r,
            _ => Err("A gravação terminou com erro interno".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lance_mkv::{AudioCodecId, AudioTrackSpec, VideoCodecId, VideoTrackSpec};
    use std::sync::atomic::AtomicUsize;

    fn tracks() -> Vec<TrackSpec> {
        let seq = vec![0, 0, 0, 1, 0x67, 0x42, 0x00, 0x1F, 0xAC, 0, 0, 0, 1, 0x68, 0xCE, 0x38, 0x80];
        let video = TrackSpec::Video(VideoTrackSpec { codec: VideoCodecId::H264, width: 640, height: 360, sequenceHeader: seq, name: "Tela".into(), fps: 30.0 });
        let audio = TrackSpec::Audio(AudioTrackSpec { codec: AudioCodecId::Aac, sampleRate: 48_000, channels: 2, codecPrivate: vec![0x11, 0x90], name: "Jogo".into(), isDefault: true });
        vec![video, audio]
    }

    fn start(dir: &Path) -> (Recorder, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        let r = Recorder::start(dir, tracks(), vec!["game".into()], Trigger::Ui, Box::new(move |_| {
            c.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
        (r, count)
    }

    fn frames(r: &Recorder, from: i64, count: i64) {
        for i in from..from + count {
            let data = vec![0, 0, 0, 1, 0x65, 0x88, (i & 0xFF) as u8];
            r.tx.send(RecMsg::Packet { track: 0, ptsHns: i * 333_333, durationHns: 333_333, keyframe: i == from, data }).unwrap();
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn emptySplitIsDiscardedSilently() {
        let dir = crate::util::testDir("rec-empty-split");
        let (r, count) = start(&dir);
        r.tx.send(RecMsg::Split { tracks: tracks(), ids: vec!["game".into()] }).unwrap();
        frames(&r, 0, 10);
        let done = r.finish().unwrap();
        assert!(done.fresh);
        assert_eq!(count.load(Ordering::SeqCst), 0);
        let left = files(&dir);
        assert_eq!(left.len(), 2, "{left:?}");
        assert!(left.iter().any(|f| f.ends_with(".mkv")) && left.iter().any(|f| f.ends_with(".lance.json")), "{left:?}");
        assert!(Path::new(&done.saved.path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stopWithoutVideoIsAnError() {
        let dir = crate::util::testDir("rec-empty-stop");
        let (r, count) = start(&dir);
        assert_eq!(r.finish().err().as_deref(), Some(noVideo));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        assert!(files(&dir).is_empty(), "{:?}", files(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn emptyLastSegmentReturnsTheSavedOne() {
        let dir = crate::util::testDir("rec-empty-last");
        let (r, count) = start(&dir);
        frames(&r, 0, 10);
        r.tx.send(RecMsg::Split { tracks: tracks(), ids: vec!["game".into()] }).unwrap();
        let done = r.finish().unwrap();
        assert!(!done.fresh);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(Path::new(&done.saved.path).exists());
        assert_eq!(files(&dir).len(), 2, "{:?}", files(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
