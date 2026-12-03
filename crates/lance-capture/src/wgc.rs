use anyhow::{Context, Result, bail};
use lance_ipc::time::nowHns;
use windows::Foundation::Metadata::ApiInformation;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess, GraphicsCaptureAccessKind, GraphicsCaptureDirtyRegionMode, GraphicsCaptureItem,
    GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus;
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Device, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Com::IAgileObject;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{HSTRING, Interface};

use crate::duplication::SourceFrame;
use crate::monitors::{ColorWatch, OutputEntry, outputIsHdr};
use crate::util::Rotation;
use crate::{SourceStats, WgcFormat};

const sessionTypeName: &str = "Windows.Graphics.Capture.GraphicsCaptureSession";

struct AgileDevice(IDirect3DDevice);

unsafe impl Send for AgileDevice {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WgcConfig {
    pub format: WgcFormat,
    pub buffers: u32,
    pub freeThreaded: bool,
    pub borderless: bool,
    pub dirtyRegions: bool,
    pub cursor: bool,
    pub window: Option<isize>,
}

pub(crate) struct WgcSource {
    item: GraphicsCaptureItem,
    framePool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    winrtDevice: AgileDevice,
    poolSize: SizeInt32,
    pixelFormat: DirectXPixelFormat,
    buffers: i32,
    hdr: bool,
    autoFormat: bool,
    formatStale: bool,
    deviceName: String,
    whiteScale: f32,
    color: ColorWatch,
    held: Option<Direct3D11CaptureFrame>,
    borderAccess: String,
    borderRequired: Option<bool>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
    closedToken: Option<i64>,
    generation: u64,
    pub stats: SourceStats,
}

fn accessName(status: AppCapabilityAccessStatus) -> String {
    match status {
        AppCapabilityAccessStatus::Allowed => "Allowed".into(),
        AppCapabilityAccessStatus::DeniedBySystem => "DeniedBySystem".into(),
        AppCapabilityAccessStatus::NotDeclaredByApp => "NotDeclaredByApp".into(),
        AppCapabilityAccessStatus::DeniedByUser => "DeniedByUser".into(),
        AppCapabilityAccessStatus::UserPromptRequired => "UserPromptRequired".into(),
        other => format!("Unknown({})", other.0),
    }
}

fn requestBorderless() -> String {
    match GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless).and_then(|op| op.join()) {
        Ok(status) => accessName(status),
        Err(e) => format!("error {:#x}", e.code().0),
    }
}

pub(crate) fn propertyPresent(name: &str) -> bool {
    ApiInformation::IsPropertyPresent(&HSTRING::from(sessionTypeName), &HSTRING::from(name)).unwrap_or(false)
}

pub(crate) fn isSupported() -> bool {
    GraphicsCaptureSession::IsSupported().unwrap_or(false)
}

impl WgcSource {
    pub fn new(device: &ID3D11Device, entry: &OutputEntry, config: &WgcConfig) -> Result<Self> {
        if !isSupported() {
            bail!("Windows Graphics Capture is not supported on this system");
        }
        let hdr = match config.format {
            WgcFormat::Auto => outputIsHdr(entry),
            WgcFormat::Bgra8 => false,
            WgcFormat::Fp16 => true,
        };
        let pixelFormat = if hdr { DirectXPixelFormat::R16G16B16A16Float } else { DirectXPixelFormat::B8G8R8A8UIntNormalized };
        let buffers = config.buffers.clamp(1, 8) as i32;
        let dxgiDevice: IDXGIDevice = device.cast().context("IDXGIDevice")?;
        let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgiDevice) }.context("CreateDirect3D11DeviceFromDXGIDevice")?;
        inspectable.cast::<IAgileObject>().context("WinRT Direct3D device is not agile")?;
        let winrtDevice: IDirect3DDevice = inspectable.cast()?;
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().context("IGraphicsCaptureItemInterop")?;
        let item: GraphicsCaptureItem = match config.window {
            Some(hwnd) => unsafe { interop.CreateForWindow(windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void)) }.with_context(|| format!("CreateForWindow({hwnd:#x})"))?,
            None => unsafe { interop.CreateForMonitor(entry.desc.Monitor) }.with_context(|| format!("CreateForMonitor({})", entry.deviceName))?,
        };
        let poolSize = item.Size().context("GraphicsCaptureItem.Size")?;
        let framePool = if config.freeThreaded {
            Direct3D11CaptureFramePool::CreateFreeThreaded(&winrtDevice, pixelFormat, buffers, poolSize).context("CreateFreeThreaded")?
        } else {
            Direct3D11CaptureFramePool::Create(&winrtDevice, pixelFormat, buffers, poolSize).context("Direct3D11CaptureFramePool.Create")?
        };
        let session = framePool.CreateCaptureSession(&item).context("CreateCaptureSession")?;
        if let Err(e) = session.SetIsCursorCaptureEnabled(config.cursor) {
            log::warn!("IsCursorCaptureEnabled unavailable: {e}");
        }
        let borderAccess = if config.borderless { requestBorderless() } else { "not requested".into() };
        if config.borderless && let Err(e) = session.SetIsBorderRequired(false) {
            log::warn!("IsBorderRequired unavailable: {e}");
        }
        let borderRequired = session.IsBorderRequired().ok();
        let mut dirtyRegionMode = None;
        if config.dirtyRegions && propertyPresent("DirtyRegionMode") && session.SetDirtyRegionMode(GraphicsCaptureDirtyRegionMode::ReportOnly).is_ok() {
            dirtyRegionMode = session.DirtyRegionMode().ok().map(|m| m.0);
        }
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = closed.clone();
        let handler = windows::Foundation::TypedEventHandler::<GraphicsCaptureItem, windows::core::IInspectable>::new(move |_, _| {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        });
        let closedToken = item.Closed(&handler).ok();
        log::info!("wgc on {}: format {}, buffers {buffers}, freeThreaded {}, borderless access {borderAccess}, IsBorderRequired {borderRequired:?}, dirtyRegionMode {dirtyRegionMode:?}", entry.deviceName, if hdr { "FP16 scRGB" } else { "BGRA8" }, config.freeThreaded);
        session.StartCapture().context("StartCapture")?;
        let color = ColorWatch::new(&entry.deviceName, nowHns());
        let whiteScale = if hdr { color.current().whiteScale } else { 1.0 };
        Ok(Self {
            item,
            framePool,
            session,
            winrtDevice: AgileDevice(winrtDevice),
            poolSize,
            pixelFormat,
            buffers,
            hdr,
            autoFormat: config.format == WgcFormat::Auto,
            formatStale: false,
            deviceName: entry.deviceName.clone(),
            whiteScale,
            color,
            held: None,
            borderAccess,
            borderRequired,
            closed,
            closedToken,
            generation: 0,
            stats: SourceStats::default(),
        })
    }

    pub fn methodName(&self) -> String {
        let format = if self.hdr { "FP16 HDR tone-mapped to SDR" } else { "BGRA8" };
        let border = match (self.borderAccess.as_str(), self.borderRequired) {
            ("Allowed", Some(false)) => "no border".to_string(),
            (access, required) => format!("border access {access}, IsBorderRequired {required:?}"),
        };
        format!("Windows Graphics Capture ({format}, {} buffer{}, {border})", self.buffers, if self.buffers == 1 { "" } else { "s" })
    }

    pub fn borderInfo(&self) -> (String, Option<bool>) {
        (self.borderAccess.clone(), self.borderRequired)
    }

    pub fn borderHidden(&self) -> bool {
        self.borderAccess == "Allowed" && self.borderRequired == Some(false)
    }

    pub fn initialSize(&self) -> (u32, u32) {
        (self.poolSize.Width.max(0) as u32, self.poolSize.Height.max(0) as u32)
    }

    pub fn formatStale(&self) -> bool {
        self.formatStale
    }

    pub fn isClosed(&self) -> bool {
        self.closed.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn simulateClose(&self) {
        self.closed.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn waitFirst(&mut self, timeoutMs: u32) -> Result<Option<SourceFrame>> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeoutMs as u64);
        loop {
            if let Some(frame) = self.acquire()? {
                return Ok(Some(frame));
            }
            if std::time::Instant::now() >= deadline {
                return Ok(None);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn refreshColor(&mut self) {
        let Some(color) = self.color.poll(nowHns()) else { return };
        if self.hdr {
            self.whiteScale = color.whiteScale;
        }
        if self.autoFormat && !self.formatStale && color.hdr.is_some_and(|hdr| hdr != self.hdr) {
            log::info!("{} turned HDR {}; recreating the capture in the matching format", self.deviceName, if self.hdr { "off" } else { "on" });
            self.formatStale = true;
        }
    }

    pub fn acquire(&mut self) -> Result<Option<SourceFrame>> {
        let mut newest: Option<Direct3D11CaptureFrame> = None;
        while let Ok(frame) = self.framePool.TryGetNextFrame() {
            self.stats.arrived += 1;
            if let Some(stale) = newest.replace(frame) {
                self.stats.skipped += 1;
                let _ = stale.Close();
            }
        }
        let Some(frame) = newest else { return Ok(None) };
        let content = match frame.ContentSize() {
            Ok(size) => size,
            Err(e) => {
                let _ = frame.Close();
                return Err(e).context("ContentSize");
            }
        };
        if let Ok(time) = frame.SystemRelativeTime() {
            let age = nowHns() - time.duration;
            if (0..10_000_000).contains(&age) {
                self.stats.ageSamples += 1;
                self.stats.ageSumHns += age;
                self.stats.ageMaxHns = self.stats.ageMaxHns.max(age);
            }
        }
        let texture = match frame.Surface().and_then(|s| s.cast::<IDirect3DDxgiInterfaceAccess>()).and_then(|a| unsafe { a.GetInterface::<ID3D11Texture2D>() }) {
            Ok(texture) => texture,
            Err(e) => {
                let _ = frame.Close();
                return Err(e).context("frame surface");
            }
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        if desc.Width as i32 != self.poolSize.Width || desc.Height as i32 != self.poolSize.Height {
            log::debug!("dropping wgc frame on a {}x{} surface from before the pool was resized to {}x{}", desc.Width, desc.Height, self.poolSize.Width, self.poolSize.Height);
            self.stats.skipped += 1;
            let _ = frame.Close();
            return Ok(None);
        }
        if content.Width != self.poolSize.Width || content.Height != self.poolSize.Height {
            let _ = frame.Close();
            if content.Width > 0 && content.Height > 0 {
                log::info!("wgc content size changed to {}x{}", content.Width, content.Height);
                self.framePool.Recreate(&self.winrtDevice.0, self.pixelFormat, self.buffers, content).context("Recreate")?;
                self.poolSize = content;
                self.generation += 1;
            }
            return Ok(None);
        }
        self.held = Some(frame);
        self.refreshColor();
        Ok(Some(SourceFrame { texture, width: content.Width as u32, height: content.Height as u32, hdr: self.hdr, whiteScale: self.whiteScale, rotation: Rotation::Identity, generation: self.generation }))
    }

    pub fn release(&mut self) {
        if let Some(frame) = self.held.take() {
            let _ = frame.Close();
        }
    }
}

impl Drop for WgcSource {
    fn drop(&mut self) {
        self.release();
        if let Some(token) = self.closedToken.take() {
            let _ = self.item.RemoveClosed(token);
        }
        let _ = self.session.Close();
        let _ = self.framePool.Close();
    }
}
