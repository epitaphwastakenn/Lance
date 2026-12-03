mod convert;
mod device;
mod duplication;
mod hdr;
mod monitors;
mod pacer;
mod util;
mod wgc;

use anyhow::{Result, bail};
use lance_ipc::CaptureMethod;
use lance_ipc::time::nowHns;
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D};
use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

use crate::convert::{Converter, poolSize};
use crate::duplication::{DuplicationSource, SourceFrame};
use crate::pacer::Pacer;
use crate::util::Rotation;
use crate::wgc::{WgcConfig, WgcSource};

pub use monitors::listMonitors;

pub fn raiseThreadPriority() -> bool {
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) }.is_ok()
}

#[doc(hidden)]
pub fn debugProbe() -> String {
    let props = ["IsCursorCaptureEnabled", "IsBorderRequired", "DirtyRegionMode", "MinUpdateInterval", "IncludeSecondaryWindows"];
    let present: Vec<String> = props.iter().map(|p| format!("{p}={}", wgc::propertyPresent(p))).collect();
    format!("wgc supported={} {}", wgc::isSupported(), present.join(" "))
}

const blackAfterLossHns: i64 = 20_000_000;
const firstFrameTimeoutMs: u32 = 500;
const minRetryHns: i64 = 1_000_000;
const maxRetryHns: i64 = 10_000_000;
const maxConvertFailures: u32 = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSettings {
    pub monitorId: String,
    pub method: CaptureMethod,
    pub fps: u32,
    pub outputHeight: u32,
    pub captureCursor: bool,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self { monitorId: String::new(), method: CaptureMethod::Auto, fps: 60, outputHeight: 0, captureCursor: false }
    }
}

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub texture: ID3D11Texture2D,
    pub poolIndex: usize,
    pub ptsHns: i64,
    pub isRepeat: bool,
}

#[derive(Debug, Clone)]
pub enum CaptureEvent {
    Frame(CapturedFrame),
    FormatChanged { width: u32, height: u32 },
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WgcFormat { Auto, Bgra8, Fp16 }

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DdaFormats { Both, Bgra8, Fp16 }

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureTuning {
    pub wgcFormat: WgcFormat,
    pub wgcBuffers: u32,
    pub wgcFreeThreaded: bool,
    pub wgcBorderless: bool,
    pub wgcDirtyRegions: bool,
    pub ddaFormats: DdaFormats,
    pub ddaAcquireEvery: u32,
    pub wgcWindow: Option<isize>,
    pub skipConvert: bool,
    pub boostThread: bool,
}

impl Default for CaptureTuning {
    fn default() -> Self {
        Self { wgcFormat: WgcFormat::Auto, wgcBuffers: 1, wgcFreeThreaded: true, wgcBorderless: true, wgcDirtyRegions: false, ddaFormats: DdaFormats::Both, ddaAcquireEvery: 1, wgcWindow: None, skipConvert: false, boostThread: true }
    }
}

#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceStats {
    pub arrived: u64,
    pub skipped: u64,
    pub ageSamples: u64,
    pub ageSumHns: i64,
    pub ageMaxHns: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptureStats {
    pub framesOut: u64,
    pub newFrames: u64,
    pub repeatedFrames: u64,
    pub lateTicks: u64,
    pub recoveries: u64,
}

enum Backend {
    Duplication(DuplicationSource),
    Wgc(WgcSource),
}

impl Backend {
    fn acquire(&mut self, nowHns: i64) -> Result<Option<SourceFrame>> {
        match self {
            Backend::Duplication(d) => d.acquire(nowHns),
            Backend::Wgc(w) => w.acquire(),
        }
    }

    fn waitFirst(&mut self, timeoutMs: u32) -> Result<Option<SourceFrame>> {
        match self {
            Backend::Duplication(d) => d.waitFirst(timeoutMs),
            Backend::Wgc(w) => w.waitFirst(timeoutMs),
        }
    }

    fn release(&mut self) {
        match self {
            Backend::Duplication(d) => d.release(),
            Backend::Wgc(w) => w.release(),
        }
    }

    fn recoveries(&self) -> u64 {
        match self {
            Backend::Duplication(d) => d.recoveries,
            Backend::Wgc(_) => 0,
        }
    }

    fn methodName(&self) -> String {
        match self {
            Backend::Duplication(d) => d.methodName(),
            Backend::Wgc(w) => w.methodName(),
        }
    }
}

pub struct Capture {
    backend: Backend,
    wgcConfig: WgcConfig,
    wgcLostSinceHns: Option<i64>,
    wgcRetryAtHns: i64,
    wgcBackoffHns: i64,
    wgcRecoveries: u64,
    converter: Converter,
    pacer: Pacer,
    device: ID3D11Device,
    _context: ID3D11DeviceContext,
    monitorId: String,
    nextIndex: usize,
    lastIndex: Option<usize>,
    lastEmitted: bool,
    showingBlack: bool,
    sourceGeneration: u64,
    pending: Option<CapturedFrame>,
    pendingFormat: Option<(u32, u32)>,
    convertFailures: u32,
    stats: CaptureStats,
    ddaAcquireEvery: u64,
    ticks: u64,
    skipConvert: bool,
    boostThread: bool,
    boostedThread: u32,
}

impl Capture {
    pub fn new(settings: &CaptureSettings) -> Result<Self> {
        Self::newTuned(settings, &CaptureTuning::default())
    }

    #[doc(hidden)]
    pub fn newTuned(settings: &CaptureSettings, tuning: &CaptureTuning) -> Result<Self> {
        if settings.fps == 0 || settings.fps > 1000 {
            bail!("invalid capture fps {}", settings.fps);
        }
        let entry = monitors::findOutput(&settings.monitorId)?;
        let (device, context) = device::createDevice(&entry.adapter)?;
        let wgcConfig = WgcConfig { format: tuning.wgcFormat, buffers: tuning.wgcBuffers, freeThreaded: tuning.wgcFreeThreaded, borderless: tuning.wgcBorderless, dirtyRegions: tuning.wgcDirtyRegions, cursor: settings.captureCursor, window: tuning.wgcWindow };
        let backend = match settings.method {
            CaptureMethod::Duplication => Backend::Duplication(DuplicationSource::new(&device, &entry, tuning.ddaFormats)?),
            CaptureMethod::Wgc => Backend::Wgc(WgcSource::new(&device, &entry, &wgcConfig)?),
            CaptureMethod::Auto => match WgcSource::new(&device, &entry, &wgcConfig) {
                Ok(wgc) if wgc.borderHidden() => Backend::Wgc(wgc),
                Ok(wgc) => {
                    log::warn!("auto capture: {} cannot hide the capture border ({:?}); using desktop duplication", wgc.methodName(), wgc.borderInfo());
                    drop(wgc);
                    Backend::Duplication(DuplicationSource::new(&device, &entry, tuning.ddaFormats)?)
                }
                Err(e) => {
                    log::warn!("auto capture: Windows Graphics Capture unavailable ({e:#}); using desktop duplication");
                    Backend::Duplication(DuplicationSource::new(&device, &entry, tuning.ddaFormats)?)
                }
            },
        };
        let (sourceSize, rotation) = match &backend {
            Backend::Wgc(w) => (w.initialSize(), Rotation::Identity),
            Backend::Duplication(d) => (d.rotation().apply(entry.size()), d.rotation()),
        };
        if settings.captureCursor && !matches!(backend, Backend::Wgc(_)) {
            log::info!("captureCursor is not implemented for desktop duplication; the cursor is not drawn");
        }
        let converter = Converter::new(&device, &context, settings.fps, sourceSize, rotation, settings.outputHeight)?;
        let pacer = Pacer::new(settings.fps)?;
        let mut capture = Self {
            backend,
            wgcConfig,
            wgcLostSinceHns: None,
            wgcRetryAtHns: 0,
            wgcBackoffHns: minRetryHns,
            wgcRecoveries: 0,
            converter,
            pacer,
            device,
            _context: context,
            monitorId: entry.deviceName.clone(),
            nextIndex: 0,
            lastIndex: None,
            lastEmitted: false,
            showingBlack: false,
            sourceGeneration: 0,
            pending: None,
            pendingFormat: None,
            convertFailures: 0,
            stats: CaptureStats::default(),
            ddaAcquireEvery: tuning.ddaAcquireEvery.max(1) as u64,
            ticks: 0,
            skipConvert: tuning.skipConvert,
            boostThread: tuning.boostThread,
            boostedThread: 0,
        };
        if let Some(source) = capture.backend.waitFirst(firstFrameTimeoutMs)? {
            let result = capture.convert(&source);
            capture.backend.release();
            result?;
        }
        capture.pendingFormat = None;
        log::info!("capture of {} via {} at {} fps, {}x{} {:?} -> {}x{}", capture.monitorId, capture.methodName(), settings.fps, capture.converter.inputSize().0, capture.converter.inputSize().1, capture.converter.rotation(), capture.outputSize().0, capture.outputSize().1);
        Ok(capture)
    }

    pub fn device(&self) -> ID3D11Device {
        self.device.clone()
    }

    pub fn outputSize(&self) -> (u32, u32) {
        self.converter.outputSize()
    }

    pub fn methodName(&self) -> String {
        self.backend.methodName()
    }

    pub fn monitorId(&self) -> &str {
        &self.monitorId
    }

    pub fn periodHns(&self) -> i64 {
        self.pacer.periodHns()
    }

    pub fn wgcBorder(&self) -> Option<(String, Option<bool>)> {
        match &self.backend {
            Backend::Wgc(w) => Some(w.borderInfo()),
            Backend::Duplication(_) => None,
        }
    }

    #[doc(hidden)]
    pub fn debugSimulateAccessLost(&mut self) -> Result<()> {
        match &mut self.backend {
            Backend::Duplication(d) => d.simulateLoss(),
            Backend::Wgc(w) => {
                w.simulateClose();
                Ok(())
            }
        }
    }

    #[doc(hidden)]
    pub fn sourceStats(&self) -> SourceStats {
        match &self.backend {
            Backend::Wgc(w) => w.stats,
            Backend::Duplication(_) => SourceStats::default(),
        }
    }

    pub fn stats(&self) -> CaptureStats {
        CaptureStats { lateTicks: self.pacer.lateTicks, recoveries: self.backend.recoveries() + self.wgcRecoveries, ..self.stats }
    }

    fn lostSinceHns(&self) -> Option<i64> {
        match &self.backend {
            Backend::Duplication(d) => d.lostSinceHns(),
            Backend::Wgc(_) => self.wgcLostSinceHns,
        }
    }

    fn maintainWgc(&mut self, now: i64) {
        let Backend::Wgc(source) = &self.backend else { return };
        let closed = source.isClosed();
        if !closed && !source.formatStale() {
            return;
        }
        if closed && self.wgcLostSinceHns.is_none() {
            log::warn!("capture item for {} closed; recreating", self.monitorId);
            self.wgcLostSinceHns = Some(now);
            self.wgcRetryAtHns = now;
        }
        if now < self.wgcRetryAtHns {
            return;
        }
        match monitors::findOutput(&self.monitorId).and_then(|entry| WgcSource::new(&self.device, &entry, &self.wgcConfig)) {
            Ok(source) => {
                self.backend = Backend::Wgc(source);
                self.converter.forgetSources();
                self.wgcRecoveries += 1;
                self.wgcLostSinceHns = None;
                self.wgcBackoffHns = minRetryHns;
                log::info!("capture of {} recreated ({})", self.monitorId, self.backend.methodName());
            }
            Err(e) => {
                log::debug!("recreating capture of {} failed: {e:#}", self.monitorId);
                self.wgcRetryAtHns = now + self.wgcBackoffHns;
                self.wgcBackoffHns = (self.wgcBackoffHns * 2).min(maxRetryHns);
            }
        }
    }

    fn convert(&mut self, source: &SourceFrame) -> Result<()> {
        if source.generation != self.sourceGeneration {
            self.converter.forgetSources();
            self.sourceGeneration = source.generation;
        }
        let input = (source.width, source.height);
        if input != self.converter.inputSize() || source.rotation != self.converter.rotation() {
            let changed = self.converter.configure(input, source.rotation)?;
            let output = self.converter.outputSize();
            log::info!("capture source changed to {}x{} {:?} (output {}x{})", input.0, input.1, source.rotation, output.0, output.1);
            if changed {
                self.nextIndex = 0;
                self.lastIndex = None;
                self.pendingFormat = Some(output);
            }
        }
        let index = self.nextIndex;
        if source.hdr {
            self.converter.bltHdr(&source.texture, source.whiteScale, index)?;
        } else {
            self.converter.blt(&source.texture, index)?;
        }
        self.nextIndex = (index + 1) % poolSize;
        self.lastIndex = Some(index);
        self.lastEmitted = false;
        self.showingBlack = false;
        Ok(())
    }

    fn convertBlack(&mut self) -> Result<()> {
        let index = self.nextIndex;
        self.converter.bltBlack(index)?;
        self.nextIndex = (index + 1) % poolSize;
        self.lastIndex = Some(index);
        self.lastEmitted = false;
        self.showingBlack = true;
        Ok(())
    }

    fn frame(&mut self, index: usize, ptsHns: i64) -> CapturedFrame {
        let isRepeat = self.lastEmitted;
        self.lastEmitted = true;
        CapturedFrame { texture: self.converter.texture(index), poolIndex: index, ptsHns, isRepeat }
    }

    fn emit(&mut self, frame: CapturedFrame) -> CaptureEvent {
        self.stats.framesOut += 1;
        if frame.isRepeat {
            self.stats.repeatedFrames += 1;
        } else {
            self.stats.newFrames += 1;
        }
        CaptureEvent::Frame(frame)
    }

    pub fn next(&mut self) -> Result<CaptureEvent> {
        if let Some(frame) = self.pending.take() {
            return Ok(self.emit(frame));
        }
        if self.boostThread {
            let thread = unsafe { GetCurrentThreadId() };
            if thread != self.boostedThread {
                self.boostedThread = thread;
                if !raiseThreadPriority() {
                    log::warn!("could not raise the capture thread priority");
                }
            }
        }
        let ptsHns = self.pacer.wait();
        let now = nowHns();
        self.ticks += 1;
        self.maintainWgc(now);
        let skip = matches!(self.backend, Backend::Duplication(_)) && !self.ticks.is_multiple_of(self.ddaAcquireEvery);
        let mut fresh = false;
        if !skip && let Some(source) = self.backend.acquire(now)? {
            if self.skipConvert && self.lastIndex.is_some() {
                self.backend.release();
                drop(source);
                self.lastEmitted = false;
                fresh = true;
            } else {
                let result = self.convert(&source);
                self.backend.release();
                drop(source);
                match result {
                    Ok(()) => {
                        self.convertFailures = 0;
                        fresh = true;
                    }
                    Err(e) => {
                        self.convertFailures += 1;
                        if self.convertFailures >= maxConvertFailures {
                            return Err(e.context(format!("{} capture conversions in a row failed", self.convertFailures)));
                        }
                        if self.convertFailures == 1 || self.convertFailures.is_multiple_of(30) {
                            log::warn!("capture conversion failed ({} in a row), repeating the last frame: {e:#}", self.convertFailures);
                        }
                    }
                }
            }
        }
        if !fresh {
            let lostTooLong = self.lostSinceHns().is_some_and(|since| now - since > blackAfterLossHns);
            if self.lastIndex.is_none() || (lostTooLong && !self.showingBlack) {
                self.convertBlack()?;
            }
        }
        let index = self.lastIndex.unwrap_or(0);
        let frame = self.frame(index, ptsHns);
        if let Some((width, height)) = self.pendingFormat.take() {
            self.pending = Some(frame);
            return Ok(CaptureEvent::FormatChanged { width, height });
        }
        Ok(self.emit(frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assertSend<T: Send>() {}

    #[test]
    fn publicTypesAreSend() {
        assertSend::<Capture>();
        assertSend::<CapturedFrame>();
        assertSend::<CaptureEvent>();
    }
}
