use crate::com::Event;
use crate::fifo::SourceFifo;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};

#[derive(Clone, Debug, PartialEq)]
pub enum SourceKind {
    SystemOutput { deviceId: Option<String> },
    Microphone { deviceId: Option<String> },
    Process { pid: u32 },
}

#[derive(Default)]
pub struct Counters {
    pub packets: AtomicU64,
    pub silentPackets: AtomicU64,
    pub discontinuities: AtomicU64,
    pub timestampErrors: AtomicU64,
    pub frames: AtomicU64,
    pub errors: AtomicU64,
    pub opens: AtomicU64,
    pub maxLateHns: AtomicI64,
    pub minLateHns: AtomicI64,
}

pub struct SourceHandle {
    pub kind: SourceKind,
    pub gain: f32,
    pub label: Mutex<String>,
    pub fifo: Mutex<SourceFifo>,
    pub control: Event,
    pub stop: AtomicBool,
    pub reopen: AtomicBool,
    pub active: AtomicBool,
    pub finished: AtomicBool,
    pub finishedHns: AtomicI64,
    pub openedDevice: Mutex<String>,
    pub lastError: Mutex<String>,
    pub counters: Counters,
}

impl SourceHandle {
    pub fn new(kind: SourceKind, gain: f32, label: String) -> anyhow::Result<Self> {
        let counters = Counters::default();
        counters.minLateHns.store(i64::MAX, Ordering::Relaxed);
        let gain = if gain.is_finite() { gain.clamp(0.0, 16.0) } else { 1.0 };
        Ok(Self {
            kind,
            gain,
            label: Mutex::new(label),
            fifo: Mutex::new(SourceFifo::new(48_000)),
            control: Event::new(false)?,
            stop: AtomicBool::new(false),
            reopen: AtomicBool::new(false),
            active: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            finishedHns: AtomicI64::new(0),
            openedDevice: Mutex::new(String::new()),
            lastError: Mutex::new(String::new()),
            counters,
        })
    }

    pub fn requestStop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.control.set();
    }

    pub fn requestReopen(&self) {
        self.reopen.store(true, Ordering::SeqCst);
        self.control.set();
    }

    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn markFinished(&self) {
        self.active.store(false, Ordering::SeqCst);
        self.finishedHns.store(lance_ipc::time::nowHns(), Ordering::SeqCst);
        self.finished.store(true, Ordering::SeqCst);
    }

    pub fn noteLateness(&self, lateHns: i64) {
        self.counters.maxLateHns.fetch_max(lateHns, Ordering::Relaxed);
        self.counters.minLateHns.fetch_min(lateHns, Ordering::Relaxed);
    }
}
