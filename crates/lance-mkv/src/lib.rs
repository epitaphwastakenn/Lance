pub mod codec;
pub mod ebml;

use anyhow::{Context, Result, bail};
use ebml::*;
use std::collections::VecDeque;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodecId { H264, Hevc, Av1 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodecId { Aac, Opus }

#[derive(Debug, Clone)]
pub struct VideoTrackSpec { pub codec: VideoCodecId, pub width: u32, pub height: u32, pub sequenceHeader: Vec<u8>, pub name: String, pub fps: f64 }

#[derive(Debug, Clone)]
pub struct AudioTrackSpec { pub codec: AudioCodecId, pub sampleRate: u32, pub channels: u16, pub codecPrivate: Vec<u8>, pub name: String, pub isDefault: bool }

#[derive(Debug, Clone)]
pub enum TrackSpec { Video(VideoTrackSpec), Audio(AudioTrackSpec) }

pub const defaultInterleaveWindowHns: i64 = 20_000_000;
pub const timestampScaleNs: u64 = 100_000;
pub const hnsPerTick: i64 = 1_000;
pub const maxClusterTicks: i64 = 30_000;
pub const maxClusterBytes: usize = 64 << 20;

const maxPooledBuffers: usize = 256;
const seekHeadReserve: usize = 128;
const durationReserve: usize = 11;
const muxingApp: &str = "Lance";

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrackKind { Video(VideoCodecId), Audio(AudioCodecId) }

struct TrackState {
    kind: TrackKind,
    uid: u64,
    frameDurationHns: i64,
    lastPtsHns: i64,
    lastDeltaHns: i64,
    packets: u64
}

struct Packet {
    ptsHns: i64,
    keyframe: bool,
    data: Vec<u8>
}

struct Cue {
    time: u64,
    track: u64,
    clusterPos: u64,
    relativePos: u64
}

pub struct MkvWriter<W: Write + Seek> {
    out: W,
    position: u64,
    segmentSizePos: u64,
    segmentDataStart: u64,
    seekHeadPos: u64,
    durationPos: u64,
    infoOffset: u64,
    tracksOffset: u64,
    tracks: Vec<TrackState>,
    queues: Vec<VecDeque<Packet>>,
    pools: Vec<Vec<Vec<u8>>>,
    latePackets: u64,
    windowHns: i64,
    maxPtsHns: i64,
    basePts: Option<i64>,
    videoTrack: Option<usize>,
    cluster: Vec<u8>,
    clusterOpen: bool,
    clusterHasBlocks: bool,
    clusterTime: i64,
    pendingCues: usize,
    cues: Vec<Cue>,
    header: Vec<u8>
}

impl MkvWriter<BufWriter<std::fs::File>> {
    pub fn create(path: &Path, tracks: Vec<TrackSpec>, title: &str) -> Result<Self> {
        let file = std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
        Self::new(BufWriter::with_capacity(256 << 10, file), tracks, title)
    }
}

fn uidSeed() -> u64 {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = nanos ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x >> 33;
    x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    x ^= x >> 33;
    x
}

fn trackEntry(spec: &TrackSpec, number: u64, uid: u64) -> Result<(Vec<u8>, TrackState)> {
    let mut e = Vec::with_capacity(256);
    putUint(&mut e, idTrackNumber, number);
    putUint(&mut e, idTrackUid, uid);
    let state = match spec {
        TrackSpec::Video(v) => {
            if v.width == 0 || v.height == 0 {
                bail!("video track {number} has zero size");
            }
            let (codecId, private) = match v.codec {
                VideoCodecId::H264 => ("V_MPEG4/ISO/AVC", codec::buildAvcC(&v.sequenceHeader)?),
                VideoCodecId::Hevc => ("V_MPEGH/ISO/HEVC", codec::buildHvcC(&v.sequenceHeader)?),
                VideoCodecId::Av1 => ("V_AV1", codec::buildAv1C(&v.sequenceHeader)?)
            };
            putUint(&mut e, idTrackType, 1);
            putUint(&mut e, idFlagEnabled, 1);
            putUint(&mut e, idFlagDefault, 1);
            putUint(&mut e, idFlagLacing, 0);
            let frameDurationHns = if v.fps > 0.0 { (10_000_000.0 / v.fps).round() as i64 } else { 0 };
            if v.fps > 0.0 {
                putUint(&mut e, idDefaultDuration, (1e9 / v.fps).round() as u64);
            }
            if !v.name.is_empty() {
                putString(&mut e, idName, &v.name);
            }
            putString(&mut e, idLanguage, "und");
            putString(&mut e, idCodecId, codecId);
            putBinary(&mut e, idCodecPrivate, &private);
            let mut video = Vec::with_capacity(16);
            putUint(&mut video, idPixelWidth, v.width as u64);
            putUint(&mut video, idPixelHeight, v.height as u64);
            putMaster(&mut e, idVideo, &video);
            TrackState { kind: TrackKind::Video(v.codec), uid, frameDurationHns, lastPtsHns: 0, lastDeltaHns: 0, packets: 0 }
        }
        TrackSpec::Audio(a) => {
            if a.sampleRate == 0 || a.channels == 0 {
                bail!("audio track {number} has invalid format");
            }
            putUint(&mut e, idTrackType, 2);
            putUint(&mut e, idFlagEnabled, 1);
            putUint(&mut e, idFlagDefault, a.isDefault as u64);
            putUint(&mut e, idFlagLacing, 0);
            if !a.name.is_empty() {
                putString(&mut e, idName, &a.name);
            }
            putString(&mut e, idLanguage, "und");
            let frameDurationHns = match a.codec {
                AudioCodecId::Aac => {
                    putString(&mut e, idCodecId, "A_AAC");
                    (1024 * 10_000_000 + a.sampleRate as i64 / 2) / a.sampleRate as i64
                }
                AudioCodecId::Opus => {
                    putString(&mut e, idCodecId, "A_OPUS");
                    let preSkip = codec::opusPreSkip(&a.codecPrivate).context("Opus codecPrivate must be a full OpusHead")?;
                    putUint(&mut e, idCodecDelay, preSkip as u64 * 1_000_000_000 / 48_000);
                    putUint(&mut e, idSeekPreRoll, 80_000_000);
                    0
                }
            };
            if !a.codecPrivate.is_empty() {
                putBinary(&mut e, idCodecPrivate, &a.codecPrivate);
            }
            let mut audio = Vec::with_capacity(16);
            putFloat(&mut audio, idSamplingFrequency, a.sampleRate as f64);
            putUint(&mut audio, idChannels, a.channels as u64);
            putMaster(&mut e, idAudio, &audio);
            TrackState { kind: TrackKind::Audio(a.codec), uid, frameDurationHns, lastPtsHns: 0, lastDeltaHns: 0, packets: 0 }
        }
    };
    let mut entry = Vec::with_capacity(e.len() + 8);
    putMaster(&mut entry, idTrackEntry, &e);
    Ok((entry, state))
}

fn seekHead(entries: &[(u32, u64)], total: usize) -> Vec<u8> {
    let mut content = Vec::with_capacity(total);
    for &(id, pos) in entries {
        let mut seek = Vec::with_capacity(24);
        let mut idBytes = Vec::with_capacity(4);
        putId(&mut idBytes, id);
        putBinary(&mut seek, idSeekId, &idBytes);
        putUint(&mut seek, idSeekPosition, pos);
        putMaster(&mut content, idSeek, &seek);
    }
    let mut out = Vec::with_capacity(total);
    putId(&mut out, idSeekHead);
    let sizeLen = if total.saturating_sub(4 + 1 + content.len()) == 1 { 2 } else { 1 };
    putVintFixed(&mut out, content.len() as u64, sizeLen);
    out.extend_from_slice(&content);
    assert!(out.len() <= total && total - out.len() != 1);
    if out.len() < total {
        let pad = total - out.len();
        putVoid(&mut out, pad);
    }
    out
}

fn formatTagDuration(hns: i64) -> String {
    let hns = hns.max(0);
    let secs = hns / 10_000_000;
    let nanos = (hns % 10_000_000) * 100;
    format!("{:02}:{:02}:{:02}.{:09}", secs / 3600, (secs / 60) % 60, secs % 60, nanos)
}

impl<W: Write + Seek> MkvWriter<W> {
    pub fn new(mut writer: W, tracks: Vec<TrackSpec>, title: &str) -> Result<Self> {
        if tracks.is_empty() {
            bail!("at least one track is required");
        }
        if tracks.len() > 126 {
            bail!("too many tracks");
        }
        let start = writer.stream_position()?;
        let seed = uidSeed();
        let mut states = Vec::with_capacity(tracks.len());
        let mut tracksContent = Vec::with_capacity(1024);
        let mut videoTrack = None;
        for (i, spec) in tracks.iter().enumerate() {
            let uid = (seed.wrapping_add((i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 8).max(1);
            let (entry, state) = trackEntry(spec, i as u64 + 1, uid)?;
            if videoTrack.is_none() && matches!(state.kind, TrackKind::Video(_)) {
                videoTrack = Some(i);
            }
            tracksContent.extend_from_slice(&entry);
            states.push(state);
        }
        let mut info = Vec::with_capacity(128);
        putUint(&mut info, idTimestampScale, timestampScaleNs);
        putVoid(&mut info, durationReserve);
        if !title.is_empty() {
            putString(&mut info, idTitle, title);
        }
        putString(&mut info, idMuxingApp, muxingApp);
        putString(&mut info, idWritingApp, muxingApp);

        let mut head = Vec::with_capacity(2048);
        let mut ebmlHeader = Vec::with_capacity(64);
        putUint(&mut ebmlHeader, idEbmlVersion, 1);
        putUint(&mut ebmlHeader, idEbmlReadVersion, 1);
        putUint(&mut ebmlHeader, idEbmlMaxIdLength, 4);
        putUint(&mut ebmlHeader, idEbmlMaxSizeLength, 8);
        putString(&mut ebmlHeader, idDocType, "matroska");
        putUint(&mut ebmlHeader, idDocTypeVersion, 4);
        putUint(&mut ebmlHeader, idDocTypeReadVersion, 2);
        putMaster(&mut head, idEbml, &ebmlHeader);
        putId(&mut head, idSegment);
        let segmentSizePos = start + head.len() as u64;
        head.extend_from_slice(&unknownSize);
        let segmentDataStart = start + head.len() as u64;
        let seekHeadPos = segmentDataStart;
        let infoOffset = seekHeadReserve as u64;
        let mut infoElement = Vec::with_capacity(info.len() + 12);
        putMaster(&mut infoElement, idInfo, &info);
        let infoHeaderLen = infoElement.len() - info.len();
        let durationPos = segmentDataStart + infoOffset + infoHeaderLen as u64 + uintElementLen(idTimestampScale, timestampScaleNs) as u64;
        let tracksOffset = infoOffset + infoElement.len() as u64;
        head.extend_from_slice(&seekHead(&[(idInfo, infoOffset), (idTracks, tracksOffset)], seekHeadReserve));
        head.extend_from_slice(&infoElement);
        putMaster(&mut head, idTracks, &tracksContent);
        writer.write_all(&head)?;
        writer.flush()?;
        let position = start + head.len() as u64;
        let n = states.len();
        Ok(Self {
            out: writer,
            position,
            segmentSizePos,
            segmentDataStart,
            seekHeadPos,
            durationPos,
            infoOffset,
            tracksOffset,
            tracks: states,
            queues: (0..n).map(|_| VecDeque::with_capacity(256)).collect(),
            pools: (0..n).map(|_| Vec::with_capacity(64)).collect(),
            latePackets: 0,
            windowHns: defaultInterleaveWindowHns,
            maxPtsHns: i64::MIN,
            basePts: None,
            videoTrack,
            cluster: Vec::with_capacity(4 << 20),
            clusterOpen: false,
            clusterHasBlocks: false,
            clusterTime: 0,
            pendingCues: 0,
            cues: Vec::with_capacity(1024),
            header: Vec::with_capacity(16)
        })
    }

    pub fn setInterleaveWindowHns(&mut self, windowHns: i64) {
        self.windowHns = windowHns.max(0);
    }

    pub fn trackCount(&self) -> usize {
        self.tracks.len()
    }

    pub fn writeFrame(&mut self, track: usize, ptsHns: i64, keyframe: bool, data: &[u8]) -> Result<()> {
        let Some(state) = self.tracks.get(track) else { bail!("track {track} does not exist") };
        let kind = state.kind;
        if data.is_empty() {
            return Ok(());
        }
        let mut buf = self.pools[track].pop().unwrap_or_default();
        buf.clear();
        match kind {
            TrackKind::Video(VideoCodecId::H264 | VideoCodecId::Hevc) => codec::annexBToLengthPrefixed(data, &mut buf),
            TrackKind::Video(VideoCodecId::Av1) => codec::av1ToBlock(data, &mut buf),
            TrackKind::Audio(_) => buf.extend_from_slice(data)
        }
        let isAudio = matches!(kind, TrackKind::Audio(_));
        let queue = &mut self.queues[track];
        let ptsHns = match queue.back() {
            Some(last) if ptsHns < last.ptsHns => last.ptsHns,
            _ => ptsHns
        };
        queue.push_back(Packet { ptsHns, keyframe: keyframe || isAudio, data: buf });
        if ptsHns > self.maxPtsHns {
            self.maxPtsHns = ptsHns;
        }
        self.drain(false)
    }

    fn drain(&mut self, force: bool) -> Result<()> {
        loop {
            let mut best: Option<(usize, i64)> = None;
            let mut allReady = true;
            for (i, q) in self.queues.iter().enumerate() {
                match q.front() {
                    Some(p) => {
                        if best.is_none_or(|(_, pts)| p.ptsHns < pts) {
                            best = Some((i, p.ptsHns));
                        }
                    }
                    None => allReady = false
                }
            }
            let Some((track, pts)) = best else { return Ok(()) };
            if !(force || allReady || self.maxPtsHns - pts > self.windowHns) {
                return Ok(());
            }
            let packet = self.queues[track].pop_front().unwrap();
            let res = self.emit(track, &packet);
            let pool = &mut self.pools[track];
            if pool.len() < maxPooledBuffers {
                pool.push(packet.data);
            }
            res?;
        }
    }

    fn emit(&mut self, track: usize, packet: &Packet) -> Result<()> {
        let base = *self.basePts.get_or_insert(packet.ptsHns);
        let relHns = packet.ptsHns - base;
        let ticks = (relHns + hnsPerTick / 2).div_euclid(hnsPerTick);
        let isVideoKey = packet.keyframe && self.videoTrack == Some(track);
        let needNew = !self.clusterOpen
            || (isVideoKey && self.clusterHasBlocks)
            || ticks - self.clusterTime >= maxClusterTicks
            || ticks - self.clusterTime > i16::MAX as i64
            || self.cluster.len() >= maxClusterBytes;
        if needNew {
            self.closeCluster()?;
            self.openCluster(ticks.max(0));
        }
        if ticks < self.clusterTime {
            self.latePackets += 1;
        }
        let rel = (ticks - self.clusterTime).clamp(i16::MIN as i64, i16::MAX as i64) as i16;
        let number = track as u64 + 1;
        if isVideoKey || (self.videoTrack.is_none() && !self.clusterHasBlocks) {
            self.cues.push(Cue { time: (self.clusterTime + rel as i64).max(0) as u64, track: number, clusterPos: 0, relativePos: self.cluster.len() as u64 });
        }
        let payloadLen = 1 + 2 + 1 + packet.data.len() as u64;
        self.cluster.push(idSimpleBlock as u8);
        putVint(&mut self.cluster, payloadLen);
        putVintFixed(&mut self.cluster, number, 1);
        self.cluster.extend_from_slice(&rel.to_be_bytes());
        self.cluster.push(if packet.keyframe { 0x80 } else { 0 });
        self.cluster.extend_from_slice(&packet.data);
        self.clusterHasBlocks = true;
        let state = &mut self.tracks[track];
        if state.packets > 0 {
            state.lastDeltaHns = relHns - state.lastPtsHns;
        }
        state.lastPtsHns = relHns;
        state.packets += 1;
        Ok(())
    }

    fn openCluster(&mut self, time: i64) {
        self.cluster.clear();
        putUint(&mut self.cluster, idTimestamp, time as u64);
        self.clusterTime = time;
        self.clusterOpen = true;
        self.clusterHasBlocks = false;
    }

    fn closeCluster(&mut self) -> Result<()> {
        if !self.clusterOpen {
            return Ok(());
        }
        self.clusterOpen = false;
        if !self.clusterHasBlocks {
            return Ok(());
        }
        let clusterPos = self.position - self.segmentDataStart;
        self.header.clear();
        putId(&mut self.header, idCluster);
        putVint(&mut self.header, self.cluster.len() as u64);
        self.out.write_all(&self.header)?;
        self.out.write_all(&self.cluster)?;
        self.out.flush()?;
        self.position += (self.header.len() + self.cluster.len()) as u64;
        for cue in &mut self.cues[self.pendingCues..] {
            cue.clusterPos = clusterPos;
        }
        self.pendingCues = self.cues.len();
        if self.cluster.capacity() > maxClusterBytes * 2 {
            self.cluster = Vec::with_capacity(4 << 20);
        }
        Ok(())
    }

    fn trackEndHns(&self, state: &TrackState) -> i64 {
        if state.packets == 0 {
            return 0;
        }
        let duration = if state.frameDurationHns > 0 { state.frameDurationHns } else { state.lastDeltaHns.max(0) };
        state.lastPtsHns + duration
    }

    pub fn durationHns(&self) -> i64 {
        self.tracks.iter().map(|t| self.trackEndHns(t)).max().unwrap_or(0).max(0)
    }

    pub fn finish(mut self) -> Result<W> {
        self.drain(true)?;
        self.closeCluster()?;
        if self.latePackets > 0 {
            log::warn!("mkv: {} packets arrived later than the interleave window and were written out of order", self.latePackets);
        }
        let mut tail = Vec::with_capacity(64 * self.cues.len() + 512);
        let mut seekEntries = vec![(idInfo, self.infoOffset), (idTracks, self.tracksOffset)];
        if !self.cues.is_empty() {
            seekEntries.push((idCues, self.position - self.segmentDataStart));
            let mut cues = Vec::with_capacity(32 * self.cues.len());
            let mut point = Vec::with_capacity(32);
            let mut positions = Vec::with_capacity(24);
            for cue in &self.cues {
                positions.clear();
                putUint(&mut positions, idCueTrack, cue.track);
                putUint(&mut positions, idCueClusterPosition, cue.clusterPos);
                putUint(&mut positions, idCueRelativePosition, cue.relativePos);
                point.clear();
                putUint(&mut point, idCueTime, cue.time);
                putMaster(&mut point, idCueTrackPositions, &positions);
                putMaster(&mut cues, idCuePoint, &point);
            }
            putMaster(&mut tail, idCues, &cues);
        }
        seekEntries.push((idTags, self.position + tail.len() as u64 - self.segmentDataStart));
        let mut tags = Vec::with_capacity(128 * self.tracks.len());
        for state in &self.tracks {
            let mut targets = Vec::with_capacity(16);
            putUint(&mut targets, idTagTrackUid, state.uid);
            let mut simple = Vec::with_capacity(48);
            putString(&mut simple, idTagName, "DURATION");
            putString(&mut simple, idTagString, &formatTagDuration(self.trackEndHns(state)));
            let mut tag = Vec::with_capacity(96);
            putMaster(&mut tag, idTargets, &targets);
            putMaster(&mut tag, idSimpleTag, &simple);
            putMaster(&mut tags, idTag, &tag);
        }
        putMaster(&mut tail, idTags, &tags);
        self.out.write_all(&tail)?;
        self.position += tail.len() as u64;
        let end = self.position;

        let mut patch = Vec::with_capacity(16);
        putVintFixed(&mut patch, end - self.segmentDataStart, 8);
        self.out.seek(SeekFrom::Start(self.segmentSizePos))?;
        self.out.write_all(&patch)?;
        self.out.seek(SeekFrom::Start(self.seekHeadPos))?;
        self.out.write_all(&seekHead(&seekEntries, seekHeadReserve))?;
        patch.clear();
        putFloat(&mut patch, idDuration, self.durationHns() as f64 / hnsPerTick as f64);
        debug_assert_eq!(patch.len(), durationReserve);
        self.out.seek(SeekFrom::Start(self.durationPos))?;
        self.out.write_all(&patch)?;
        self.out.seek(SeekFrom::Start(end))?;
        self.out.flush()?;
        Ok(self.out)
    }
}

fn uintElementLen(id: u32, value: u64) -> usize {
    idLen(id) + 1 + uintLen(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn aacTrack(name: &str) -> TrackSpec {
        TrackSpec::Audio(AudioTrackSpec { codec: AudioCodecId::Aac, sampleRate: 48_000, channels: 2, codecPrivate: vec![0x11, 0x90], name: name.into(), isDefault: true })
    }

    fn readVint(data: &[u8], pos: &mut usize) -> u64 {
        let first = data[*pos];
        let len = first.leading_zeros() as usize + 1;
        let mut v = (first as u64) & ((1u64 << (8 - len)) - 1);
        for i in 1..len {
            v = (v << 8) | data[*pos + i] as u64;
        }
        *pos += len;
        v
    }

    #[test]
    fn audioOnlyInterleavesAndPatches() {
        let mut w = MkvWriter::new(Cursor::new(Vec::new()), vec![aacTrack("A"), aacTrack("B")], "t").unwrap();
        let frame = [0x21u8; 10];
        for i in 0..200i64 {
            w.writeFrame(1, i * 213_333, true, &frame).unwrap();
        }
        for i in 0..200i64 {
            w.writeFrame(0, i * 213_333, true, &frame).unwrap();
        }
        let data = w.finish().unwrap().into_inner();
        assert_eq!(&data[..4], &[0x1A, 0x45, 0xDF, 0xA3]);
        let mut pos = 4;
        let ebmlLen = readVint(&data, &mut pos) as usize;
        pos += ebmlLen;
        assert_eq!(&data[pos..pos + 4], &[0x18, 0x53, 0x80, 0x67]);
        pos += 4;
        let segLen = readVint(&data, &mut pos) as usize;
        assert_eq!(pos + segLen, data.len());
        assert_eq!(&data[pos..pos + 4], &[0x11, 0x4D, 0x9B, 0x74]);
        let mut p = pos + 4;
        let seekLen = readVint(&data, &mut p) as usize;
        let seekEnd = p + seekLen;
        let mut found = 0;
        while p < seekEnd {
            assert_eq!(&data[p..p + 2], &[0x4D, 0xBB]);
            p += 2;
            let l = readVint(&data, &mut p) as usize;
            let entry = &data[p..p + l];
            let idL = entry[2] as usize & 0x7F;
            let id = &entry[3..3 + idL];
            let posLen = entry[3 + idL + 2] as usize & 0x7F;
            let mut off = 0u64;
            for b in &entry[3 + idL + 3..3 + idL + 3 + posLen] {
                off = (off << 8) | *b as u64;
            }
            assert_eq!(&data[pos + off as usize..pos + off as usize + id.len()], id);
            found += 1;
            p += l;
        }
        assert_eq!(found, 4);
        assert_eq!(data[seekEnd], 0xEC);
    }

    fn readId(data: &[u8], pos: &mut usize) -> u32 {
        let len = data[*pos].leading_zeros() as usize + 1;
        let id = data[*pos..*pos + len].iter().fold(0u32, |a, b| (a << 8) | *b as u32);
        *pos += len;
        id
    }

    fn blockTimes(data: &[u8]) -> (u64, Vec<i64>) {
        let mut pos = 4;
        let ebmlLen = readVint(data, &mut pos) as usize;
        pos += ebmlLen + 4;
        readVint(data, &mut pos);
        let mut scale = 0;
        let mut times = Vec::new();
        while pos < data.len() {
            let id = readId(data, &mut pos);
            let len = readVint(data, &mut pos) as usize;
            let end = pos + len;
            if id == idInfo || id == idCluster {
                let mut p = pos;
                let mut clusterTime = 0i64;
                while p < end {
                    let child = readId(data, &mut p);
                    let l = readVint(data, &mut p) as usize;
                    let value = data[p..p + l].iter().fold(0u64, |a, b| (a << 8) | *b as u64);
                    if child == idTimestampScale {
                        scale = value;
                    } else if child == idTimestamp {
                        clusterTime = value as i64;
                    } else if child == idSimpleBlock {
                        times.push(clusterTime + i16::from_be_bytes([data[p + 1], data[p + 2]]) as i64);
                    }
                    p += l;
                }
            }
            pos = end;
        }
        (scale, times)
    }

    #[test]
    fn thirtyFpsTimesAreEven() {
        let mut w = MkvWriter::new(Cursor::new(Vec::new()), vec![aacTrack("A")], "t").unwrap();
        let start = 123_456_789i64;
        for k in 0..300i64 {
            w.writeFrame(0, start + k * 10_000_000 / 30, true, &[0x21u8; 4]).unwrap();
        }
        let data = w.finish().unwrap().into_inner();
        let (scale, times) = blockTimes(&data);
        assert_eq!(scale, timestampScaleNs);
        assert_eq!(times.len(), 300);
        for (k, t) in times.iter().enumerate() {
            let exactHns = k as i64 * 10_000_000 / 30;
            assert!((t * hnsPerTick - exactHns).abs() <= hnsPerTick / 2, "frame {k} at {t}");
        }
        for shiftMs in 0..34i64 {
            let shift = shiftMs * 10;
            let frames: Vec<i64> = times.iter().map(|t| ((t - shift) * hnsPerTick * 30 + 5_000_000).div_euclid(10_000_000)).collect();
            assert!(frames.windows(2).all(|p| p[1] > p[0]), "1/30 s ticks collide at a {shiftMs} ms shift");
        }
    }

    #[test]
    fn tagDurationFormat() {
        assert_eq!(formatTagDuration(40_166_667), "00:00:04.016666700");
        assert_eq!(formatTagDuration(36_000_000_000 + 610_000_000), "01:01:01.000000000");
    }
}
