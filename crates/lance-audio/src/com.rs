use anyhow::{Context, Result};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eConsole, EDataFlow, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVEFORMATEXTENSIBLE_0,
};
use windows::Win32::Media::KernelStreaming::{SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Threading::{AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, SetEvent, WaitForSingleObject};
use windows_core::{w, PWSTR};

pub struct ComApartment {
    owned: bool,
}

impl ComApartment {
    pub fn mta() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self { owned: hr.is_ok() }
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        if self.owned {
            unsafe { CoUninitialize() };
        }
    }
}

pub struct Event(HANDLE);

unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    pub fn new(manualReset: bool) -> Result<Self> {
        let h = unsafe { CreateEventW(None, manualReset, false, None) }.context("CreateEventW")?;
        Ok(Self(h))
    }

    pub fn handle(&self) -> HANDLE {
        self.0
    }

    pub fn set(&self) {
        unsafe { _ = SetEvent(self.0) };
    }

    pub fn wait(&self, ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.0) };
    }
}

pub struct OwnedHandle(pub HANDLE);

unsafe impl Send for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { _ = CloseHandle(self.0) };
        }
    }
}

pub struct MmcssGuard(HANDLE);

impl MmcssGuard {
    pub fn audio() -> Option<Self> {
        let mut index = 0u32;
        unsafe { AvSetMmThreadCharacteristicsW(w!("Audio"), &mut index) }.ok().map(MmcssGuard)
    }
}

impl Drop for MmcssGuard {
    fn drop(&mut self) {
        unsafe { _ = AvRevertMmThreadCharacteristics(self.0) };
    }
}

pub fn takePwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

pub fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.context("MMDeviceEnumerator")
}

pub fn deviceId(device: &IMMDevice) -> String {
    unsafe { device.GetId() }.map(takePwstr).unwrap_or_default()
}

pub fn friendlyName(device: &IMMDevice) -> String {
    unsafe {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else { return String::new() };
        let Ok(value) = store.GetValue(&PKEY_Device_FriendlyName) else { return String::new() };
        PropVariantToStringAlloc(&value).map(takePwstr).unwrap_or_default()
    }
}

pub fn defaultDevice(en: &IMMDeviceEnumerator, flow: EDataFlow) -> Result<IMMDevice> {
    unsafe { en.GetDefaultAudioEndpoint(flow, eConsole) }.context("GetDefaultAudioEndpoint")
}

pub fn openDevice(en: &IMMDeviceEnumerator, flow: EDataFlow, id: Option<&str>) -> Result<IMMDevice> {
    match id {
        Some(id) if !id.is_empty() => {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe { en.GetDevice(windows_core::PCWSTR(wide.as_ptr())) }.with_context(|| format!("GetDevice {id}"))
        }
        _ => defaultDevice(en, flow),
    }
}

pub fn defaultDeviceId(en: &IMMDeviceEnumerator, flow: EDataFlow) -> String {
    defaultDevice(en, flow).map(|d| deviceId(&d)).unwrap_or_default()
}

pub fn floatStereoFormat(rate: u32) -> WAVEFORMATEXTENSIBLE {
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
        dwChannelMask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    }
}

pub fn waitAny(handles: &[HANDLE], ms: u32) -> Option<usize> {
    let r = unsafe { windows::Win32::System::Threading::WaitForMultipleObjects(handles, false, ms) };
    let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
    if i < handles.len() { Some(i) } else { None }
}
