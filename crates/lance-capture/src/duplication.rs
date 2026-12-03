use anyhow::{Context, Result, bail};
use windows::Win32::Foundation::{E_ACCESSDENIED, LUID};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT};
use windows::Win32::Graphics::Dxgi::{
    DXGI_ERROR_ACCESS_DENIED, DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_INVALID_CALL, DXGI_ERROR_NOT_CURRENTLY_AVAILABLE, DXGI_ERROR_SESSION_DISCONNECTED,
    DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIOutput, IDXGIOutput1, IDXGIOutput5, IDXGIOutputDuplication, IDXGIResource,
};
use windows::core::{HRESULT, Interface};

use crate::DdaFormats;
use crate::monitors::{ColorWatch, OutputEntry, findOutput};
use crate::util::{DpiScope, Rotation};

const minBackoffHns: i64 = 1_000_000;
const maxBackoffHns: i64 = 10_000_000;

pub(crate) struct SourceFrame {
    pub texture: ID3D11Texture2D,
    pub width: u32,
    pub height: u32,
    pub hdr: bool,
    pub whiteScale: f32,
    pub rotation: Rotation,
    pub generation: u64,
}

pub(crate) struct DuplicationSource {
    device: ID3D11Device,
    formats: DdaFormats,
    deviceName: String,
    adapterLuid: LUID,
    duplication: Option<IDXGIOutputDuplication>,
    usesDuplicate1: bool,
    held: bool,
    forceNext: bool,
    lostSinceHns: Option<i64>,
    retryAtHns: i64,
    backoffHns: i64,
    lastFailure: HRESULT,
    warnedFormat: bool,
    hdrSeen: bool,
    lastHdr: bool,
    whiteScale: f32,
    color: ColorWatch,
    rotation: Rotation,
    pub recoveries: u64,
    generation: u64,
    info: DXGI_OUTDUPL_FRAME_INFO,
}

fn isTransient(code: HRESULT) -> bool {
    [DXGI_ERROR_ACCESS_LOST, DXGI_ERROR_ACCESS_DENIED, E_ACCESSDENIED, DXGI_ERROR_NOT_CURRENTLY_AVAILABLE, DXGI_ERROR_SESSION_DISCONNECTED, DXGI_ERROR_INVALID_CALL].contains(&code)
}

fn duplicate(output: &IDXGIOutput, device: &ID3D11Device, formats: DdaFormats) -> windows::core::Result<(IDXGIOutputDuplication, bool)> {
    let _dpi = DpiScope::perMonitor();
    let list: &[_] = match formats {
        DdaFormats::Both => &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM],
        DdaFormats::Bgra8 => &[DXGI_FORMAT_B8G8R8A8_UNORM],
        DdaFormats::Fp16 => &[DXGI_FORMAT_R16G16B16A16_FLOAT],
    };
    if let Ok(output5) = output.cast::<IDXGIOutput5>() {
        match unsafe { output5.DuplicateOutput1(device, 0, list) } {
            Ok(duplication) => return Ok((duplication, true)),
            Err(e) if isTransient(e.code()) => return Err(e),
            Err(e) => log::debug!("DuplicateOutput1 failed ({:#x}), falling back to DuplicateOutput", e.code().0),
        }
    }
    let output1: IDXGIOutput1 = output.cast()?;
    Ok((unsafe { output1.DuplicateOutput(device) }?, false))
}

impl DuplicationSource {
    pub fn new(device: &ID3D11Device, entry: &OutputEntry, formats: DdaFormats) -> Result<Self> {
        let mut source = Self {
            device: device.clone(),
            formats,
            deviceName: entry.deviceName.clone(),
            adapterLuid: entry.adapterLuid(),
            duplication: None,
            usesDuplicate1: false,
            held: false,
            forceNext: true,
            lostSinceHns: None,
            retryAtHns: 0,
            backoffHns: minBackoffHns,
            lastFailure: HRESULT(0),
            warnedFormat: false,
            hdrSeen: false,
            lastHdr: false,
            whiteScale: 1.0,
            color: ColorWatch::new(&entry.deviceName, lance_ipc::time::nowHns()),
            rotation: Rotation::fromDxgi(entry.desc.Rotation),
            recoveries: 0,
            generation: 0,
            info: DXGI_OUTDUPL_FRAME_INFO::default(),
        };
        match duplicate(&entry.output, device, formats) {
            Ok((duplication, one)) => {
                source.rotation = Rotation::fromDxgi(unsafe { duplication.GetDesc() }.Rotation);
                source.duplication = Some(duplication);
                source.usesDuplicate1 = one;
            }
            Err(e) if isTransient(e.code()) => {
                log::warn!("desktop duplication of {} not available yet ({e}); will retry", source.deviceName);
                let now = lance_ipc::time::nowHns();
                source.lostSinceHns = Some(now);
                source.retryAtHns = now + minBackoffHns;
            }
            Err(e) => return Err(e).with_context(|| format!("DuplicateOutput on {}", entry.deviceName)),
        }
        Ok(source)
    }

    pub fn methodName(&self) -> String {
        let api = if self.usesDuplicate1 { "DuplicateOutput1" } else { "DuplicateOutput" };
        let hdr = if self.hdrSeen { ", HDR desktop FP16 tone-mapped to SDR" } else { "" };
        format!("DXGI Desktop Duplication ({api}{hdr})")
    }

    pub fn rotation(&self) -> Rotation {
        self.rotation
    }

    pub fn lostSinceHns(&self) -> Option<i64> {
        self.lostSinceHns
    }

    pub fn waitFirst(&mut self, timeoutMs: u32) -> Result<Option<SourceFrame>> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeoutMs as u64);
        loop {
            let Some(duplication) = self.duplication.clone() else { return Ok(None) };
            let remaining = deadline.saturating_duration_since(std::time::Instant::now()).as_millis() as u32;
            let mut resource: Option<IDXGIResource> = None;
            match unsafe { duplication.AcquireNextFrame(remaining, &mut self.info, &mut resource) } {
                Ok(()) => {
                    self.held = true;
                    if let Some(frame) = self.takeFrame(resource)? {
                        return Ok(Some(frame));
                    }
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                Err(e) => {
                    self.lose(lance_ipc::time::nowHns(), e.code())?;
                    return Ok(None);
                }
            }
            if remaining == 0 {
                return Ok(None);
            }
        }
    }

    fn takeFrame(&mut self, resource: Option<IDXGIResource>) -> Result<Option<SourceFrame>> {
        let texture = match resource.map(|r| r.cast::<ID3D11Texture2D>()) {
            Some(Ok(texture)) => texture,
            _ => {
                self.release();
                return Ok(None);
            }
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let hdr = desc.Format == DXGI_FORMAT_R16G16B16A16_FLOAT;
        if !hdr && desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            if !self.warnedFormat {
                log::warn!("skipping desktop duplication frame in unsupported format {}", desc.Format.0);
                self.warnedFormat = true;
            }
            self.release();
            return Ok(None);
        }
        let now = lance_ipc::time::nowHns();
        let polled = self.color.poll(now);
        if hdr && (polled.is_some() || !self.lastHdr) {
            let scale = polled.unwrap_or_else(|| self.color.refresh(now)).whiteScale;
            if scale != self.whiteScale || !self.lastHdr {
                log::info!("{} is an HDR/advanced-color desktop; SDR white = {:.0} nits", self.deviceName, 80.0 / scale);
            }
            self.whiteScale = scale;
            self.hdrSeen = true;
        }
        self.lastHdr = hdr;
        self.forceNext = false;
        self.backoffHns = minBackoffHns;
        self.lostSinceHns = None;
        Ok(Some(SourceFrame { texture, width: desc.Width, height: desc.Height, hdr, whiteScale: self.whiteScale, rotation: self.rotation, generation: self.generation }))
    }

    pub fn acquire(&mut self, nowHns: i64) -> Result<Option<SourceFrame>> {
        if self.duplication.is_none() && !self.tryRecreate(nowHns) {
            return Ok(None);
        }
        let Some(duplication) = self.duplication.as_ref() else { return Ok(None) };
        let mut resource: Option<IDXGIResource> = None;
        match unsafe { duplication.AcquireNextFrame(0, &mut self.info, &mut resource) } {
            Ok(()) => {
                self.held = true;
                if self.info.LastPresentTime != 0 || self.info.AccumulatedFrames > 0 || self.forceNext {
                    return self.takeFrame(resource);
                }
                self.release();
                Ok(None)
            }
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => Ok(None),
            Err(e) => {
                self.lose(nowHns, e.code())?;
                Ok(None)
            }
        }
    }

    pub fn release(&mut self) {
        if self.held {
            self.held = false;
            if let Some(duplication) = &self.duplication {
                let _ = unsafe { duplication.ReleaseFrame() };
            }
        }
    }

    pub fn simulateLoss(&mut self) -> Result<()> {
        self.release();
        self.lose(lance_ipc::time::nowHns(), DXGI_ERROR_ACCESS_LOST)
    }

    fn lose(&mut self, nowHns: i64, code: HRESULT) -> Result<()> {
        self.held = false;
        self.duplication = None;
        if let Err(e) = unsafe { self.device.GetDeviceRemovedReason() } {
            bail!("d3d11 device removed during capture: {e}");
        }
        if self.lostSinceHns.is_none() {
            log::warn!("desktop duplication of {} lost ({:#x}); recreating", self.deviceName, code.0);
            self.lostSinceHns = Some(nowHns);
        } else {
            log::debug!("desktop duplication of {} lost again ({:#x})", self.deviceName, code.0);
        }
        self.retryAtHns = nowHns + self.backoffHns;
        self.backoffHns = (self.backoffHns * 2).min(maxBackoffHns);
        Ok(())
    }

    fn tryRecreate(&mut self, nowHns: i64) -> bool {
        if nowHns < self.retryAtHns {
            return false;
        }
        match self.recreate() {
            Ok(()) => {
                self.recoveries += 1;
                self.forceNext = true;
                self.lastFailure = HRESULT(0);
                log::info!("desktop duplication of {} recreated ({})", self.deviceName, self.methodName());
                true
            }
            Err(e) => {
                let code = e.downcast_ref::<windows::core::Error>().map(|w| w.code()).unwrap_or(HRESULT(-1));
                if code != self.lastFailure {
                    log::warn!("recreating desktop duplication of {} failed: {e:#}", self.deviceName);
                    self.lastFailure = code;
                }
                self.retryAtHns = nowHns + self.backoffHns;
                self.backoffHns = (self.backoffHns * 2).min(maxBackoffHns);
                false
            }
        }
    }

    fn recreate(&mut self) -> Result<()> {
        let entry = findOutput(&self.deviceName)?;
        let luid = entry.adapterLuid();
        if luid.LowPart != self.adapterLuid.LowPart || luid.HighPart != self.adapterLuid.HighPart {
            bail!("{} is now driven by another adapter", self.deviceName);
        }
        let (duplication, one) = duplicate(&entry.output, &self.device, self.formats)?;
        self.rotation = Rotation::fromDxgi(unsafe { duplication.GetDesc() }.Rotation);
        self.lastHdr = false;
        self.duplication = Some(duplication);
        self.usesDuplicate1 = one;
        self.generation += 1;
        Ok(())
    }
}

impl Drop for DuplicationSource {
    fn drop(&mut self) {
        self.release();
    }
}
