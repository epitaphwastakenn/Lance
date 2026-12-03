use anyhow::{Context, Result, anyhow, bail};
use lance_ipc::BufferStorage;
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use parking_lot::{Condvar, Mutex};
use windows::Win32::System::Memory::{MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree};

pub const defaultChunkBytes: usize = 64 * 1024 * 1024;
const chunkPrefix: &str = "lance-";
const chunkSuffix: &str = ".chunk";
const reorderMarginHns: i64 = 10 * 10_000_000;
pub const maxInFlightBytes: u64 = 256 * 1024 * 1024;
const poolSlots: usize = 64;
const poolMaxCapacity: usize = 4 * 1024 * 1024;
const flushTimeout: Duration = Duration::from_secs(30);
const chunkRetry: Duration = Duration::from_secs(1);
const errorLogEvery: Duration = Duration::from_secs(30);
const healthWindow: Duration = Duration::from_secs(10);
const minPartHns: i64 = 10_000_000;

static instanceCounter: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Video,
    Audio(usize),
}

impl StreamKind {
    pub fn fromStream(stream: u16) -> Self {
        if stream == 0 { Self::Video } else { Self::Audio(stream as usize - 1) }
    }

    pub fn stream(self) -> u16 {
        match self {
            Self::Video => 0,
            Self::Audio(k) => k as u16 + 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketMeta {
    pub stream: u16,
    pub ptsHns: i64,
    pub durationHns: i64,
    pub keyframe: bool,
    pub epoch: u32,
}

#[derive(Clone, Copy)]
struct Entry {
    ptsHns: i64,
    offset: u32,
    size: u32,
    chunkSeq: u32,
    epoch: u32,
    durationHns: u32,
    stream: u16,
    keyframe: bool,
}

impl Entry {
    fn meta(&self) -> PacketMeta {
        PacketMeta { stream: self.stream, ptsHns: self.ptsHns, durationHns: self.durationHns as i64, keyframe: self.keyframe, epoch: self.epoch }
    }

    fn isVideoKey(&self) -> bool {
        self.stream == 0 && self.keyframe
    }
}

#[derive(Default)]
struct FlushSignal {
    lock: Mutex<()>,
    cv: Condvar,
}

struct DiskShared {
    path: PathBuf,
    flushed: AtomicU64,
    failed: AtomicBool,
    dead: AtomicBool,
    file: Mutex<Option<File>>,
}

enum Job {
    Write { chunk: Arc<DiskShared>, offset: u64, data: Vec<u8> },
    Delete(Arc<DiskShared>),
    Sync(Sender<()>),
}

#[derive(Default)]
struct IoHealth {
    lastError: Mutex<Option<String>>,
    hasError: AtomicBool,
    faultBudget: AtomicU64,
}

struct DiskIo {
    jobs: Sender<Job>,
    pool: Receiver<Vec<u8>>,
    inFlight: Arc<AtomicU64>,
    signal: Arc<FlushSignal>,
    health: Arc<IoHealth>,
}

fn isDiskFull(e: &std::io::Error) -> bool {
    matches!(e.raw_os_error(), Some(112) | Some(39)) || matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded)
}

fn writerThread(jobs: Receiver<Job>, pool: Sender<Vec<u8>>, inFlight: Arc<AtomicU64>, signal: Arc<FlushSignal>, health: Arc<IoHealth>) {
    crate::util::setThreadBelowNormal();
    let mut lastLog: Option<(String, Instant)> = None;
    let fail = |chunk: &DiskShared, message: String, lastLog: &mut Option<(String, Instant)>| {
        chunk.failed.store(true, Ordering::Release);
        let quiet = lastLog.as_ref().is_some_and(|(m, t)| *m == message && t.elapsed() < errorLogEvery);
        if !quiet {
            log::error!("buffer: {message}");
            *lastLog = Some((message.clone(), Instant::now()));
        }
        *health.lastError.lock() = Some(format!("O buffer de replay não está conseguindo gravar no disco ({message})"));
        health.hasError.store(true, Ordering::Release);
        let _g = signal.lock.lock();
        signal.cv.notify_all();
    };
    while let Ok(job) = jobs.recv() {
        match job {
            Job::Write { chunk, offset, data } => {
                let len = data.len() as u64;
                if !chunk.dead.load(Ordering::Acquire) && !chunk.failed.load(Ordering::Acquire) {
                    let mut f = chunk.file.lock();
                    if f.is_none() {
                        match OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&chunk.path) {
                            Ok(file) => *f = Some(file),
                            Err(e) => {
                                drop(f);
                                let what = if isDiskFull(&e) { format!("disco cheio: {e}") } else { e.to_string() };
                                fail(&chunk, format!("não foi possível criar {}: {what}", chunk.path.display()), &mut lastLog);
                                inFlight.fetch_sub(len, Ordering::AcqRel);
                                continue;
                            }
                        }
                    }
                    let budget = health.faultBudget.load(Ordering::Acquire);
                    let r = if budget != u64::MAX && len > budget {
                        Err(std::io::Error::from_raw_os_error(112))
                    } else {
                        if budget != u64::MAX {
                            health.faultBudget.fetch_sub(len, Ordering::AcqRel);
                        }
                        writeAllAt(f.as_ref().expect("arquivo"), &data, offset)
                    };
                    drop(f);
                    match r {
                        Ok(()) => {
                            chunk.flushed.store(offset + len, Ordering::Release);
                            if health.hasError.swap(false, Ordering::AcqRel) {
                                *health.lastError.lock() = None;
                                lastLog = None;
                                log::info!("buffer: a gravação no disco voltou a funcionar");
                            }
                            let _g = signal.lock.lock();
                            signal.cv.notify_all();
                        }
                        Err(e) => {
                            let what = if isDiskFull(&e) { format!("disco cheio: {e}") } else { e.to_string() };
                            fail(&chunk, format!("falha gravando {}: {what}", chunk.path.display()), &mut lastLog);
                        }
                    }
                }
                inFlight.fetch_sub(len, Ordering::AcqRel);
                if data.capacity() <= poolMaxCapacity {
                    let _ = pool.try_send(data);
                }
            }
            Job::Delete(chunk) => {
                let had = chunk.file.lock().take().is_some();
                if had {
                    if let Err(e) = std::fs::remove_file(&chunk.path) {
                        if e.kind() != std::io::ErrorKind::NotFound {
                            log::warn!("não foi possível apagar {}: {e}", chunk.path.display());
                        }
                    }
                }
            }
            Job::Sync(reply) => {
                let _ = reply.send(());
            }
        }
    }
}

impl DiskIo {
    fn start() -> Result<Self> {
        let (jobs, jobRx) = unbounded();
        let (poolTx, pool) = bounded(poolSlots);
        let inFlight = Arc::new(AtomicU64::new(0));
        let signal = Arc::new(FlushSignal::default());
        let health = Arc::new(IoHealth { faultBudget: AtomicU64::new(u64::MAX), ..Default::default() });
        let (f, sg, he) = (inFlight.clone(), signal.clone(), health.clone());
        std::thread::Builder::new().name("lance-buffer-io".into()).spawn(move || writerThread(jobRx, poolTx, f, sg, he))?;
        Ok(Self { jobs, pool, inFlight, signal, health })
    }
}

enum ChunkData {
    Disk { shared: Arc<DiskShared>, jobs: Sender<Job>, signal: Arc<FlushSignal> },
    Memory { ptr: *mut u8, capacity: usize },
}

struct Chunk {
    seq: u32,
    data: ChunkData,
}

unsafe impl Send for Chunk {}
unsafe impl Sync for Chunk {}

impl Drop for Chunk {
    fn drop(&mut self) {
        match &self.data {
            ChunkData::Disk { shared, jobs, .. } => {
                shared.dead.store(true, Ordering::Release);
                let _ = jobs.send(Job::Delete(shared.clone()));
            }
            ChunkData::Memory { ptr, .. } => unsafe {
                let _ = VirtualFree(*ptr as _, 0, MEM_RELEASE);
            },
        }
    }
}

fn waitFlushed(shared: &DiskShared, signal: &FlushSignal, end: u64) -> Result<()> {
    if shared.flushed.load(Ordering::Acquire) >= end {
        return Ok(());
    }
    let deadline = Instant::now() + flushTimeout;
    let mut g = signal.lock.lock();
    loop {
        if shared.flushed.load(Ordering::Acquire) >= end {
            return Ok(());
        }
        if shared.failed.load(Ordering::Acquire) {
            bail!("falha de escrita no bloco {}", shared.path.display());
        }
        if signal.cv.wait_until(&mut g, deadline).timed_out() && shared.flushed.load(Ordering::Acquire) < end {
            bail!("o disco não gravou o buffer a tempo ({})", shared.path.display());
        }
    }
}

struct ChunkSlot {
    chunk: Arc<Chunk>,
    capacity: usize,
    used: usize,
    maxEndHns: i64,
}

struct EpochInfo<S> {
    id: u32,
    tracks: Vec<S>,
}

pub struct ReplayBuffer<S: Clone + Send> {
    io: Option<DiskIo>,
    chunks: VecDeque<ChunkSlot>,
    index: Index,
    epochs: VecDeque<EpochInfo<S>>,
    storage: BufferStorage,
    dir: Option<PathBuf>,
    chunkBytes: usize,
    keepHns: i64,
    nextSeq: u32,
    nextEpoch: u32,
    newestEndHns: i64,
    oldestKeyHns: Option<i64>,
    bytes: u64,
    namePrefix: String,
    needKeyframe: bool,
    dropped: u64,
    dropEpisode: bool,
    lastDropAt: Option<Instant>,
    retryChunkAt: Option<Instant>,
}

pub struct ClipSnapshot<S> {
    pub tracks: Vec<S>,
    pub packets: Vec<(PacketMeta, Vec<u8>)>,
}

pub struct SnapshotPlan<S> {
    pub tracks: Vec<S>,
    pub epoch: u32,
    pub startHns: i64,
    pub endHns: i64,
    entries: Vec<Entry>,
    chunks: Vec<Arc<Chunk>>,
    baseSeq: u32,
}

const segmentShift: u32 = 12;
const segmentEntries: usize = 1 << segmentShift;
const segmentMask: usize = segmentEntries - 1;

trait Entries {
    fn len(&self) -> usize;
    fn get(&self, i: usize) -> &Entry;

    fn front(&self) -> Option<&Entry> {
        (self.len() > 0).then(|| self.get(0))
    }

    fn range(&self, lo: usize, hi: usize) -> impl DoubleEndedIterator<Item = &Entry> {
        (lo..hi).map(move |i| self.get(i))
    }

    fn iter(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.range(0, self.len())
    }

    fn partitionPoint(&self, pred: impl Fn(&Entry) -> bool) -> usize {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if pred(self.get(mid)) { lo = mid + 1 } else { hi = mid }
        }
        lo
    }
}

#[derive(Default)]
struct Index {
    sealed: VecDeque<Arc<[Entry]>>,
    active: Vec<Entry>,
    skip: usize,
    len: usize,
}

impl Entries for Index {
    fn len(&self) -> usize {
        self.len
    }

    fn get(&self, i: usize) -> &Entry {
        let g = i + self.skip;
        match self.sealed.get(g >> segmentShift) {
            Some(seg) => &seg[g & segmentMask],
            None => &self.active[g & segmentMask],
        }
    }
}

impl Index {
    fn push(&mut self, e: Entry) {
        if self.active.capacity() == 0 {
            self.active.reserve_exact(segmentEntries);
        }
        self.active.push(e);
        self.len += 1;
        if self.active.len() == segmentEntries {
            self.sealed.push_back(Arc::from(self.active.as_slice()));
            self.active.clear();
        }
    }

    fn popFront(&mut self) -> Option<Entry> {
        let e = *self.front()?;
        self.skip += 1;
        self.len -= 1;
        if !self.sealed.is_empty() {
            if self.skip == segmentEntries {
                self.sealed.pop_front();
                self.skip = 0;
            }
        } else if self.skip == self.active.len() {
            self.active.clear();
            self.skip = 0;
        }
        Some(e)
    }

    fn clear(&mut self) {
        self.sealed.clear();
        self.active.clear();
        self.skip = 0;
        self.len = 0;
    }

    fn view(&self) -> IndexView {
        let mut segments: Vec<Arc<[Entry]>> = self.sealed.iter().cloned().collect();
        if !self.active.is_empty() {
            segments.push(Arc::from(self.active.as_slice()));
        }
        IndexView { segments, skip: self.skip, len: self.len }
    }
}

struct IndexView {
    segments: Vec<Arc<[Entry]>>,
    skip: usize,
    len: usize,
}

impl Entries for IndexView {
    fn len(&self) -> usize {
        self.len
    }

    fn get(&self, i: usize) -> &Entry {
        let g = i + self.skip;
        &self.segments[g >> segmentShift][g & segmentMask]
    }
}

fn inHole(holes: &[(u32, u64)], e: &Entry) -> bool {
    holes.iter().any(|(seq, flushed)| *seq == e.chunkSeq && e.offset as u64 + e.size as u64 > *flushed)
}

pub struct BufferView<S> {
    index: IndexView,
    epochs: Vec<(u32, Vec<S>)>,
    chunks: Vec<Arc<Chunk>>,
    holes: Vec<(u32, u64)>,
}

impl<S: Clone> BufferView<S> {
    fn epochRange(&self, epoch: u32) -> (usize, usize) {
        (self.index.partitionPoint(|e| e.epoch < epoch), self.index.partitionPoint(|e| e.epoch <= epoch))
    }

    fn planRange(&self, epoch: u32, tracks: &[S], range: (usize, usize), fromHns: i64, toHns: i64, strict: bool) -> Option<(SnapshotPlan<S>, bool)> {
        let (lo, hi) = range;
        let holes = self.holes.as_slice();
        let mut atOrBefore: Option<i64> = None;
        let mut after: Option<i64> = None;
        let mut toHns = toHns;
        for e in self.index.range(lo, hi).rev() {
            if !holes.is_empty() && inHole(holes, e) {
                if after.is_some() {
                    break;
                }
                toHns = toHns.min(e.ptsHns - 1);
                continue;
            }
            if !e.isVideoKey() || e.ptsHns > toHns {
                continue;
            }
            if e.ptsHns <= fromHns {
                atOrBefore = Some(e.ptsHns);
                break;
            }
            after = Some(e.ptsHns);
        }
        let keyHns = if strict && atOrBefore != Some(fromHns) { after.or(atOrBefore) } else { atOrBefore.or(after) }?;
        let stopHns = keyHns.saturating_sub(reorderMarginHns);
        let first = hi - self.index.range(lo, hi).rev().position(|e| e.ptsHns < stopHns).unwrap_or(hi - lo);
        let mut entries: Vec<Entry> = self.index.range(first, hi).filter(|e| e.ptsHns >= keyHns && e.ptsHns <= toHns && (holes.is_empty() || !inHole(holes, e))).copied().collect();
        entries.sort_by_key(|e| (e.ptsHns, e.stream));
        let (minSeq, maxSeq) = entries.iter().fold((u32::MAX, 0u32), |(lo, hi), e| (lo.min(e.chunkSeq), hi.max(e.chunkSeq)));
        let chunks: Vec<Arc<Chunk>> = self.chunks.iter().filter(|c| c.seq >= minSeq && c.seq <= maxSeq).cloned().collect();
        let endHns = entries.iter().map(|e| e.ptsHns + e.durationHns as i64).max().unwrap_or(keyHns);
        Some((SnapshotPlan { tracks: tracks.to_vec(), epoch, startHns: keyHns, endHns, entries, chunks, baseSeq: minSeq }, atOrBefore.is_some()))
    }

    pub fn snapshotPlan(&self, fromHns: i64, toHns: i64) -> Result<SnapshotPlan<S>> {
        let (id, tracks) = self.epochs.last().ok_or_else(|| anyhow!("O buffer está vazio"))?;
        self.planRange(*id, tracks, self.epochRange(*id), fromHns, toHns, false).map(|(p, _)| p).ok_or_else(|| anyhow!("O buffer ainda não tem vídeo"))
    }

    pub fn snapshotPlans(&self, fromHns: i64, toHns: i64, strictStart: bool) -> Result<Vec<SnapshotPlan<S>>> {
        let mut plans = Vec::new();
        for (id, tracks) in self.epochs.iter().rev() {
            let range = self.epochRange(*id);
            if range.0 == range.1 {
                continue;
            }
            let Some((plan, covered)) = self.planRange(*id, tracks, range, fromHns, toHns, strictStart) else { continue };
            if !plans.is_empty() && plan.endHns <= fromHns {
                break;
            }
            if plans.is_empty() || plan.endHns - plan.startHns.max(fromHns) >= minPartHns {
                plans.push(plan);
            }
            if covered {
                break;
            }
        }
        if plans.is_empty() {
            bail!("O buffer ainda não tem vídeo");
        }
        plans.reverse();
        Ok(plans)
    }
}

pub fn cleanupLeftovers(dir: &Path) -> usize {
    let own = format!("{chunkPrefix}{}-", std::process::id());
    let mut removed = 0;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with(chunkPrefix) && name.ends_with(chunkSuffix) && !name.starts_with(&own) && std::fs::remove_file(e.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

impl<S: Clone + Send> ReplayBuffer<S> {
    pub fn new(dir: Option<PathBuf>, storage: BufferStorage, keepHns: i64) -> Result<Self> {
        Self::withChunkBytes(dir, storage, keepHns, defaultChunkBytes)
    }

    pub fn withChunkBytes(dir: Option<PathBuf>, storage: BufferStorage, keepHns: i64, chunkBytes: usize) -> Result<Self> {
        if chunkBytes == 0 || chunkBytes > u32::MAX as usize {
            bail!("tamanho de bloco inválido: {chunkBytes}");
        }
        if storage == BufferStorage::Disk {
            let d = dir.as_ref().ok_or_else(|| anyhow!("buffer em disco precisa de uma pasta"))?;
            std::fs::create_dir_all(d).with_context(|| format!("criando {}", d.display()))?;
            let removed = cleanupLeftovers(d);
            if removed > 0 {
                log::info!("{removed} bloco(s) antigo(s) do buffer apagado(s) em {}", d.display());
            }
        }
        let io = if storage == BufferStorage::Disk { Some(DiskIo::start()?) } else { None };
        let instance = instanceCounter.fetch_add(1, Ordering::Relaxed);
        let namePrefix = format!("{chunkPrefix}{}-{instance}-", std::process::id());
        Ok(Self {
            io,
            chunks: VecDeque::new(),
            index: Index::default(),
            epochs: VecDeque::new(),
            storage,
            dir,
            chunkBytes,
            keepHns: keepHns.max(0),
            nextSeq: 0,
            nextEpoch: 1,
            newestEndHns: i64::MIN,
            oldestKeyHns: None,
            bytes: 0,
            namePrefix,
            needKeyframe: false,
            dropped: 0,
            dropEpisode: false,
            lastDropAt: None,
            retryChunkAt: None,
        })
    }

    pub fn storage(&self) -> BufferStorage {
        self.storage
    }

    pub fn startEpoch(&mut self, streams: Vec<S>) -> u32 {
        let id = self.nextEpoch;
        self.nextEpoch += 1;
        self.epochs.push_back(EpochInfo { id, tracks: streams });
        self.pruneEpochs();
        id
    }

    pub fn currentEpoch(&self) -> Option<u32> {
        self.epochs.back().map(|e| e.id)
    }

    pub fn currentTracks(&self) -> Option<&[S]> {
        self.epochs.back().map(|e| e.tracks.as_slice())
    }

    fn newChunk(&mut self, capacity: usize) -> Result<()> {
        let seq = self.nextSeq;
        let data = match self.storage {
            BufferStorage::Disk => {
                let dir = self.dir.as_ref().ok_or_else(|| anyhow!("buffer em disco sem pasta"))?;
                let io = self.io.as_ref().ok_or_else(|| anyhow!("buffer em disco sem gravador"))?;
                let path = dir.join(format!("{}{seq:06}{chunkSuffix}", self.namePrefix));
                let shared = Arc::new(DiskShared { path, flushed: AtomicU64::new(0), failed: AtomicBool::new(false), dead: AtomicBool::new(false), file: Mutex::new(None) });
                ChunkData::Disk { shared, jobs: io.jobs.clone(), signal: io.signal.clone() }
            }
            BufferStorage::Memory => {
                let ptr = unsafe { VirtualAlloc(None, capacity, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) } as *mut u8;
                if ptr.is_null() {
                    bail!("sem memória para um bloco de {} MiB do buffer", capacity / (1024 * 1024));
                }
                ChunkData::Memory { ptr, capacity }
            }
        };
        self.nextSeq = self.nextSeq.wrapping_add(1);
        self.chunks.push_back(ChunkSlot { chunk: Arc::new(Chunk { seq, data }), capacity, used: 0, maxEndHns: i64::MIN });
        Ok(())
    }

    pub fn push(&mut self, stream: u16, ptsHns: i64, durationHns: i64, keyframe: bool, data: &[u8]) -> Result<()> {
        let epoch = self.currentEpoch().ok_or_else(|| anyhow!("buffer sem época: chame startEpoch antes de push"))?;
        if data.len() > u32::MAX as usize {
            bail!("pacote grande demais: {} bytes", data.len());
        }
        if stream == 0 {
            if keyframe {
                self.needKeyframe = false;
            } else if self.needKeyframe {
                self.dropped += 1;
                return Ok(());
            }
        }
        let inFlight = self.io.as_ref().map(|io| io.inFlight.load(Ordering::Acquire));
        if let Some(inFlight) = inFlight {
            if inFlight + data.len() as u64 > maxInFlightBytes {
                self.dropPacket(stream);
                if !self.dropEpisode {
                    self.dropEpisode = true;
                    log::warn!("disco lento: buffer de escrita cheio, descartando pacotes até o próximo quadro-chave");
                }
                return Ok(());
            }
            self.dropEpisode = false;
        }
        let failedChunk = self.chunks.back().is_some_and(|s| matches!(&s.chunk.data, ChunkData::Disk { shared, .. } if shared.failed.load(Ordering::Acquire)));
        if failedChunk {
            let now = Instant::now();
            if self.retryChunkAt.is_some_and(|t| now < t) || (stream == 0 && !keyframe) {
                self.dropPacket(stream);
                return Ok(());
            }
            self.retryChunkAt = Some(now + chunkRetry);
        }
        let needsChunk = failedChunk || match self.chunks.back() {
            Some(s) => s.used + data.len() > s.capacity,
            None => true,
        };
        if needsChunk {
            self.newChunk(self.chunkBytes.max(data.len()))?;
        }
        let slot = self.chunks.back_mut().expect("bloco ativo");
        let offset = slot.used;
        match &slot.chunk.data {
            ChunkData::Disk { shared, jobs, .. } => {
                let io = self.io.as_ref().expect("gravador");
                let mut v = io.pool.try_recv().unwrap_or_default();
                v.clear();
                v.extend_from_slice(data);
                io.inFlight.fetch_add(data.len() as u64, Ordering::AcqRel);
                jobs.send(Job::Write { chunk: shared.clone(), offset: offset as u64, data: v }).map_err(|_| anyhow!("gravador do buffer parado"))?;
            }
            ChunkData::Memory { ptr, .. } => unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.add(offset), data.len());
            },
        }
        let duration = durationHns.clamp(0, u32::MAX as i64);
        let endHns = ptsHns.saturating_add(duration);
        slot.used += data.len();
        slot.maxEndHns = slot.maxEndHns.max(endHns);
        let seq = slot.chunk.seq;
        self.index.push(Entry { ptsHns, offset: offset as u32, size: data.len() as u32, chunkSeq: seq, epoch, durationHns: duration as u32, stream, keyframe });
        self.bytes += data.len() as u64;
        self.newestEndHns = self.newestEndHns.max(endHns);
        if stream == 0 && keyframe && self.oldestKeyHns.is_none() {
            self.oldestKeyHns = Some(ptsHns);
        }
        self.evict();
        Ok(())
    }

    fn dropPacket(&mut self, stream: u16) {
        self.dropped += 1;
        self.lastDropAt = Some(Instant::now());
        if stream == 0 {
            self.needKeyframe = true;
        }
    }

    fn evict(&mut self) {
        if self.newestEndHns == i64::MIN {
            return;
        }
        let limit = self.newestEndHns.saturating_sub(self.keepHns);
        let mut evicted = false;
        let mut keyGone = false;
        while self.chunks.len() > 1 && self.chunks.front().is_some_and(|c| c.maxEndHns < limit) {
            let slot = self.chunks.pop_front().expect("bloco");
            let seq = slot.chunk.seq;
            while self.index.front().is_some_and(|e| e.chunkSeq == seq) {
                keyGone |= self.index.popFront().expect("entrada").isVideoKey();
            }
            self.bytes -= slot.used as u64;
            evicted = true;
        }
        while self.index.front().is_some_and(|e| e.ptsHns + e.durationHns as i64 <= limit) {
            keyGone |= self.index.popFront().expect("entrada").isVideoKey();
            evicted = true;
        }
        if keyGone {
            self.oldestKeyHns = self.index.iter().find(|e| e.isVideoKey()).map(|e| e.ptsHns);
        }
        if evicted {
            self.pruneEpochs();
        }
    }

    fn pruneEpochs(&mut self) {
        let oldest = self.index.front().map(|e| e.epoch);
        while self.epochs.len() > 1 {
            let front = self.epochs.front().expect("época").id;
            if oldest.is_some_and(|o| o <= front) {
                break;
            }
            self.epochs.pop_front();
        }
    }

    pub fn bufferedHns(&self) -> i64 {
        match self.oldestKeyHns {
            Some(first) if self.newestEndHns > first => self.newestEndHns - first,
            _ => 0,
        }
    }

    pub fn epochCount(&self) -> usize {
        self.epochs.len()
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn packetCount(&self) -> usize {
        self.index.len()
    }

    pub fn chunkCount(&self) -> usize {
        self.chunks.len()
    }

    pub fn newestHns(&self) -> Option<i64> {
        (self.newestEndHns != i64::MIN).then_some(self.newestEndHns)
    }

    pub fn keepHns(&self) -> i64 {
        self.keepHns
    }

    pub fn setKeep(&mut self, keepHns: i64) {
        self.keepHns = keepHns.max(0);
        self.evict();
    }

    pub fn droppedPackets(&self) -> u64 {
        self.dropped
    }

    pub fn pendingWriteBytes(&self) -> u64 {
        self.io.as_ref().map(|io| io.inFlight.load(Ordering::Acquire)).unwrap_or(0)
    }

    pub fn lastWriteError(&self) -> Option<String> {
        self.io.as_ref().filter(|io| io.health.hasError.load(Ordering::Acquire)).and_then(|io| io.health.lastError.lock().clone())
    }

    pub fn health(&self) -> Option<String> {
        if let Some(e) = self.lastWriteError() {
            return Some(e);
        }
        self.lastDropAt.filter(|t| t.elapsed() < healthWindow).map(|_| "Disco lento: o buffer de replay descartou quadros nos últimos segundos".to_string())
    }

    #[cfg(test)]
    fn injectDiskFull(&self, budgetBytes: Option<u64>) {
        if let Some(io) = &self.io {
            io.health.faultBudget.store(budgetBytes.unwrap_or(u64::MAX), Ordering::Release);
        }
    }

    pub fn sync(&self) {
        if let Some(io) = &self.io {
            let (tx, rx) = bounded(1);
            if io.jobs.send(Job::Sync(tx)).is_ok() {
                let _ = rx.recv_timeout(flushTimeout);
            }
        }
    }

    pub fn clear(&mut self) {
        self.needKeyframe = false;
        self.chunks.clear();
        self.index.clear();
        self.bytes = 0;
        self.newestEndHns = i64::MIN;
        self.oldestKeyHns = None;
        while self.epochs.len() > 1 {
            self.epochs.pop_front();
        }
    }

    fn holes(&self) -> Vec<(u32, u64)> {
        self.chunks
            .iter()
            .filter_map(|slot| match &slot.chunk.data {
                ChunkData::Disk { shared, .. } if shared.failed.load(Ordering::Acquire) => Some((slot.chunk.seq, shared.flushed.load(Ordering::Acquire))),
                _ => None,
            })
            .collect()
    }

    pub fn view(&self) -> Result<BufferView<S>> {
        if self.epochs.is_empty() {
            bail!("O buffer está vazio");
        }
        let epochs = self.epochs.iter().map(|e| (e.id, e.tracks.clone())).collect();
        let chunks = self.chunks.iter().map(|slot| slot.chunk.clone()).collect();
        Ok(BufferView { index: self.index.view(), epochs, chunks, holes: self.holes() })
    }

    pub fn snapshotPlan(&self, fromHns: i64, toHns: i64) -> Result<SnapshotPlan<S>> {
        self.view()?.snapshotPlan(fromHns, toHns)
    }

    pub fn snapshotPlans(&self, fromHns: i64, toHns: i64, strictStart: bool) -> Result<Vec<SnapshotPlan<S>>> {
        self.view()?.snapshotPlans(fromHns, toHns, strictStart)
    }

    pub fn snapshot(&self, fromHns: i64, toHns: i64) -> Result<ClipSnapshot<S>> {
        self.snapshotPlan(fromHns, toHns)?.readAll()
    }
}

fn writeAllAt(file: &File, mut data: &[u8], mut offset: u64) -> std::io::Result<()> {
    while !data.is_empty() {
        let n = file.seek_write(data, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "escrita retornou 0"));
        }
        data = &data[n..];
        offset += n as u64;
    }
    Ok(())
}

fn readExactAt(file: &File, mut buf: &mut [u8], mut offset: u64) -> std::io::Result<()> {
    while !buf.is_empty() {
        let n = file.seek_read(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "fim do bloco"));
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

impl<S> SnapshotPlan<S> {
    pub fn packetCount(&self) -> usize {
        self.entries.len()
    }

    pub fn durationHns(&self) -> i64 {
        self.endHns - self.startHns
    }

    pub fn totalBytes(&self) -> u64 {
        self.entries.iter().map(|e| e.size as u64).sum()
    }

    pub fn metas(&self) -> impl Iterator<Item = PacketMeta> + '_ {
        self.entries.iter().map(|e| e.meta())
    }

    pub fn reader(&self) -> PlanReader<'_, S> {
        PlanReader { plan: self, position: 0, openSeq: None, file: None }
    }

    pub fn readAll(self) -> Result<ClipSnapshot<S>> {
        let mut packets = Vec::with_capacity(self.entries.len());
        {
            let mut r = self.reader();
            let mut buf = Vec::new();
            while let Some(m) = r.next(&mut buf) {
                packets.push((m?, std::mem::take(&mut buf)));
            }
        }
        Ok(ClipSnapshot { tracks: self.tracks, packets })
    }
}

pub struct PlanReader<'a, S> {
    plan: &'a SnapshotPlan<S>,
    position: usize,
    openSeq: Option<u32>,
    file: Option<File>,
}

impl<S> PlanReader<'_, S> {
    pub fn next(&mut self, buf: &mut Vec<u8>) -> Option<Result<PacketMeta>> {
        let e = *self.plan.entries.get(self.position)?;
        self.position += 1;
        Some(self.read(&e, buf).map(|_| e.meta()))
    }

    fn read(&mut self, e: &Entry, buf: &mut Vec<u8>) -> Result<()> {
        let chunk = self.plan.chunks.get(e.chunkSeq.wrapping_sub(self.plan.baseSeq) as usize).filter(|c| c.seq == e.chunkSeq).ok_or_else(|| anyhow!("bloco {} ausente", e.chunkSeq))?;
        buf.clear();
        buf.resize(e.size as usize, 0);
        match &chunk.data {
            ChunkData::Memory { ptr, capacity } => {
                if e.offset as usize + e.size as usize > *capacity {
                    bail!("pacote fora do bloco");
                }
                unsafe { std::ptr::copy_nonoverlapping(ptr.add(e.offset as usize), buf.as_mut_ptr(), e.size as usize) };
            }
            ChunkData::Disk { shared, signal, .. } => {
                waitFlushed(shared, signal, e.offset as u64 + e.size as u64)?;
                if self.openSeq != Some(e.chunkSeq) {
                    self.file = None;
                    self.file = Some(File::open(&shared.path).with_context(|| format!("abrindo {}", shared.path.display()))?);
                    self.openSeq = Some(e.chunkSeq);
                }
                let f = self.file.as_ref().expect("arquivo aberto");
                readExactAt(f, buf, e.offset as u64).with_context(|| format!("lendo {}", shared.path.display()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use std::sync::atomic::AtomicBool;

    const second: i64 = 10_000_000;
    const frameHns: i64 = second / 60;
    const audioHns: i64 = 1024 * second / 48_000;

    fn payload(stream: u16, pts: i64, size: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(size.max(10));
        v.extend_from_slice(&stream.to_le_bytes());
        v.extend_from_slice(&pts.to_le_bytes());
        let fill = (pts as u8) ^ (stream as u8);
        while v.len() < size {
            v.push(fill);
        }
        v
    }

    fn check(meta: &PacketMeta, data: &[u8]) {
        assert_eq!(u16::from_le_bytes([data[0], data[1]]), meta.stream);
        assert_eq!(i64::from_le_bytes(data[2..10].try_into().unwrap()), meta.ptsHns);
        let fill = (meta.ptsHns as u8) ^ (meta.stream as u8);
        assert!(data[10..].iter().all(|&b| b == fill));
    }

    struct Feeder {
        videoPts: i64,
        audioPts: Vec<i64>,
        gopFrames: i64,
        frame: i64,
    }

    impl Feeder {
        fn new(start: i64, tracks: usize, gopFrames: i64) -> Self {
            Self { videoPts: start, audioPts: vec![start; tracks], gopFrames, frame: 0 }
        }

        fn run(&mut self, buf: &mut ReplayBuffer<String>, seconds: i64, videoBytes: usize) {
            let end = self.videoPts + seconds * second;
            while self.videoPts < end {
                let key = self.frame % self.gopFrames == 0;
                let size = if key { videoBytes * 4 } else { videoBytes + (self.frame as usize % 7) * 13 };
                buf.push(0, self.videoPts, frameHns, key, &payload(0, self.videoPts, size)).unwrap();
                self.frame += 1;
                self.videoPts += frameHns;
                for (k, a) in self.audioPts.iter_mut().enumerate() {
                    while *a < self.videoPts - frameHns * 3 {
                        let s = (k + 1) as u16;
                        buf.push(s, *a, audioHns, true, &payload(s, *a, 300 + k)).unwrap();
                        *a += audioHns;
                    }
                }
            }
        }
    }

    fn tracks(n: usize) -> Vec<String> {
        (0..=n).map(|i| format!("t{i}")).collect()
    }

    fn files(dir: &Path) -> usize {
        std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().ends_with(chunkSuffix)).count()
    }

    fn make(storage: BufferStorage, name: &str, keep: i64, chunk: usize) -> (ReplayBuffer<String>, PathBuf) {
        let dir = crate::util::testDir(name);
        let b = ReplayBuffer::withChunkBytes(Some(dir.clone()), storage, keep, chunk).unwrap();
        (b, dir)
    }

    fn evictionCase(storage: BufferStorage, name: &str) {
        let (mut b, dir) = make(storage, name, 10 * second, 256 * 1024);
        b.startEpoch(tracks(2));
        let mut f = Feeder::new(1_000 * second, 2, 60);
        f.run(&mut b, 60, 2000);
        let newest = b.newestHns().unwrap();
        let buffered = b.bufferedHns();
        assert!(buffered >= 10 * second, "buffered {buffered}");
        assert!(buffered < 14 * second, "buffered {buffered}");
        assert!(b.chunkCount() < 10, "chunks {}", b.chunkCount());
        if storage == BufferStorage::Disk {
            b.sync();
            assert_eq!(files(&dir), b.chunkCount());
        }
        let total: u64 = {
            let p = b.snapshotPlan(i64::MIN / 2, newest).unwrap();
            p.metas().count() as u64
        };
        assert_eq!(total as usize, b.packetCount() - b.index.iter().filter(|e| e.ptsHns < b.oldestKeyHns.unwrap()).count());
        b.setKeep(2 * second);
        assert!(b.bufferedHns() < 6 * second, "after setKeep {}", b.bufferedHns());
        if storage == BufferStorage::Disk {
            b.sync();
            assert_eq!(files(&dir), b.chunkCount());
        }
        b.clear();
        assert_eq!(b.bytes(), 0);
        assert_eq!(b.bufferedHns(), 0);
        if storage == BufferStorage::Disk {
            b.sync();
            assert_eq!(files(&dir), 0);
        }
        f.run(&mut b, 3, 2000);
        assert!(b.bufferedHns() > second && b.bufferedHns() <= 2 * second + frameHns, "{}", b.bufferedHns());
    }

    #[test]
    fn evictionDisk() {
        evictionCase(BufferStorage::Disk, "replay-evict-disk");
    }

    #[test]
    fn evictionMemory() {
        evictionCase(BufferStorage::Memory, "replay-evict-mem");
    }

    fn keyframeCase(storage: BufferStorage, name: &str) {
        let (mut b, _dir) = make(storage, name, 120 * second, 1024 * 1024);
        b.startEpoch(tracks(3));
        let start = 500 * second;
        let mut f = Feeder::new(start, 3, 60);
        f.run(&mut b, 30, 1500);
        let now = b.newestHns().unwrap();
        let from = now - 10 * second - 3 * frameHns;
        let snap = b.snapshot(from, now).unwrap();
        assert_eq!(snap.tracks.len(), 4);
        let first = snap.packets.first().unwrap().0;
        assert_eq!(first.stream, 0);
        assert!(first.keyframe);
        let expectedKey = start + ((from - start) / (60 * frameHns)) * 60 * frameHns;
        assert!((first.ptsHns - expectedKey).abs() < frameHns, "{} vs {}", first.ptsHns, expectedKey);
        assert!(first.ptsHns <= from);
        let mut last = i64::MIN;
        let mut perStream = [0usize; 4];
        for (m, d) in &snap.packets {
            assert!(m.ptsHns >= last);
            last = m.ptsHns;
            assert!(m.ptsHns >= first.ptsHns && m.ptsHns <= now);
            check(m, d);
            perStream[m.stream as usize] += 1;
        }
        let span = (now - first.ptsHns) as f64 / second as f64;
        assert!((perStream[0] as f64 - span * 60.0).abs() < 3.0, "{perStream:?} {span}");
        for k in 1..4 {
            assert!((perStream[k] as f64 - span * 48_000.0 / 1024.0).abs() < 6.0, "{perStream:?}");
        }
        let all = b.snapshot(start - 100 * second, now).unwrap();
        assert_eq!(all.packets[0].0.ptsHns, start);
        let late = b.snapshot(now - second / 10, now).unwrap();
        assert!(late.packets[0].0.keyframe && late.packets[0].0.ptsHns <= now - second / 10);
    }

    #[test]
    fn keyframeAlignmentDisk() {
        keyframeCase(BufferStorage::Disk, "replay-key-disk");
    }

    #[test]
    fn keyframeAlignmentMemory() {
        keyframeCase(BufferStorage::Memory, "replay-key-mem");
    }

    #[test]
    fn epochsAreSeparate() {
        let (mut b, _dir) = make(BufferStorage::Disk, "replay-epoch", 60 * second, 512 * 1024);
        assert!(b.push(0, 0, frameHns, true, &[1, 2, 3]).is_err());
        assert!(b.snapshot(0, 1).is_err());
        let e1 = b.startEpoch(tracks(1));
        let mut f = Feeder::new(100 * second, 1, 30);
        f.run(&mut b, 5, 1000);
        let e2 = b.startEpoch(vec!["novo".into(), "audio".into()]);
        assert!(e2 > e1);
        assert!(b.snapshot(0, i64::MAX).is_err(), "nova época sem vídeo");
        f.frame = 0;
        f.run(&mut b, 4, 1000);
        let now = b.newestHns().unwrap();
        let snap = b.snapshot(now - 30 * second, now).unwrap();
        assert_eq!(snap.tracks, vec!["novo".to_string(), "audio".to_string()]);
        assert!(snap.packets.iter().all(|(m, _)| m.epoch == e2));
        assert!(snap.packets[0].0.ptsHns >= 105 * second);
        assert!(b.bufferedHns() <= 9 * second + second / 10 && b.bufferedHns() > 8 * second, "{}", b.bufferedHns());
        b.setKeep(second);
        f.run(&mut b, 10, 1000);
        assert_eq!(b.epochs.len(), 1);
    }

    fn readPlan(plan: &SnapshotPlan<String>) -> Vec<PacketMeta> {
        let mut r = plan.reader();
        let mut buf = Vec::new();
        let mut out = Vec::new();
        while let Some(m) = r.next(&mut buf) {
            let m = m.unwrap();
            check(&m, &buf);
            out.push(m);
        }
        out
    }

    #[test]
    fn clipWindowSpanningEpochsGivesOnePlanPerEpoch() {
        let (mut b, _dir) = make(BufferStorage::Disk, "replay-span", 120 * second, 256 * 1024);
        let e1 = b.startEpoch(tracks(1));
        let mut f = Feeder::new(100 * second, 1, 60);
        f.run(&mut b, 20, 1000);
        let switch = f.videoPts;
        let e2 = b.startEpoch(vec!["novo".into(), "a".into(), "b".into()]);
        f = Feeder::new(switch + second / 5, 2, 60);
        f.run(&mut b, 10, 1000);
        let now = b.newestHns().unwrap();
        let newestOnly = b.snapshotPlan(now - 15 * second, now).unwrap();
        assert_eq!(newestOnly.epoch, e2);
        assert!(newestOnly.durationHns() < 11 * second);
        let plans = b.snapshotPlans(now - 15 * second, now, false).unwrap();
        assert_eq!(plans.iter().map(|p| p.epoch).collect::<Vec<_>>(), vec![e1, e2]);
        assert_eq!(plans[0].tracks.len(), 2);
        assert_eq!(plans[1].tracks.len(), 3);
        assert!(plans[0].startHns <= now - 15 * second && plans[0].startHns > now - 16 * second, "{}", plans[0].startHns);
        assert!(plans[0].endHns <= switch + frameHns);
        assert_eq!(plans[1].startHns, switch + second / 5);
        let total: i64 = plans.iter().map(|p| p.durationHns()).sum();
        assert!(total >= 15 * second - second / 5 && total <= 16 * second, "{total}");
        for p in &plans {
            let metas = readPlan(p);
            assert!(metas[0].keyframe && metas[0].stream == 0);
            assert!(metas.iter().all(|m| m.epoch == p.epoch));
        }
        let inside = b.snapshotPlans(now - 5 * second, now, false).unwrap();
        assert_eq!(inside.len(), 1);
        assert_eq!(inside[0].epoch, e2);
        let barely = b.snapshotPlans(switch + second / 5 - second / 2, now, false).unwrap();
        assert_eq!(barely.len(), 1, "parte antiga menor que 1 s é ignorada");
        let all = b.snapshotPlans(0, now, false).unwrap();
        assert_eq!(all[0].startHns, 100 * second);
    }

    #[test]
    fn strictStartNeverExceedsTheWindow() {
        let (mut b, _dir) = make(BufferStorage::Memory, "replay-strict", 120 * second, 1024 * 1024);
        b.startEpoch(tracks(1));
        let mut f = Feeder::new(0, 1, 120);
        f.run(&mut b, 30, 800);
        let now = b.newestHns().unwrap();
        let from = now - 10 * second - second / 2;
        let loose = b.snapshotPlans(from, now, false).unwrap();
        let strict = b.snapshotPlans(from, now, true).unwrap();
        assert!(loose[0].startHns <= from);
        assert!(strict[0].startHns >= from && strict[0].startHns < from + 2 * second, "{} {}", strict[0].startHns, from);
        assert!(strict[0].durationHns() <= now - from);
        assert!(readPlan(&strict[0])[0].keyframe);
    }

    #[test]
    fn bufferedStaysWithinOneGopOfTheTarget() {
        for storage in [BufferStorage::Disk, BufferStorage::Memory] {
            let (mut b, _dir) = make(storage, "replay-target", 10 * second + second, 4 * 1024 * 1024);
            b.startEpoch(tracks(2));
            let mut f = Feeder::new(0, 2, 60);
            let mut worst = 0;
            for _ in 0..40 {
                f.run(&mut b, 1, 3000);
                worst = worst.max(b.bufferedHns());
            }
            assert!(b.chunkCount() >= 2);
            assert!(worst <= 11 * second + frameHns, "{storage:?}: {worst}");
            assert!(b.bufferedHns() >= 10 * second, "{storage:?}: {}", b.bufferedHns());
            let now = b.newestHns().unwrap();
            let all = b.snapshotPlans(0, now, false).unwrap();
            assert!(all[0].durationHns() <= 11 * second + frameHns, "{storage:?}: {}", all[0].durationHns());
        }
    }

    #[test]
    fn diskFullKeepsBufferRunningAndIsReported() {
        let (mut b, dir) = make(BufferStorage::Disk, "replay-full", 30 * second, 128 * 1024);
        b.startEpoch(tracks(1));
        let mut f = Feeder::new(0, 1, 30);
        f.run(&mut b, 5, 2000);
        b.sync();
        assert!(b.health().is_none());
        b.injectDiskFull(Some(20_000));
        let chunksBefore = b.chunkCount();
        for _ in 0..3 {
            f.run(&mut b, 1, 2000);
            b.sync();
        }
        let message = b.health().expect("erro de disco não aparece");
        assert!(message.contains("disco cheio"), "{message}");
        assert!(b.droppedPackets() > 0);
        assert!(b.chunkCount() <= chunksBefore + 6, "blocos criados durante a falha: {}", b.chunkCount() - chunksBefore);
        let now = b.newestHns().unwrap();
        let during = b.snapshotPlans(now - 20 * second, now, false).unwrap();
        let metas: Vec<PacketMeta> = during.iter().flat_map(readPlan).collect();
        assert!(!metas.is_empty());
        b.injectDiskFull(None);
        std::thread::sleep(Duration::from_millis(1100));
        f.run(&mut b, 4, 2000);
        b.sync();
        assert!(b.lastWriteError().is_none(), "{:?}", b.lastWriteError());
        let now = b.newestHns().unwrap();
        let after = b.snapshotPlans(now - 2 * second, now, false).unwrap();
        let metas = readPlan(after.last().unwrap());
        assert!(metas.len() > 100 && metas[0].keyframe);
        assert!(metas.last().unwrap().ptsHns > now - second);
        let older = b.snapshotPlans(now - 20 * second, now, false).unwrap();
        let first = readPlan(&older[0]);
        assert!(first[0].ptsHns >= 5 * second, "o clipe começa depois do buraco: {}", first[0].ptsHns);
        drop(older);
        drop(after);
        drop(during);
        drop(b);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(files(&dir), 0);
    }

    #[test]
    fn outOfOrderAudioIsSorted() {
        let (mut b, _dir) = make(BufferStorage::Memory, "replay-order", 60 * second, 1024 * 1024);
        b.startEpoch(tracks(1));
        let base = 10 * second;
        for i in 0..120 {
            let pts = base + i * frameHns;
            b.push(0, pts, frameHns, i % 30 == 0, &payload(0, pts, 500)).unwrap();
        }
        for i in 0..90 {
            let pts = base + i * audioHns;
            b.push(1, pts, audioHns, true, &payload(1, pts, 200)).unwrap();
        }
        let snap = b.snapshot(base + 35 * frameHns, base + 100 * frameHns).unwrap();
        assert_eq!(snap.packets[0].0.ptsHns, base + 30 * frameHns);
        assert!(snap.packets.windows(2).all(|w| w[0].0.ptsHns <= w[1].0.ptsHns));
        assert!(snap.packets.iter().any(|(m, _)| m.stream == 1));
        assert!(snap.packets.iter().all(|(m, _)| m.ptsHns <= base + 100 * frameHns && m.ptsHns >= base + 30 * frameHns));
        for (m, d) in &snap.packets {
            check(m, d);
        }
    }

    #[test]
    fn pinnedChunksSurviveEviction() {
        let (mut b, dir) = make(BufferStorage::Disk, "replay-pin", 2 * second, 64 * 1024);
        b.startEpoch(tracks(1));
        let mut f = Feeder::new(0, 1, 30);
        f.run(&mut b, 4, 3000);
        let now = b.newestHns().unwrap();
        let plan = b.snapshotPlan(now - 2 * second, now).unwrap();
        let pinned = plan.chunks.len();
        assert!(pinned > 1);
        f.run(&mut b, 20, 3000);
        b.sync();
        assert!(files(&dir) >= b.chunkCount() + pinned - 1, "files {} chunks {} pinned {}", files(&dir), b.chunkCount(), pinned);
        let snap = plan.readAll().unwrap();
        for (m, d) in &snap.packets {
            check(m, d);
        }
        b.sync();
        assert_eq!(files(&dir), b.chunkCount());
    }

    #[test]
    fn viewPlansMatchAfterTheBufferMovesOn() {
        let mut b = ReplayBuffer::<String>::new(None, BufferStorage::Memory, 30 * second).unwrap();
        b.startEpoch(tracks(2));
        let mut f = Feeder::new(0, 2, 60);
        f.run(&mut b, 20, 2000);
        let now = b.newestHns().unwrap();
        let expected: Vec<Vec<PacketMeta>> = b.snapshotPlans(now - 7 * second, now, true).unwrap().iter().map(readPlan).collect();
        let view = b.view().unwrap();
        f.run(&mut b, 40, 2000);
        assert!(b.index.front().unwrap().ptsHns > now, "o buffer deveria ter descartado a janela");
        let got: Vec<Vec<PacketMeta>> = view.snapshotPlans(now - 7 * second, now, true).unwrap().iter().map(readPlan).collect();
        assert_eq!(got.len(), expected.len());
        for (g, e) in got.iter().zip(&expected) {
            assert_eq!(g.len(), e.len());
            assert!(g.iter().zip(e).all(|(x, y)| x.stream == y.stream && x.ptsHns == y.ptsHns && x.keyframe == y.keyframe));
        }
    }

    #[test]
    fn segmentedIndexBehavesLikeADeque() {
        let mut index = Index::default();
        let mut model = VecDeque::new();
        let entry = |n: usize| Entry { ptsHns: n as i64, offset: 0, size: 1, chunkSeq: (n / 1000) as u32, epoch: (n / 7000) as u32, durationHns: 1, stream: (n % 3) as u16, keyframe: n % 60 == 0 };
        let mut next = 0usize;
        for round in 0..40 {
            for _ in 0..(round * 397 % 5000 + 1) {
                index.push(entry(next));
                model.push_back(entry(next));
                next += 1;
            }
            for _ in 0..(round * 211 % 4500) {
                assert_eq!(index.popFront().map(|e| e.ptsHns), model.pop_front().map(|e| e.ptsHns));
            }
            assert_eq!(index.len(), model.len());
            assert!(index.iter().zip(&model).all(|(a, b)| a.ptsHns == b.ptsHns));
            let view = index.view();
            assert!(view.iter().zip(&model).all(|(a, b)| a.ptsHns == b.ptsHns));
            assert_eq!(view.partitionPoint(|e| e.epoch < 3), model.partition_point(|e| e.epoch < 3));
        }
    }

    #[test]
    #[ignore]
    fn benchViewVersusPlan() {
        for (seconds, fps, audio) in [(600i64, 60i64, 2usize), (7200, 60, 2), (7200, 240, 7)] {
            let mut b = ReplayBuffer::<String>::new(None, BufferStorage::Memory, (seconds + 5) * second).unwrap();
            b.startEpoch(tracks(audio));
            let frame = second / fps;
            let mut pts = 0i64;
            let mut audioPts = vec![0i64; audio];
            let one = [0u8; 16];
            for n in 0..seconds * fps {
                b.push(0, pts, frame, n % fps == 0, &one).unwrap();
                pts += frame;
                for (k, a) in audioPts.iter_mut().enumerate() {
                    while *a < pts {
                        b.push(k as u16 + 1, *a, audioHns, true, &one).unwrap();
                        *a += audioHns;
                    }
                }
            }
            let now = b.newestHns().unwrap();
            let t = Instant::now();
            let view = b.view().unwrap();
            let locked = t.elapsed();
            let t = Instant::now();
            let plans = view.snapshotPlans(now - seconds * second, now, true).unwrap();
            let outside = t.elapsed();
            eprintln!("{seconds} s {fps} fps {} faixas: {} entradas, sob o lock {:?}, plano fora do lock {:?}, {} pacotes no clipe", audio + 1, b.packetCount(), locked, outside, plans[0].packetCount());
        }
    }

    fn concurrentCase(storage: BufferStorage, name: &str) {
        let (b, dir) = make(storage, name, 3 * second, 128 * 1024);
        let shared = Arc::new(Mutex::new(b));
        shared.lock().startEpoch(tracks(2));
        let stop = Arc::new(AtomicBool::new(false));
        let pusher = {
            let shared = shared.clone();
            let stop = stop.clone();
            std::thread::spawn(move || {
                let mut f = Feeder::new(0, 2, 20);
                let mut pushed = 0;
                while !stop.load(Ordering::Relaxed) {
                    let mut g = shared.lock();
                    f.run(&mut g, 1, 2500);
                    drop(g);
                    pushed += 1;
                    std::thread::yield_now();
                }
                pushed
            })
        };
        let mut snapshots = 0;
        let mut maxLockUs = 0u128;
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(1500);
        while std::time::Instant::now() < deadline {
            let plan = {
                let g = shared.lock();
                let t = std::time::Instant::now();
                let Some(now) = g.newestHns() else { continue };
                let plan = g.snapshotPlan(now - 2 * second, now);
                maxLockUs = maxLockUs.max(t.elapsed().as_micros());
                match plan {
                    Ok(p) => p,
                    Err(_) => continue,
                }
            };
            let mut r = plan.reader();
            let mut buf = Vec::new();
            let mut n = 0;
            while let Some(m) = r.next(&mut buf) {
                check(&m.unwrap(), &buf);
                n += 1;
            }
            assert_eq!(n, plan.packetCount());
            assert!(n > 0);
            snapshots += 1;
        }
        stop.store(true, Ordering::Relaxed);
        let pushed = pusher.join().unwrap();
        assert!(snapshots > 3 && pushed > 3, "snapshots {snapshots} pushed {pushed}");
        if storage == BufferStorage::Disk {
            shared.lock().sync();
            assert_eq!(files(&dir), shared.lock().chunkCount());
        }
        eprintln!("{name}: {snapshots} snapshots, {pushed} segundos empurrados, plano sob lock máx {maxLockUs} us");
    }

    #[test]
    fn concurrentPushDuringSnapshotDisk() {
        concurrentCase(BufferStorage::Disk, "replay-conc-disk");
    }

    #[test]
    fn concurrentPushDuringSnapshotMemory() {
        concurrentCase(BufferStorage::Memory, "replay-conc-mem");
    }

    #[test]
    fn leftoverChunksAreDeleted() {
        let dir = crate::util::testDir("replay-leftover");
        std::fs::write(dir.join("lance-1-0-000001.chunk"), b"x").unwrap();
        std::fs::write(dir.join("lance-99999-3-000002.chunk"), b"x").unwrap();
        std::fs::write(dir.join("importante.txt"), b"x").unwrap();
        let _b: ReplayBuffer<String> = ReplayBuffer::new(Some(dir.clone()), BufferStorage::Disk, second).unwrap();
        let names: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, vec!["importante.txt".to_string()]);
    }

    #[test]
    fn oversizedPacketGetsOwnChunk() {
        let (mut b, _dir) = make(BufferStorage::Memory, "replay-big", 60 * second, 4096);
        b.startEpoch(tracks(0));
        b.push(0, 0, frameHns, true, &payload(0, 0, 10_000)).unwrap();
        b.push(0, frameHns, frameHns, false, &payload(0, frameHns, 100)).unwrap();
        let snap = b.snapshot(0, second).unwrap();
        assert_eq!(snap.packets.len(), 2);
        for (m, d) in &snap.packets {
            check(m, d);
        }
        assert_eq!(b.bytes(), 10_100);
    }

    #[test]
    #[ignore]
    fn benchRealistic() {
        for storage in [BufferStorage::Disk, BufferStorage::Memory] {
            let dir = crate::util::testDir("replay-bench");
            let mut b: ReplayBuffer<String> = ReplayBuffer::new(Some(dir.clone()), storage, 600 * second + second).unwrap();
            b.startEpoch(tracks(3));
            let videoBytes = 50_000_000 / 8 / 240;
            let frame = second / 240;
            let mut data = vec![7u8; videoBytes * 8];
            let audio = vec![3u8; 560];
            let t = std::time::Instant::now();
            let mut audioPts = [0i64; 3];
            let total = 240 * 660;
            let mut worst = 0u128;
            let mut worstNew = 0u128;
            let mut worstEvict = 0u128;
            let pace = std::env::var_os("LANCE_BENCH_PACE").is_some();
            for i in 0..total {
                let pts = i as i64 * frame;
                let key = i % 240 == 0;
                let size = if key { videoBytes * 6 } else { videoBytes };
                data[0] = i as u8;
                let seqBefore = b.nextSeq;
                let frontBefore = b.chunks.front().map(|c| c.chunk.seq);
                let p = std::time::Instant::now();
                b.push(0, pts, frame, key, &data[..size]).unwrap();
                let us = p.elapsed().as_micros();
                if b.nextSeq != seqBefore {
                    worstNew = worstNew.max(us);
                } else if b.chunks.front().map(|c| c.chunk.seq) != frontBefore {
                    worstEvict = worstEvict.max(us);
                } else {
                    worst = worst.max(us);
                }
                if pace && i % 24 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                for (k, a) in audioPts.iter_mut().enumerate() {
                    while *a < pts {
                        b.push(k as u16 + 1, *a, audioHns, true, &audio).unwrap();
                        *a += audioHns;
                    }
                }
            }
            let elapsed = t.elapsed();
            let packets = total + audioPts.iter().map(|a| (a / audioHns) as usize).sum::<usize>();
            let now = b.newestHns().unwrap();
            let p0 = std::time::Instant::now();
            let plan = b.snapshotPlan(now - 120 * second, now).unwrap();
            let planUs = p0.elapsed().as_micros();
            let r0 = std::time::Instant::now();
            let mut r = plan.reader();
            let mut buf = Vec::new();
            let mut n = 0u64;
            while let Some(m) = r.next(&mut buf) {
                m.unwrap();
                n += buf.len() as u64;
            }
            let readMs = r0.elapsed().as_millis();
            let s0 = std::time::Instant::now();
            let _ = b.bufferedHns();
            let statusNs = s0.elapsed().as_nanos();
            eprintln!(
                "{storage:?}: {packets} pacotes em {:.2} s ({:.2} us/pacote, pior push {worst} us, com bloco novo {worstNew} us, com descarte {worstEvict} us), buffer {:.1} s, {} MiB, {} blocos; plano 120 s = {} pacotes em {planUs} us; leitura {} MiB em {readMs} ms; bufferedHns {statusNs} ns; descartados {}",
                elapsed.as_secs_f64(),
                elapsed.as_secs_f64() * 1e6 / packets as f64,
                b.bufferedHns() as f64 / second as f64,
                b.bytes() / (1024 * 1024),
                b.chunkCount(),
                plan.packetCount(),
                n / (1024 * 1024),
                b.droppedPackets()
            );
            drop(plan);
            b.sync();
            drop(b);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while files(&dir) > 0 && std::time::Instant::now() < deadline {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(files(&dir), 0);
        }
    }

    #[test]
    #[ignore]
    fn benchRealtimeDisk() {
        let seconds: i64 = std::env::var("LANCE_BENCH_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let dir = crate::util::testDir("replay-rt");
        let mut b: ReplayBuffer<String> = ReplayBuffer::new(Some(dir.clone()), BufferStorage::Disk, 10 * second).unwrap();
        b.startEpoch(tracks(3));
        let videoBytes = 50_000_000 / 8 / 240;
        let frame = second / 240;
        let data = vec![7u8; videoBytes * 6];
        let audio = vec![3u8; 560];
        let start = std::time::Instant::now();
        let mut audioPts = [0i64; 3];
        let mut worst = 0u128;
        let mut maxPending = 0u64;
        let mut over1ms = 0u32;
        for i in 0..(240 * seconds) {
            let pts = i * frame;
            let key = i % 240 == 0;
            let size = if key { videoBytes * 6 } else { videoBytes };
            let target = std::time::Duration::from_nanos((pts * 100) as u64);
            let el = start.elapsed();
            if target > el {
                std::thread::sleep(target - el);
            }
            let p = std::time::Instant::now();
            b.push(0, pts, frame, key, &data[..size]).unwrap();
            for (k, a) in audioPts.iter_mut().enumerate() {
                while *a < pts {
                    b.push(k as u16 + 1, *a, audioHns, true, &audio).unwrap();
                    *a += audioHns;
                }
            }
            let us = p.elapsed().as_micros();
            worst = worst.max(us);
            if us > 1000 {
                over1ms += 1;
            }
            maxPending = maxPending.max(b.pendingWriteBytes());
        }
        let now = b.newestHns().unwrap();
        let t = std::time::Instant::now();
        let snap = b.snapshot(now - 8 * second, now).unwrap();
        eprintln!("tempo real {seconds} s: pior push {worst} us, {over1ms} pushes > 1 ms, pendente máx {} KiB, descartados {}, clipe 8 s lido em {} ms ({} pacotes)", maxPending / 1024, b.droppedPackets(), t.elapsed().as_millis(), snap.packets.len());
        assert_eq!(b.droppedPackets(), 0);
    }

    #[test]
    fn typesAreSendAndSync() {
        fn send<T: Send>() {}
        fn sync<T: Sync>() {}
        send::<ReplayBuffer<String>>();
        sync::<Mutex<ReplayBuffer<String>>>();
        send::<SnapshotPlan<String>>();
        send::<ClipSnapshot<String>>();
    }

    #[test]
    fn streamKinds() {
        assert_eq!(StreamKind::fromStream(0), StreamKind::Video);
        assert_eq!(StreamKind::fromStream(3), StreamKind::Audio(2));
        assert_eq!(StreamKind::Audio(2).stream(), 3);
    }
}
