use crate::i18n::Msg;
use crate::replay::ReplayBuffer;
use crossbeam_channel::{Sender, TrySendError};
use lance_mkv::{AudioTrackSpec, TrackSpec, VideoTrackSpec};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub const maxRecordingQueueBytes: u64 = 256 * 1024 * 1024;
const pendingAudioHns: i64 = 30_000_000;
const keptEpochIds: usize = 64;
const pushErrorWindow: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub struct Progress {
    count: u64,
    since: Instant,
}

impl Progress {
    pub fn new(count: u64, now: Instant) -> Self {
        Self { count, since: now }
    }

    pub fn idleFor(&mut self, count: u64, now: Instant) -> Duration {
        if count != self.count {
            self.count = count;
            self.since = now;
        }
        now.saturating_duration_since(self.since)
    }
}

#[derive(Clone)]
pub struct VideoInfo {
    pub generation: u64,
    pub spec: VideoTrackSpec,
    pub frameHns: i64,
}

#[derive(Clone)]
pub struct AudioInfo {
    pub generation: u64,
    pub specs: Vec<AudioTrackSpec>,
    pub ids: Vec<String>,
    pub offsets: Vec<i64>,
}

pub enum RecMsg {
    Packet { track: usize, ptsHns: i64, durationHns: i64, keyframe: bool, data: Vec<u8> },
    Split { tracks: Vec<TrackSpec>, ids: Vec<String> },
}

pub struct RecLink {
    pub tx: Sender<RecMsg>,
    pub queued: Arc<AtomicU64>,
    video: Option<VideoTrackSpec>,
    audio: Vec<AudioTrackSpec>,
    startPts: Option<i64>,
    pub stopAt: Option<i64>,
    pending: VecDeque<(usize, i64, i64, Vec<u8>)>,
    needKey: bool,
    pub dropped: u64,
    pub firstPts: Option<i64>,
    pub newestPts: i64,
    pub newestAudio: i64,
    pub splits: u32,
    warned: bool,
}

impl RecLink {
    pub fn new(tx: Sender<RecMsg>, queued: Arc<AtomicU64>, video: Option<VideoTrackSpec>, audio: Vec<AudioTrackSpec>) -> Self {
        Self { tx, queued, video, audio, startPts: None, stopAt: None, pending: VecDeque::new(), needKey: true, dropped: 0, firstPts: None, newestPts: i64::MIN, newestAudio: i64::MIN, splits: 0, warned: false }
    }

    pub fn started(&self) -> bool {
        self.startPts.is_some()
    }

    fn send(&mut self, msg: RecMsg, bytes: u64, isVideo: bool) -> bool {
        if self.queued.load(Ordering::Acquire) + bytes > maxRecordingQueueBytes {
            self.fail(isVideo);
            return false;
        }
        self.queued.fetch_add(bytes, Ordering::AcqRel);
        match self.tx.try_send(msg) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.queued.fetch_sub(bytes, Ordering::AcqRel);
                self.fail(isVideo);
                false
            }
        }
    }

    fn fail(&mut self, isVideo: bool) {
        self.dropped += 1;
        if isVideo {
            self.needKey = true;
        }
        if !self.warned {
            self.warned = true;
            log::warn!("gravação: disco lento, pacotes descartados até o próximo quadro-chave");
        }
    }

    fn video(&mut self, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) {
        if self.stopAt.is_some_and(|s| ptsHns > s) {
            return;
        }
        if self.needKey {
            if !keyframe {
                return;
            }
            self.needKey = false;
            self.warned = false;
        }
        if self.startPts.is_none() {
            self.startPts = Some(ptsHns);
            self.firstPts.get_or_insert(ptsHns);
            let pending: Vec<_> = self.pending.drain(..).filter(|p| p.1 >= ptsHns).collect();
            self.sendVideo(ptsHns, durationHns, keyframe, data);
            for (track, pts, dur, bytes) in pending {
                self.sendAudio(track, pts, dur, bytes);
            }
            return;
        }
        self.sendVideo(ptsHns, durationHns, keyframe, data);
    }

    fn sendVideo(&mut self, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) {
        if self.send(RecMsg::Packet { track: 0, ptsHns, durationHns, keyframe, data: data.to_vec() }, data.len() as u64, true) {
            self.newestPts = self.newestPts.max(ptsHns + durationHns);
        }
    }

    fn sendAudio(&mut self, track: usize, ptsHns: i64, durationHns: i64, data: Vec<u8>) {
        let len = data.len() as u64;
        if self.send(RecMsg::Packet { track: track + 1, ptsHns, durationHns, keyframe: true, data }, len, false) {
            self.newestAudio = self.newestAudio.max(ptsHns + durationHns);
        }
    }

    fn audio(&mut self, track: usize, ptsHns: i64, durationHns: i64, data: &[u8]) {
        if track >= self.audio.len() || self.stopAt.is_some_and(|s| ptsHns > s) {
            return;
        }
        match self.startPts {
            None => {
                self.pending.push_back((track, ptsHns, durationHns, data.to_vec()));
                while self.pending.front().is_some_and(|p| p.1 < ptsHns - pendingAudioHns) {
                    self.pending.pop_front();
                }
            }
            Some(s) if ptsHns >= s => self.sendAudio(track, ptsHns, durationHns, data.to_vec()),
            Some(_) => {}
        }
    }

    fn relayout(&mut self, video: Option<&VideoTrackSpec>, audio: Option<&[AudioTrackSpec]>, ids: &[String]) {
        let videoChanged = match (video, &self.video) {
            (Some(v), Some(old)) => !sameVideo(v, old),
            (Some(_), None) => true,
            _ => false,
        };
        let audioChanged = audio.is_some_and(|a| !sameAudio(a, &self.audio));
        if video.is_none() || videoChanged {
            self.needKey = true;
        }
        if !(videoChanged || audioChanged) {
            return;
        }
        if let Some(v) = video {
            self.video = Some(v.clone());
        }
        if let Some(a) = audio {
            self.audio = a.to_vec();
        }
        let Some(v) = self.video.clone() else { return };
        let mut tracks = vec![TrackSpec::Video(v)];
        tracks.extend(self.audio.iter().cloned().map(TrackSpec::Audio));
        let ids = ids.iter().take(self.audio.len()).cloned().collect();
        if self.tx.try_send(RecMsg::Split { tracks, ids }).is_err() {
            log::warn!("gravação: não foi possível dividir o arquivo (fila cheia)");
        }
        self.splits += 1;
        self.startPts = None;
        self.pending.clear();
        self.needKey = true;
    }
}

pub fn sameVideo(a: &VideoTrackSpec, b: &VideoTrackSpec) -> bool {
    a.codec == b.codec && a.width == b.width && a.height == b.height && (a.fps - b.fps).abs() < 1e-6 && a.sequenceHeader == b.sequenceHeader
}

pub fn sameAudio(a: &[AudioTrackSpec], b: &[AudioTrackSpec]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.codec == y.codec && x.sampleRate == y.sampleRate && x.channels == y.channels && x.codecPrivate == y.codecPrivate)
}

#[derive(Default)]
pub struct HubState {
    pub buffer: Option<ReplayBuffer<TrackSpec>>,
    epochKey: Option<(u64, u64)>,
    pub video: Option<VideoInfo>,
    pub audio: Option<AudioInfo>,
    pub recording: Option<RecLink>,
    newestVideo: i64,
    newestAudio: Vec<i64>,
    epochIds: VecDeque<(u32, Vec<String>)>,
    pushErrors: u64,
    lastPushError: Option<(Msg, Instant)>,
    pub videoPackets: u64,
    pub audioPackets: u64,
}

impl HubState {
    pub fn layout(&self) -> Option<(Vec<TrackSpec>, Vec<String>)> {
        let v = self.video.as_ref()?;
        let mut tracks = vec![TrackSpec::Video(v.spec.clone())];
        let mut ids = Vec::new();
        if let Some(a) = &self.audio {
            tracks.extend(a.specs.iter().cloned().map(TrackSpec::Audio));
            ids = a.ids.clone();
        }
        Some((tracks, ids))
    }

    fn ensureEpoch(&mut self) {
        let Some(v) = &self.video else { return };
        let key = (v.generation, self.audio.as_ref().map_or(0, |a| a.generation));
        if self.epochKey == Some(key) {
            return;
        }
        let Some((tracks, ids)) = self.layout() else { return };
        let Some(b) = self.buffer.as_mut() else {
            self.epochKey = None;
            return;
        };
        let id = b.startEpoch(tracks);
        log::info!("buffer: época {id} ({} faixa(s) de áudio)", ids.len());
        self.epochIds.push_back((id, ids));
        while self.epochIds.len() > keptEpochIds {
            self.epochIds.pop_front();
        }
        self.epochKey = Some(key);
    }

    pub fn idsFor(&self, epoch: u32) -> Vec<String> {
        self.epochIds.iter().rev().find(|(id, _)| *id == epoch).map(|(_, ids)| ids.clone()).unwrap_or_default()
    }

    pub fn setBuffer(&mut self, buffer: Option<ReplayBuffer<TrackSpec>>) -> Option<ReplayBuffer<TrackSpec>> {
        let old = std::mem::replace(&mut self.buffer, buffer);
        self.epochKey = None;
        self.ensureEpoch();
        old
    }

    pub fn setVideo(&mut self, info: Option<VideoInfo>) {
        self.video = info;
        self.newestVideo = i64::MIN;
        self.ensureEpoch();
        let ids = self.audio.as_ref().map(|a| a.ids.clone()).unwrap_or_default();
        if let Some(r) = self.recording.as_mut() {
            r.relayout(self.video.as_ref().map(|v| &v.spec), None, &ids);
        }
    }

    pub fn setAudio(&mut self, info: Option<AudioInfo>) {
        self.newestAudio = info.as_ref().map(|a| vec![i64::MIN; a.specs.len()]).unwrap_or_default();
        self.audio = info;
        self.ensureEpoch();
        if let (Some(r), Some(a)) = (self.recording.as_mut(), self.audio.as_ref()) {
            r.relayout(None, Some(&a.specs), &a.ids);
        }
    }

    pub fn attachRecording(&mut self, mut link: RecLink) {
        let ids = self.audio.as_ref().map(|a| a.ids.clone()).unwrap_or_default();
        link.relayout(self.video.as_ref().map(|v| &v.spec), self.audio.as_ref().map(|a| a.specs.as_slice()), &ids);
        self.recording = Some(link);
    }

    pub fn renameAudio(&mut self, names: &[String]) {
        if let Some(a) = self.audio.as_mut() {
            for (spec, name) in a.specs.iter_mut().zip(names) {
                spec.name = name.clone();
            }
        }
    }

    pub fn pushVideo(&mut self, generation: u64, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) {
        if self.video.as_ref().map(|v| v.generation) != Some(generation) {
            return;
        }
        self.videoPackets += 1;
        self.newestVideo = self.newestVideo.max(ptsHns + durationHns);
        if self.epochKey.is_some_and(|k| k.0 == generation) {
            if let Some(b) = self.buffer.as_mut() {
                if let Err(e) = b.push(0, ptsHns, durationHns, keyframe, data) {
                    self.pushFailed(format!("{e:#}"), "buffer.pushVideoFailed");
                }
            }
        }
        if let Some(r) = self.recording.as_mut() {
            r.video(ptsHns, durationHns, keyframe, data);
        }
    }

    pub fn pushAudio(&mut self, generation: u64, track: usize, ptsHns: i64, durationHns: i64, data: &[u8]) {
        let Some(a) = self.audio.as_ref() else { return };
        if a.generation != generation || track >= a.specs.len() {
            return;
        }
        let ptsHns = ptsHns - a.offsets.get(track).copied().unwrap_or(0);
        self.audioPackets += 1;
        if let Some(n) = self.newestAudio.get_mut(track) {
            *n = (*n).max(ptsHns + durationHns);
        }
        if self.epochKey.is_some_and(|k| k.1 == generation) {
            if let Some(b) = self.buffer.as_mut() {
                if let Err(e) = b.push(track as u16 + 1, ptsHns, durationHns, true, data) {
                    self.pushFailed(format!("{e:#}"), "buffer.pushAudioFailed");
                }
            }
        }
        if let Some(r) = self.recording.as_mut() {
            r.audio(track, ptsHns, durationHns, data);
        }
    }

    fn pushFailed(&mut self, error: String, code: &'static str) {
        self.pushErrors += 1;
        if self.pushErrors.is_power_of_two() {
            log::error!("buffer: falha ao guardar ({code}, {} vez(es)): {error}", self.pushErrors);
        }
        self.lastPushError = Some((Msg::new(code).arg(error), Instant::now()));
    }

    pub fn pushHealth(&self) -> Option<Msg> {
        self.lastPushError.as_ref().filter(|(_, t)| t.elapsed() < pushErrorWindow).map(|(m, _)| m.clone())
    }

    pub fn freshUntil(&self) -> Option<i64> {
        self.video.as_ref()?;
        if self.newestVideo == i64::MIN {
            return None;
        }
        Some(self.newestAudio.iter().copied().fold(self.newestVideo, i64::min))
    }

    pub fn newestVideo(&self) -> Option<i64> {
        (self.newestVideo != i64::MIN).then_some(self.newestVideo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn videoSpec(width: u32) -> VideoTrackSpec {
        VideoTrackSpec { codec: lance_mkv::VideoCodecId::Hevc, width, height: 720, sequenceHeader: vec![1, 2, 3], name: "Tela".into(), fps: 60.0 }
    }

    fn stateWith(width: u32) -> HubState {
        let mut h = HubState::default();
        h.setVideo(Some(VideoInfo { generation: 1, spec: videoSpec(width), frameHns: 166_667 }));
        h
    }

    #[test]
    fn attachingWithTheSameLayoutDoesNotSplit() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut h = stateWith(1280);
        h.attachRecording(RecLink::new(tx, Arc::new(AtomicU64::new(0)), Some(videoSpec(1280)), Vec::new()));
        assert!(rx.try_recv().is_err());
        h.pushVideo(1, 0, 166_667, true, &[1]);
        assert!(matches!(rx.try_recv(), Ok(RecMsg::Packet { track: 0, .. })));
    }

    #[test]
    fn layoutChangeBeforeAttachSplitsImmediately() {
        let (tx, rx) = crossbeam_channel::unbounded();
        let mut h = stateWith(1920);
        h.attachRecording(RecLink::new(tx, Arc::new(AtomicU64::new(0)), Some(videoSpec(1280)), Vec::new()));
        match rx.try_recv() {
            Ok(RecMsg::Split { tracks, .. }) => assert!(matches!(&tracks[0], TrackSpec::Video(v) if v.width == 1920)),
            _ => panic!("esperava Split"),
        }
        h.pushVideo(1, 0, 166_667, true, &[1]);
        assert!(matches!(rx.try_recv(), Ok(RecMsg::Packet { track: 0, .. })));
    }

    #[test]
    fn progressReportsIdleTime() {
        let t0 = Instant::now();
        let mut p = Progress::new(5, t0);
        assert_eq!(p.idleFor(5, t0 + Duration::from_secs(3)), Duration::from_secs(3));
        assert_eq!(p.idleFor(6, t0 + Duration::from_secs(4)), Duration::ZERO);
        assert_eq!(p.idleFor(6, t0 + Duration::from_secs(10)), Duration::from_secs(6));
        assert_eq!(p.idleFor(7, t0 + Duration::from_secs(11)), Duration::ZERO);
    }
}

#[derive(Default)]
pub struct Hub {
    pub state: Mutex<HubState>,
}

impl Hub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
}
