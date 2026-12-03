use anyhow::{Context, Result, anyhow, bail};
use std::path::Path;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient,
    IAudioClient, DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eCapture, eConsole
};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{HSTRING, PWSTR};

pub const targetRate: u32 = 16000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SampleFormat { I16, I24, I32, F32 }

pub struct Converter {
    format: SampleFormat,
    channels: usize,
    direct: bool,
    step: f64,
    pos: f64,
    acc: f32,
    count: u32,
    prev: f32
}

impl Converter {
    pub fn new(format: SampleFormat, channels: usize, rate: u32) -> Converter {
        let direct = format == SampleFormat::I16 && channels == 1 && rate == targetRate;
        Converter { format, channels: channels.max(1), direct, step: rate as f64 / targetRate as f64, pos: 0.0, acc: 0.0, count: 0, prev: 0.0 }
    }

    pub fn isDirect(&self) -> bool {
        self.direct
    }

    pub fn bytesPerFrame(&self) -> usize {
        let b = match self.format {
            SampleFormat::I16 => 2,
            SampleFormat::I24 => 3,
            SampleFormat::I32 | SampleFormat::F32 => 4
        };
        b * self.channels
    }

    fn sample(&self, d: &[u8]) -> f32 {
        match self.format {
            SampleFormat::I16 => i16::from_le_bytes([d[0], d[1]]) as f32 / 32768.0,
            SampleFormat::I24 => (i32::from_le_bytes([0, d[0], d[1], d[2]]) >> 8) as f32 / 8388608.0,
            SampleFormat::I32 => i32::from_le_bytes([d[0], d[1], d[2], d[3]]) as f32 / 2147483648.0,
            SampleFormat::F32 => f32::from_le_bytes([d[0], d[1], d[2], d[3]])
        }
    }

    fn emit(out: &mut Vec<i16>, v: f32) {
        out.push((v * 32767.0).clamp(-32768.0, 32767.0) as i16);
    }

    pub fn pushSilence(&mut self, frames: usize, out: &mut Vec<i16>) {
        if self.direct {
            out.resize(out.len() + frames, 0);
            return;
        }
        let n = (frames as f64 / self.step) as usize;
        out.resize(out.len() + n, 0);
    }

    pub fn push(&mut self, data: &[u8], out: &mut Vec<i16>) {
        if self.direct {
            out.extend(data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])));
            return;
        }
        let bpf = self.bytesPerFrame();
        let bps = bpf / self.channels;
        let inv = 1.0 / self.channels as f32;
        for frame in data.chunks_exact(bpf) {
            let mut m = 0.0f32;
            for c in 0..self.channels {
                m += self.sample(&frame[c * bps..]);
            }
            m *= inv;
            if self.step >= 1.0 {
                self.acc += m;
                self.count += 1;
                self.pos += 1.0;
                if self.pos >= self.step {
                    self.pos -= self.step;
                    Self::emit(out, self.acc / self.count as f32);
                    self.acc = 0.0;
                    self.count = 0;
                }
            } else {
                while self.pos < 1.0 {
                    Self::emit(out, self.prev + (m - self.prev) * self.pos as f32);
                    self.pos += self.step;
                }
                self.pos -= 1.0;
                self.prev = m;
            }
        }
    }
}

fn formatOf(wf: &WAVEFORMATEX) -> Option<SampleFormat> {
    let tag = wf.wFormatTag as u32;
    let bits = wf.wBitsPerSample;
    let (isFloat, isPcm) = if tag == WAVE_FORMAT_EXTENSIBLE {
        let ext = unsafe { &*(wf as *const WAVEFORMATEX as *const WAVEFORMATEXTENSIBLE) };
        let sub = ext.SubFormat;
        (sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, sub == KSDATAFORMAT_SUBTYPE_PCM)
    } else {
        (tag == WAVE_FORMAT_IEEE_FLOAT, tag == WAVE_FORMAT_PCM)
    };
    match (isFloat, isPcm, bits) {
        (true, _, 32) => Some(SampleFormat::F32),
        (_, true, 16) => Some(SampleFormat::I16),
        (_, true, 24) => Some(SampleFormat::I24),
        (_, true, 32) => Some(SampleFormat::I32),
        _ => None
    }
}

pub struct Mic {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    conv: Converter,
    id: String
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    Ok(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?)
}

fn deviceId(dev: &IMMDevice) -> Result<String> {
    unsafe {
        let p: PWSTR = dev.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(s)
    }
}

fn defaultCapture(e: &IMMDeviceEnumerator) -> Result<IMMDevice> {
    unsafe { e.GetDefaultAudioEndpoint(eCapture, eConsole) }.context("nenhum microfone padrão")
}

fn activeDevice(e: &IMMDeviceEnumerator, id: &str) -> Result<IMMDevice> {
    let dev = unsafe { e.GetDevice(&HSTRING::from(id)) }.context("microfone não encontrado")?;
    let state = unsafe { dev.GetState() }.context("estado do microfone desconhecido")?;
    if state != DEVICE_STATE_ACTIVE {
        return Err(anyhow!("microfone desconectado ou desativado (estado {})", state.0));
    }
    Ok(dev)
}

pub fn defaultCaptureId() -> Result<String> {
    deviceId(&defaultCapture(&enumerator()?)?)
}

pub fn deviceActive(id: &str) -> bool {
    let Ok(e) = enumerator() else { return false };
    let Ok(dev) = (unsafe { e.GetDevice(&HSTRING::from(id)) }) else { return false };
    unsafe { dev.GetState() }.map(|s| s == DEVICE_STATE_ACTIVE).unwrap_or(false)
}

impl Mic {
    pub fn open(requested: Option<&str>) -> Result<Mic> {
        let e = enumerator()?;
        let Some(id) = requested.filter(|s| !s.is_empty()) else { return Self::openDevice(&defaultCapture(&e)?) };
        let err = match activeDevice(&e, id).and_then(|d| Self::openDevice(&d)) {
            Ok(m) => return Ok(m),
            Err(err) => err
        };
        let fallback = defaultCapture(&e).and_then(|d| Self::openDevice(&d)).with_context(|| format!("microfone configurado indisponível ({err:#})"))?;
        log::warn!("voice: microfone configurado indisponível ({err:#}), usando o padrão ({})", fallback.id);
        Ok(fallback)
    }

    fn openDevice(dev: &IMMDevice) -> Result<Mic> {
        let id = deviceId(dev)?;
        let client: IAudioClient = unsafe { dev.Activate(CLSCTX_ALL, None) }.context("falha ao ativar o microfone")?;
        let wanted = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: targetRate, nAvgBytesPerSec: targetRate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let conv = match unsafe { client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, &wanted, None) } {
            Ok(()) => Converter::new(SampleFormat::I16, 1, targetRate),
            Err(err) => {
                log::info!("voice: conversão automática indisponível ({err}), usando formato do dispositivo");
                let client2: IAudioClient = unsafe { dev.Activate(CLSCTX_ALL, None) }.context("falha ao ativar o microfone")?;
                let mix = unsafe { client2.GetMixFormat() }?;
                let res = (|| -> Result<Converter> {
                    let wf = unsafe { &*mix };
                    let Some(fmt) = formatOf(wf) else { bail!("formato do microfone não suportado") };
                    unsafe { client2.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 10_000_000, 0, mix, None) }?;
                    Ok(Converter::new(fmt, wf.nChannels as usize, wf.nSamplesPerSec))
                })();
                unsafe { CoTaskMemFree(Some(mix as *const _)) };
                let conv = res?;
                let capture: IAudioCaptureClient = unsafe { client2.GetService() }?;
                unsafe { client2.Start() }?;
                return Ok(Mic { client: client2, capture, conv, id });
            }
        };
        let capture: IAudioCaptureClient = unsafe { client.GetService() }?;
        unsafe { client.Start() }?;
        Ok(Mic { client, capture, conv, id })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn isDirect(&self) -> bool {
        self.conv.isDirect()
    }

    pub fn read(&mut self, out: &mut Vec<i16>) -> Result<()> {
        loop {
            let n = unsafe { self.capture.GetNextPacketSize() }?;
            if n == 0 {
                return Ok(());
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            unsafe { self.capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }?;
            if frames > 0 {
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    self.conv.pushSilence(frames as usize, out);
                } else {
                    let bytes = unsafe { std::slice::from_raw_parts(data, frames as usize * self.conv.bytesPerFrame()) };
                    self.conv.push(bytes, out);
                }
            }
            unsafe { self.capture.ReleaseBuffer(frames) }?;
        }
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

pub fn readWav(path: &Path) -> Result<Vec<i16>> {
    let bytes = std::fs::read(path).with_context(|| format!("falha ao ler {}", path.display()))?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        bail!("arquivo WAV inválido: {}", path.display());
    }
    let mut pos = 12;
    let mut conv: Option<Converter> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        let body = &bytes[pos + 8..(pos + 8 + size).min(bytes.len())];
        if id == b"fmt " {
            if body.len() < 16 {
                bail!("cabeçalho WAV inválido");
            }
            let mut wf = WAVEFORMATEXTENSIBLE::default();
            let n = body.len().min(std::mem::size_of::<WAVEFORMATEXTENSIBLE>());
            unsafe { std::ptr::copy_nonoverlapping(body.as_ptr(), &mut wf as *mut _ as *mut u8, n) };
            if (wf.Format.wFormatTag as u32) == WAVE_FORMAT_EXTENSIBLE && body.len() < 40 {
                bail!("cabeçalho WAV inválido");
            }
            let Some(fmt) = formatOf(&wf.Format) else { bail!("formato WAV não suportado") };
            conv = Some(Converter::new(fmt, wf.Format.nChannels as usize, wf.Format.nSamplesPerSec));
        } else if id == b"data" {
            let Some(c) = conv.as_mut() else { bail!("WAV sem cabeçalho fmt") };
            let mut out = Vec::with_capacity(body.len() / 2);
            c.push(body, &mut out);
            return Ok(out);
        }
        pos += 8 + size + (size & 1);
    }
    bail!("WAV sem dados")
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Media::Audio::{DEVICE_STATE, DEVICE_STATEMASK_ALL};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    fn inactiveCaptureId() -> Option<String> {
        let e = enumerator().ok()?;
        let all = unsafe { e.EnumAudioEndpoints(eCapture, DEVICE_STATE(DEVICE_STATEMASK_ALL)) }.ok()?;
        for i in 0..unsafe { all.GetCount() }.ok()? {
            let dev = unsafe { all.Item(i) }.ok()?;
            if unsafe { dev.GetState() }.ok()? != DEVICE_STATE_ACTIVE {
                return deviceId(&dev).ok();
            }
        }
        None
    }

    #[test]
    #[ignore]
    fn unpluggedMicFallsBackToDefault() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let Some(id) = inactiveCaptureId() else { return println!("nenhum microfone inativo neste PC") };
        let e = enumerator().unwrap();
        assert!(activeDevice(&e, &id).unwrap_err().to_string().contains("desconectado"));
        assert!(!deviceActive(&id));
        let wanted = defaultCaptureId().unwrap();
        let mic = Mic::open(Some(&id)).unwrap();
        assert_eq!(mic.id(), wanted);
        drop(mic);
        let missing = Mic::open(Some("{0.0.1.00000000}.{00000000-0000-0000-0000-000000000000}")).unwrap();
        assert_eq!(missing.id(), wanted);
    }
}
