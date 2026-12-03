use crate::com::ComApartment;
use anyhow::{bail, Context, Result};
use std::mem::ManuallyDrop;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows_core::GUID;

pub const frameSamples: usize = 1024;
pub const aacRate: u32 = 48_000;
pub const allowedBitrates: [u32; 4] = [96, 128, 160, 192];
const clsidAacEncoder: GUID = GUID::from_u128(0x93af0c51_2275_45d2_a35b_f2ba21caed00);
const fallbackAsc: [u8; 2] = [0x11, 0x90];
const silentFramesBeforeBypass: u32 = 8;
const repeatsBeforeBypass: u32 = 6;
const silentCycle: usize = 3;

pub fn clampBitrate(kbps: u32) -> u32 {
    let mut best = allowedBitrates[0];
    for &b in allowedBitrates.iter() {
        if b <= kbps.max(allowedBitrates[0]) {
            best = b;
        }
    }
    best
}

struct MfLifetime;

impl MfLifetime {
    fn start() -> Result<Self> {
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }.context("MFStartup")?;
        Ok(Self)
    }
}

impl Drop for MfLifetime {
    fn drop(&mut self) {
        unsafe { _ = MFShutdown() };
    }
}

pub struct AacEncoder {
    transform: IMFTransform,
    outSample: Option<IMFSample>,
    outBuffer: Option<IMFMediaBuffer>,
    inSample: IMFSample,
    inBuffer: IMFMediaBuffer,
    pending: Vec<i16>,
    inputFrames: u64,
    asc: Vec<u8>,
    bitrateKbps: u32,
    silentRun: u32,
    repeatRun: u32,
    recent: [Vec<u8>; silentCycle],
    recentPos: usize,
    bypass: bool,
    bypassAfter: u32,
    bypassed: u64,
    _mf: MfLifetime,
    _com: ComApartment,
}

impl AacEncoder {
    pub fn new(bitrateKbps: u32) -> Result<Self> {
        let com = ComApartment::mta();
        let mf = MfLifetime::start()?;
        let bitrateKbps = clampBitrate(bitrateKbps);
        let transform = createTransform()?;
        unsafe {
            let input = MFCreateMediaType()?;
            input.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            input.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            input.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            input.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, aacRate)?;
            input.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            input.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            input.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, aacRate * 4)?;
            let output = MFCreateMediaType()?;
            output.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            output.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC)?;
            output.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            output.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, aacRate)?;
            output.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            output.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bitrateKbps * 1000 / 8)?;
            output.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
            output.SetUINT32(&MF_MT_AAC_AUDIO_PROFILE_LEVEL_INDICATION, 0x29)?;
            if transform.SetInputType(0, &input, 0).is_ok() {
                transform.SetOutputType(0, &output, 0).context("AAC SetOutputType")?;
            } else {
                transform.SetOutputType(0, &output, 0).context("AAC SetOutputType")?;
                transform.SetInputType(0, &input, 0).context("AAC SetInputType")?;
            }
            let asc = readAsc(&transform).unwrap_or_else(|| fallbackAsc.to_vec());
            let info = transform.GetOutputStreamInfo(0)?;
            let provides = info.dwFlags & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0 as u32) != 0;
            let (outSample, outBuffer) = if provides {
                (None, None)
            } else {
                let size = info.cbSize.max(8192);
                let sample = MFCreateSample()?;
                let buffer = MFCreateMemoryBuffer(size)?;
                sample.AddBuffer(&buffer)?;
                (Some(sample), Some(buffer))
            };
            let inBuffer = MFCreateMemoryBuffer((frameSamples * 4) as u32)?;
            let inSample = MFCreateSample()?;
            inSample.AddBuffer(&inBuffer)?;
            _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0);
            _ = transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0);
            Ok(Self {
                transform,
                outSample,
                outBuffer,
                inSample,
                inBuffer,
                pending: Vec::with_capacity(frameSamples * 4),
                inputFrames: 0,
                asc,
                bitrateKbps,
                silentRun: 0,
                repeatRun: 0,
                recent: std::array::from_fn(|_| Vec::with_capacity(8192)),
                recentPos: 0,
                bypass: false,
                bypassAfter: silentFramesBeforeBypass,
                bypassed: 0,
                _mf: mf,
                _com: com,
            })
        }
    }

    pub fn codecPrivate(&self) -> Vec<u8> {
        self.asc.clone()
    }

    pub fn bitrateKbps(&self) -> u32 {
        self.bitrateKbps
    }

    pub fn bypassedFrames(&self) -> u64 {
        self.bypassed
    }

    pub fn encode(&mut self, pcm: &[i16], sink: &mut dyn FnMut(&[u8])) -> Result<()> {
        self.pending.extend_from_slice(pcm);
        let frameLen = frameSamples * 2;
        let mut offset = 0;
        while self.pending.len() - offset >= frameLen {
            self.feedFrame(offset, sink)?;
            offset += frameLen;
        }
        if offset > 0 {
            self.pending.drain(..offset);
        }
        Ok(())
    }

    pub fn finish(&mut self, sink: &mut dyn FnMut(&[u8])) -> Result<()> {
        let frameLen = frameSamples * 2;
        if !self.pending.is_empty() {
            let rem = self.pending.len() % frameLen;
            if rem != 0 {
                self.pending.resize(self.pending.len() + frameLen - rem, 0);
            }
            let pcm = std::mem::take(&mut self.pending);
            self.encode(&pcm, sink)?;
        }
        unsafe {
            _ = self.transform.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            self.transform.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
        }
        self.pull(sink)
    }

    fn feedFrame(&mut self, offset: usize, sink: &mut dyn FnMut(&[u8])) -> Result<()> {
        let frameLen = frameSamples * 2;
        let bytes = (frameLen * 2) as u32;
        let frame = &self.pending[offset..offset + frameLen];
        let silent = frame.iter().all(|v| *v == 0);
        self.inputFrames += frameSamples as u64;
        if silent && self.bypass {
            self.bypassed += 1;
            sink(&self.recent[self.recentPos]);
            self.recentPos = (self.recentPos + 1) % silentCycle;
            return Ok(());
        }
        self.bypass = false;
        unsafe {
            let mut ptr = std::ptr::null_mut();
            self.inBuffer.Lock(&mut ptr, None, None)?;
            std::ptr::copy_nonoverlapping(frame.as_ptr() as *const u8, ptr, bytes as usize);
            self.inBuffer.Unlock()?;
            self.inBuffer.SetCurrentLength(bytes)?;
            let start = self.inputFrames - frameSamples as u64;
            let t = (start as i128 * 10_000_000 / aacRate as i128) as i64;
            let t1 = (self.inputFrames as i128 * 10_000_000 / aacRate as i128) as i64;
            self.inSample.SetSampleTime(t)?;
            self.inSample.SetSampleDuration(t1 - t)?;
            match self.transform.ProcessInput(0, &self.inSample, 0) {
                Ok(()) => {}
                Err(e) if e.code() == MF_E_NOTACCEPTING => {
                    self.pull(sink)?;
                    self.transform.ProcessInput(0, &self.inSample, 0).context("AAC ProcessInput")?;
                }
                Err(e) => return Err(e).context("AAC ProcessInput"),
            }
        }
        self.pull(sink)?;
        self.silentRun = if silent { self.silentRun.saturating_add(1) } else { 0 };
        if self.silentRun >= self.bypassAfter && self.repeatRun >= repeatsBeforeBypass {
            self.bypass = true;
        }
        Ok(())
    }

    fn pull(&mut self, sink: &mut dyn FnMut(&[u8])) -> Result<()> {
        loop {
            if let Some(b) = &self.outBuffer {
                unsafe { b.SetCurrentLength(0)? };
            }
            let mut out = [MFT_OUTPUT_DATA_BUFFER { dwStreamID: 0, pSample: ManuallyDrop::new(self.outSample.clone()), dwStatus: 0, pEvents: ManuallyDrop::new(None) }];
            let mut status = 0u32;
            let r = unsafe { self.transform.ProcessOutput(0, &mut out, &mut status) };
            let sample = unsafe { ManuallyDrop::take(&mut out[0].pSample) };
            unsafe { drop(ManuallyDrop::take(&mut out[0].pEvents)) };
            match r {
                Ok(()) => {
                    if let Some(sample) = sample {
                        self.emitSample(&sample, sink)?;
                    }
                }
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    bail!("AAC encoder stream change")
                }
                Err(e) => return Err(e).context("AAC ProcessOutput"),
            }
        }
    }
}

impl AacEncoder {
    fn emitSample(&mut self, sample: &IMFSample, sink: &mut dyn FnMut(&[u8])) -> Result<()> {
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer()?;
            let mut ptr = std::ptr::null_mut();
            let mut len = 0u32;
            buffer.Lock(&mut ptr, None, Some(&mut len))?;
            if len > 0 {
                let data = std::slice::from_raw_parts(ptr, len as usize);
                let slot = &mut self.recent[self.recentPos];
                if sameExceptAlignment(slot, data) {
                    self.repeatRun = self.repeatRun.saturating_add(1);
                } else {
                    slot.clear();
                    slot.extend_from_slice(data);
                    self.repeatRun = 0;
                }
                self.recentPos = (self.recentPos + 1) % silentCycle;
                sink(data);
            }
            buffer.Unlock()?;
        }
        Ok(())
    }
}

fn createTransform() -> Result<IMFTransform> {
    if let Ok(t) = unsafe { CoCreateInstance::<_, IMFTransform>(&clsidAacEncoder, None, CLSCTX_INPROC_SERVER) } {
        return Ok(t);
    }
    unsafe {
        let outInfo = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Audio, guidSubtype: MFAudioFormat_AAC };
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut count = 0u32;
        MFTEnumEx(MFT_CATEGORY_AUDIO_ENCODER, MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT | MFT_ENUM_FLAG_SORTANDFILTER, None, Some(&outInfo), &mut list, &mut count)?;
        let items = std::slice::from_raw_parts_mut(list, count as usize);
        let mut found = None;
        for item in items.iter_mut() {
            if let Some(a) = item.take()
                && found.is_none()
            {
                found = a.ActivateObject::<IMFTransform>().ok();
            }
        }
        windows::Win32::System::Com::CoTaskMemFree(Some(list as *const _));
        found.context("no AAC encoder MFT")
    }
}

fn readAsc(transform: &IMFTransform) -> Option<Vec<u8>> {
    unsafe {
        let t = transform.GetOutputCurrentType(0).ok()?;
        let size = t.GetBlobSize(&MF_MT_USER_DATA).ok()? as usize;
        if size < 14 {
            return None;
        }
        let mut blob = vec![0u8; size];
        t.GetBlob(&MF_MT_USER_DATA, &mut blob, None).ok()?;
        Some(blob[12..].to_vec())
    }
}

fn sameExceptAlignment(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.len() > 1 && a[..a.len() - 1] == b[..b.len() - 1] && a[a.len() - 1] & 0xF0 == b[b.len() - 1] & 0xF0
}

pub fn adtsHeader(payloadLen: usize) -> [u8; 7] {
    let len = payloadLen + 7;
    let profile = 1u8;
    let sfi = 3u8;
    let chan = 2u8;
    let (high, mid, low) = ((len >> 11) as u8 & 0x3, ((len >> 3) & 0xFF) as u8, ((len & 7) as u8) << 5);
    [0xFF, 0xF1, (profile << 6) | (sfi << 2) | (chan >> 2), ((chan & 3) << 6) | high, mid, low | 0x1F, 0xFC]
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adtsHeaderBytes() {
        assert_eq!(adtsHeader(100), [0xFF, 0xF1, 0x4C, 0x80, 0x0D, 0x7F, 0xFC]);
        assert_eq!(adtsHeader(8000), [0xFF, 0xF1, 0x4C, 0x83, 0xE8, 0xFF, 0xFC]);
    }

    fn signal() -> Vec<i16> {
        let mut seed = 5u32;
        let mut pcm = Vec::new();
        let sections: [(usize, u8); 7] = [(24_000, 1), (96_000, 0), (300, 2), (48_000, 3), (120_000, 0), (48_000, 3), (100_000, 0)];
        let mut n = 0usize;
        for (len, kind) in sections {
            for _ in 0..len {
                let v = match kind {
                    1 => {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        ((seed >> 16) as i16) / 6
                    }
                    2 => 12_000,
                    3 => (3000.0 * (2.0 * std::f64::consts::PI * 1000.0 * n as f64 / 48_000.0).sin()) as i16,
                    _ => 0,
                };
                pcm.push(v);
                pcm.push(v);
                n += 1;
            }
        }
        pcm
    }

    fn encodeAll(kbps: u32, bypassAfter: u32, pcm: &[i16]) -> (Vec<Vec<u8>>, u64) {
        let mut enc = AacEncoder::new(kbps).unwrap();
        enc.bypassAfter = bypassAfter;
        let mut packets = Vec::new();
        for chunk in pcm.chunks(960) {
            enc.encode(chunk, &mut |d| packets.push(d.to_vec())).unwrap();
        }
        enc.finish(&mut |d| packets.push(d.to_vec())).unwrap();
        (packets, enc.bypassedFrames())
    }

    fn decode(name: &str, packets: &[Vec<u8>]) -> Vec<u8> {
        let dir = std::env::var("LANCE_AUDIO_TEST_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("lance-audio-test"));
        std::fs::create_dir_all(&dir).unwrap();
        let aacPath = dir.join(format!("{name}.aac"));
        let rawPath = dir.join(format!("{name}.s16"));
        let mut bytes = Vec::new();
        for p in packets {
            bytes.extend_from_slice(&adtsHeader(p.len()));
            bytes.extend_from_slice(p);
        }
        std::fs::write(&aacPath, bytes).unwrap();
        let ffmpeg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/ffmpeg/bin/ffmpeg.exe");
        let out = std::process::Command::new(ffmpeg).args(["-hide_banner", "-v", "error", "-y", "-f", "aac", "-i"]).arg(&aacPath).args(["-f", "s16le"]).arg(&rawPath).output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
        std::fs::read(&rawPath).unwrap()
    }

    fn snrDb(input: &[i16], decoded: &[u8], from: usize, to: usize) -> f64 {
        let (mut sig, mut err) = (0f64, 0f64);
        for i in from * 2..to * 2 {
            let x = input[i] as f64;
            let y = i16::from_le_bytes([decoded[2 * i], decoded[2 * i + 1]]) as f64;
            sig += x * x;
            err += (x - y) * (x - y);
        }
        10.0 * (sig / err.max(1e-9)).log10()
    }

    fn maxAbs(decoded: &[u8], from: usize, to: usize) -> i32 {
        (from * 2..to * 2).map(|i| (i16::from_le_bytes([decoded[2 * i], decoded[2 * i + 1]]) as i32).abs()).max().unwrap_or(0)
    }

    #[test]
    fn silenceBypassMatchesFullEncode() {
        let pcm = signal();
        for kbps in allowedBitrates {
            let (reference, none) = encodeAll(kbps, u32::MAX, &pcm);
            let (fast, bypassed) = encodeAll(kbps, silentFramesBeforeBypass, &pcm);
            assert_eq!(none, 0);
            assert_eq!(reference.len(), (pcm.len() / 2).div_ceil(frameSamples));
            assert_eq!(fast.len(), reference.len(), "{kbps} kbps packet count");
            let firstResume = 120_000 / frameSamples;
            assert!((0..firstResume - 2).all(|i| sameExceptAlignment(&reference[i], &fast[i])), "{kbps} kbps: cached silent packet differs from the encoder's");
            let a = decode(&format!("bypass-ref-{kbps}"), &reference);
            let b = decode(&format!("bypass-fast-{kbps}"), &fast);
            assert_eq!(a.len(), b.len());
            let quiet = [(30_000, 115_000), (175_000, 283_000), (345_000, 430_000)];
            for (from, to) in quiet {
                assert_eq!(maxAbs(&b, from, to), 0, "{kbps} kbps: bypassed silence is not silent");
                assert_eq!(maxAbs(&a, from, to), 0);
            }
            let loud = [(121_000, 168_000), (289_000, 336_000)];
            for (from, to) in loud {
                let (ra, rb) = (snrDb(&pcm, &a, from, to), snrDb(&pcm, &b, from, to));
                println!("{kbps} kbps: {bypassed} of {} frames bypassed; tone SNR {ra:.2} dB full encode, {rb:.2} dB with bypass", reference.len());
                assert!(rb > 20.0 && (ra - rb).abs() < 1.0, "{kbps} kbps: SNR {ra} vs {rb}");
            }
            assert!(bypassed > 250, "{kbps} kbps bypassed {bypassed}");
        }
    }
}
