use anyhow::{bail, Result};
use windows::Win32::Media::Audio::{WAVEFORMATEX, WAVEFORMATEXTENSIBLE, WAVE_FORMAT_PCM};
use windows::Win32::Media::KernelStreaming::{KSDATAFORMAT_SUBTYPE_PCM, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleKind {
    F32,
    F64,
    I16,
    I24,
    I32,
    U8,
}

#[derive(Clone, Debug)]
pub struct InputFormat {
    pub kind: SampleKind,
    pub channels: usize,
    pub rate: u32,
    pub blockAlign: usize,
    pub matrix: Vec<(f32, f32)>,
}

impl InputFormat {
    pub fn floatStereo(rate: u32) -> Self {
        Self { kind: SampleKind::F32, channels: 2, rate, blockAlign: 8, matrix: vec![(1.0, 0.0), (0.0, 1.0)] }
    }

    pub unsafe fn fromWaveFormat(p: *const WAVEFORMATEX) -> Result<Self> {
        let wf = unsafe { std::ptr::read_unaligned(p) };
        let tag = wf.wFormatTag as u32;
        let channels = wf.nChannels as usize;
        let bits = wf.wBitsPerSample;
        let mut mask = 0u32;
        let isFloat = if tag == WAVE_FORMAT_EXTENSIBLE && wf.cbSize >= 22 {
            let ext = unsafe { std::ptr::read_unaligned(p as *const WAVEFORMATEXTENSIBLE) };
            mask = ext.dwChannelMask;
            let sub = ext.SubFormat;
            if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
                true
            } else if sub == KSDATAFORMAT_SUBTYPE_PCM {
                false
            } else {
                bail!("unsupported subformat {sub:?}")
            }
        } else if tag == WAVE_FORMAT_IEEE_FLOAT {
            true
        } else if tag == WAVE_FORMAT_PCM {
            false
        } else {
            bail!("unsupported format tag {tag}")
        };
        let kind = match (isFloat, bits) {
            (true, 32) => SampleKind::F32,
            (true, 64) => SampleKind::F64,
            (false, 8) => SampleKind::U8,
            (false, 16) => SampleKind::I16,
            (false, 24) => SampleKind::I24,
            (false, 32) => SampleKind::I32,
            _ => bail!("unsupported sample size {bits} float={isFloat}"),
        };
        if channels == 0 || wf.nSamplesPerSec == 0 {
            bail!("invalid format");
        }
        Ok(Self { kind, channels, rate: wf.nSamplesPerSec, blockAlign: wf.nBlockAlign as usize, matrix: downmixMatrix(channels, mask) })
    }

    pub fn isFloatStereo(&self) -> bool {
        self.kind == SampleKind::F32 && self.channels == 2 && self.blockAlign == 8
    }

    pub fn convert(&self, src: &[u8], frames: usize, dst: &mut [f32]) {
        if self.isFloatStereo() {
            let n = frames * 2;
            for (i, d) in dst[..n].iter_mut().enumerate() {
                let o = i * 4;
                *d = f32::from_le_bytes([src[o], src[o + 1], src[o + 2], src[o + 3]]);
            }
            return;
        }
        let bytesPerSample = self.blockAlign / self.channels;
        for f in 0..frames {
            let frame = &src[f * self.blockAlign..];
            let mut l = 0.0f32;
            let mut r = 0.0f32;
            for (c, &(gl, gr)) in self.matrix.iter().enumerate() {
                if gl == 0.0 && gr == 0.0 {
                    continue;
                }
                let v = readSample(self.kind, &frame[c * bytesPerSample..]);
                l += v * gl;
                r += v * gr;
            }
            dst[f * 2] = l;
            dst[f * 2 + 1] = r;
        }
    }
}

fn readSample(kind: SampleKind, b: &[u8]) -> f32 {
    match kind {
        SampleKind::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        SampleKind::F64 => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32,
        SampleKind::I16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
        SampleKind::I24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        SampleKind::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        SampleKind::U8 => (b[0] as f32 - 128.0) / 128.0,
    }
}

fn downmixMatrix(channels: usize, mask: u32) -> Vec<(f32, f32)> {
    if channels == 1 {
        return vec![(1.0, 1.0)];
    }
    if channels == 2 {
        return vec![(1.0, 0.0), (0.0, 1.0)];
    }
    let defaultOrder = [0x1u32, 0x2, 0x4, 0x8, 0x10, 0x20, 0x200, 0x400];
    let mut positions = Vec::with_capacity(channels);
    if mask != 0 && mask.count_ones() as usize >= channels {
        let mut bit = 0u32;
        while positions.len() < channels && bit < 32 {
            if mask & (1 << bit) != 0 {
                positions.push(1u32 << bit);
            }
            bit += 1;
        }
    } else {
        for c in 0..channels {
            positions.push(*defaultOrder.get(c).unwrap_or(&0));
        }
    }
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let mut matrix: Vec<(f32, f32)> = positions
        .iter()
        .map(|&p| match p {
            0x1 | 0x40 => (1.0, 0.0),
            0x2 | 0x80 => (0.0, 1.0),
            0x4 | 0x100 => (h, h),
            0x10 | 0x200 => (h, 0.0),
            0x20 | 0x400 => (0.0, h),
            _ => (0.0, 0.0),
        })
        .collect();
    let sumL: f32 = matrix.iter().map(|m| m.0).sum();
    let norm = if sumL > 1.0 { 1.0 / sumL.sqrt() } else { 1.0 };
    for m in matrix.iter_mut() {
        m.0 *= norm;
        m.1 *= norm;
    }
    matrix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convertsInt16MonoToStereo() {
        let f = InputFormat { kind: SampleKind::I16, channels: 1, rate: 44100, blockAlign: 2, matrix: downmixMatrix(1, 0) };
        let src: Vec<u8> = [16384i16, -16384].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut dst = [0f32; 4];
        f.convert(&src, 2, &mut dst);
        assert_eq!(dst, [0.5, 0.5, -0.5, -0.5]);
    }

    #[test]
    fn convertsInt24() {
        let f = InputFormat { kind: SampleKind::I24, channels: 2, rate: 48000, blockAlign: 6, matrix: downmixMatrix(2, 0) };
        let src = [0x00u8, 0x00, 0x40, 0x00, 0x00, 0xC0];
        let mut dst = [0f32; 2];
        f.convert(&src, 1, &mut dst);
        assert_eq!(dst, [0.5, -0.5]);
    }

    #[test]
    fn surroundDownmixKeepsFrontChannels() {
        let m = downmixMatrix(6, 0x3F);
        assert!(m[0].0 > 0.5 && m[0].1 == 0.0);
        assert!(m[1].1 > 0.5 && m[1].0 == 0.0);
        assert_eq!(m[3], (0.0, 0.0));
    }
}
