use crate::com::{self, waitAny, ComApartment, Event, MmcssGuard};
use crate::fifo::SourceFifo;
use crate::format::InputFormat;
use crate::source::{SourceHandle, SourceKind};
use anyhow::{bail, Context, Result};
use lance_ipc::time::nowHns;
use std::mem::ManuallyDrop;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoTaskMemFree, BLOB, CLSCTX_ALL};
use windows::Win32::System::Variant::VT_BLOB;
use windows_core::{implement, Interface, HRESULT};

const bufferHns: i64 = 2_000_000;
const fallbackPeriodHns: i64 = 100_000;
pub const targetRate: u32 = 48_000;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivationHandler {
    done: Arc<Event>,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivationHandler_Impl {
    fn ActivateCompleted(&self, _operation: windows_core::Ref<IActivateAudioInterfaceAsyncOperation>) -> windows_core::Result<()> {
        self.done.set();
        Ok(())
    }
}

pub fn activateProcessLoopback(pid: u32, cancel: HANDLE) -> Result<IAudioClient> {
    let params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE },
        },
    };
    let mut prop = ManuallyDrop::new(PROPVARIANT::default());
    unsafe {
        let inner = &mut *prop.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: &params as *const _ as *mut u8 };
    }
    let done = Arc::new(Event::new(true)?);
    let handler: IActivateAudioInterfaceCompletionHandler = ActivationHandler { done: done.clone() }.into();
    let operation = unsafe { ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*prop), &handler) }
        .context("ActivateAudioInterfaceAsync")?;
    match waitAny(&[done.handle(), cancel], 10_000) {
        Some(0) => {}
        Some(_) => bail!("cancelled"),
        None => bail!("process loopback activation timed out"),
    }
    let mut hr = HRESULT(0);
    let mut unknown = None;
    unsafe { operation.GetActivateResult(&mut hr, &mut unknown) }.context("GetActivateResult")?;
    hr.ok().context("process loopback activation")?;
    let client: IAudioClient = unknown.context("no interface")?.cast()?;
    Ok(client)
}

struct Opened {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    event: Event,
    format: InputFormat,
    stampShift: i64,
}

fn loopbackShift(client: &IAudioClient) -> i64 {
    let mut period = 0i64;
    match unsafe { client.GetDevicePeriod(Some(&mut period), None) } {
        Ok(()) if period > 0 => period,
        _ => fallbackPeriodHns,
    }
}

fn packetStamp(qpcPosition: u64, timestampError: bool, now: i64, durationHns: i64, stampShift: i64) -> i64 {
    if timestampError { now - durationHns } else { qpcPosition as i64 - stampShift }
}

fn initialize(client: &IAudioClient, flags: u32, format: *const WAVEFORMATEX) -> Result<(IAudioCaptureClient, Event)> {
    unsafe {
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, bufferHns, 0, format, None).context("IAudioClient::Initialize")?;
        let event = Event::new(false)?;
        client.SetEventHandle(event.handle()).context("SetEventHandle")?;
        let capture: IAudioCaptureClient = client.GetService().context("IAudioCaptureClient")?;
        Ok((capture, event))
    }
}

fn openDevice(device: &IMMDevice, loopback: bool) -> Result<Opened> {
    let base = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | if loopback { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
    let wanted = com::floatStereoFormat(targetRate);
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.context("IMMDevice::Activate")?;
    let flags = base | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    match initialize(&client, flags, &wanted as *const _ as *const WAVEFORMATEX) {
        Ok((capture, event)) => {
            let stampShift = if loopback { loopbackShift(&client) } else { 0 };
            return Ok(Opened { client, capture, event, format: InputFormat::floatStereo(targetRate), stampShift });
        }
        Err(e) => log::info!("autoconvert init failed ({e:#}), using mix format"),
    }
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.context("IMMDevice::Activate")?;
    unsafe {
        let mix = client.GetMixFormat().context("GetMixFormat")?;
        let parsed = InputFormat::fromWaveFormat(mix);
        let result = parsed.and_then(|format| initialize(&client, base, mix).map(|(capture, event)| (capture, event, format)));
        CoTaskMemFree(Some(mix as *const _));
        let (capture, event, format) = result?;
        let stampShift = if loopback { loopbackShift(&client) } else { 0 };
        Ok(Opened { client, capture, event, format, stampShift })
    }
}

fn openProcess(pid: u32, src: &SourceHandle) -> Result<Opened> {
    let client = activateProcessLoopback(pid, src.control.handle())?;
    let wanted = com::floatStereoFormat(targetRate);
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
    let (capture, event) = initialize(&client, flags, &wanted as *const _ as *const WAVEFORMATEX)?;
    Ok(Opened { client, capture, event, format: InputFormat::floatStereo(targetRate), stampShift: 0 })
}

fn drainPackets(opened: &Opened, src: &SourceHandle) -> Result<()> {
    let format = &opened.format;
    let rate = format.rate as f64;
    loop {
        let next = unsafe { opened.capture.GetNextPacketSize() }.context("GetNextPacketSize")?;
        if next == 0 {
            return Ok(());
        }
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut frames = 0u32;
        let mut flags = 0u32;
        let mut devicePosition = 0u64;
        let mut qpcPosition = 0u64;
        unsafe { opened.capture.GetBuffer(&mut data, &mut frames, &mut flags, Some(&mut devicePosition), Some(&mut qpcPosition)) }.context("GetBuffer")?;
        if frames == 0 {
            unsafe { opened.capture.ReleaseBuffer(0) }.context("ReleaseBuffer")?;
            return Ok(());
        }
        let n = frames as usize;
        let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
        let discontinuity = flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0;
        let timestampError = flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 || qpcPosition == 0;
        let now = nowHns();
        let durationHns = (n as f64 * 10_000_000.0 / rate) as i64;
        let hns = packetStamp(qpcPosition, timestampError, now, durationHns, opened.stampShift);
        {
            let mut fifo = src.fifo.lock();
            if silent || data.is_null() {
                fifo.pushSilence(n, hns, discontinuity, timestampError);
            } else {
                let bytes = unsafe { std::slice::from_raw_parts(data, n * format.blockAlign) };
                fifo.push(n, hns, discontinuity, timestampError, &mut |offset, dst| format.convert(&bytes[offset * format.blockAlign..], dst.len() / 2, dst));
            }
        }
        let c = &src.counters;
        c.packets.fetch_add(1, Ordering::Relaxed);
        c.frames.fetch_add(n as u64, Ordering::Relaxed);
        if silent {
            c.silentPackets.fetch_add(1, Ordering::Relaxed);
        }
        if discontinuity {
            c.discontinuities.fetch_add(1, Ordering::Relaxed);
        }
        if timestampError {
            c.timestampErrors.fetch_add(1, Ordering::Relaxed);
        } else {
            src.noteLateness(now - (hns + durationHns));
        }
        unsafe { opened.capture.ReleaseBuffer(frames) }.context("ReleaseBuffer")?;
    }
}

fn pump(opened: &Opened, src: &SourceHandle) -> Result<()> {
    {
        let mut fifo = src.fifo.lock();
        if fifo.inRate() != opened.format.rate {
            *fifo = SourceFifo::new(opened.format.rate);
        }
    }
    unsafe { opened.client.Start() }.context("IAudioClient::Start")?;
    src.active.store(true, Ordering::SeqCst);
    src.counters.opens.fetch_add(1, Ordering::Relaxed);
    let handles = [opened.event.handle(), src.control.handle()];
    let result = loop {
        let woke = waitAny(&handles, 1000);
        if src.stopping() {
            break Ok(());
        }
        if woke == Some(1) && src.reopen.swap(false, Ordering::SeqCst) {
            break Ok(());
        }
        if let Err(e) = drainPackets(opened, src) {
            break Err(e);
        }
    };
    src.active.store(false, Ordering::SeqCst);
    unsafe { _ = opened.client.Stop() };
    result
}

fn captureDevice(src: &SourceHandle, flow: EDataFlow, deviceId: Option<&str>, loopback: bool) -> Result<()> {
    src.reopen.store(false, Ordering::SeqCst);
    let en = com::enumerator()?;
    let device = com::openDevice(&en, flow, deviceId)?;
    *src.openedDevice.lock() = com::deviceId(&device);
    let name = com::friendlyName(&device);
    let opened = openDevice(&device, loopback)?;
    *src.label.lock() = if loopback { format!("Saída do sistema: {name}") } else { format!("Microfone: {name}") };
    log::info!("audio source {:?} opened on {name}: {} Hz {} ch {:?}", src.kind, opened.format.rate, opened.format.channels, opened.format.kind);
    pump(&opened, src)
}

pub fn runDeviceSource(src: Arc<SourceHandle>) {
    let _com = ComApartment::mta();
    let _mmcss = MmcssGuard::audio();
    let (flow, deviceId, loopback) = match &src.kind {
        SourceKind::SystemOutput { deviceId } => (eRender, deviceId.clone(), true),
        SourceKind::Microphone { deviceId } => (eCapture, deviceId.clone(), false),
        SourceKind::Process { .. } => return,
    };
    let mut backoff = 250u32;
    while !src.stopping() {
        match captureDevice(&src, flow, deviceId.as_deref(), loopback) {
            Ok(()) => backoff = 250,
            Err(e) => {
                log::warn!("audio source {:?} failed: {e:#}", src.kind);
                *src.lastError.lock() = format!("{e:#}");
                src.counters.errors.fetch_add(1, Ordering::Relaxed);
                src.control.wait(backoff);
                backoff = (backoff * 2).min(5000);
            }
        }
    }
    src.markFinished();
}

pub fn runProcessSource(src: Arc<SourceHandle>) {
    let _com = ComApartment::mta();
    let _mmcss = MmcssGuard::audio();
    let SourceKind::Process { pid } = src.kind else { return };
    let result = openProcess(pid, &src).and_then(|opened| pump(&opened, &src));
    if let Err(e) = result
        && !src.stopping()
    {
        log::warn!("process loopback pid {pid} failed: {e:#}");
        *src.lastError.lock() = format!("{e:#}");
        src.counters.errors.fetch_add(1, Ordering::Relaxed);
    }
    src.markFinished();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopbackStampsMoveBackByOneDevicePeriod() {
        assert_eq!(packetStamp(50_000_000, false, 50_200_000, 100_000, 100_000), 49_900_000);
        assert_eq!(packetStamp(50_000_000, false, 50_200_000, 100_000, 0), 50_000_000);
        assert_eq!(packetStamp(0, true, 50_200_000, 100_000, 100_000), 50_100_000);
    }

    #[test]
    #[ignore]
    fn defaultRenderDeviceReportsAPeriod() {
        let _com = ComApartment::mta();
        let en = com::enumerator().unwrap();
        let device = com::openDevice(&en, eRender, None).unwrap();
        let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }.unwrap();
        let shift = loopbackShift(&client);
        assert!((10_000..=200_000).contains(&shift), "{shift}");
    }
}
