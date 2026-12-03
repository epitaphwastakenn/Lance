use parking_lot::Mutex;
use std::f32::consts::TAU;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use windows::core::PCWSTR;

pub const sampleRate: u32 = 48_000;
pub const maxPeak: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    ClipSaved,
    RecordingStart,
    RecordingStop,
    VoiceHeard,
    Error,
}

pub const allCues: [Cue; 5] = [Cue::ClipSaved, Cue::RecordingStart, Cue::RecordingStop, Cue::VoiceHeard, Cue::Error];

impl Cue {
    fn index(self) -> usize {
        match self {
            Cue::ClipSaved => 0,
            Cue::RecordingStart => 1,
            Cue::RecordingStop => 2,
            Cue::VoiceHeard => 3,
            Cue::Error => 4,
        }
    }
}

fn envelope(t: f32, length: f32, attack: f32, decay: f32) -> f32 {
    if t < 0.0 || t > length {
        return 0.0;
    }
    let a = (t / attack).min(1.0);
    let release = ((length - t) / 0.012).clamp(0.0, 1.0);
    a * (-t / decay).exp() * release
}

struct Voice {
    start: f32,
    length: f32,
    fromHz: f32,
    toHz: f32,
    gain: f32,
    decay: f32,
    harmonics: &'static [(f32, f32)],
}

const bell: &[(f32, f32)] = &[(1.0, 1.0), (2.0, 0.18), (3.0, 0.05)];
const pure: &[(f32, f32)] = &[(1.0, 1.0), (2.0, 0.08)];
const buzz: &[(f32, f32)] = &[(1.0, 1.0), (3.0, 0.33), (5.0, 0.2), (7.0, 0.14), (9.0, 0.1)];

fn voices(cue: Cue) -> Vec<Voice> {
    match cue {
        Cue::ClipSaved => vec![
            Voice { start: 0.0, length: 0.11, fromHz: 880.0, toHz: 880.0, gain: 0.85, decay: 0.07, harmonics: bell },
            Voice { start: 0.085, length: 0.22, fromHz: 1318.5, toHz: 1318.5, gain: 1.0, decay: 0.09, harmonics: bell },
        ],
        Cue::RecordingStart => vec![Voice { start: 0.0, length: 0.2, fromHz: 620.0, toHz: 990.0, gain: 1.0, decay: 0.12, harmonics: pure }],
        Cue::RecordingStop => vec![Voice { start: 0.0, length: 0.22, fromHz: 990.0, toHz: 560.0, gain: 1.0, decay: 0.13, harmonics: pure }],
        Cue::VoiceHeard => vec![Voice { start: 0.0, length: 0.07, fromHz: 1250.0, toHz: 1400.0, gain: 0.55, decay: 0.03, harmonics: pure }],
        Cue::Error => vec![
            Voice { start: 0.0, length: 0.13, fromHz: 165.0, toHz: 160.0, gain: 1.0, decay: 0.2, harmonics: buzz },
            Voice { start: 0.17, length: 0.16, fromHz: 165.0, toHz: 155.0, gain: 1.0, decay: 0.2, harmonics: buzz },
        ],
    }
}

pub fn synthesizeSamples(cue: Cue, volume: f32) -> Vec<i16> {
    let vs = voices(cue);
    let total = vs.iter().map(|v| v.start + v.length).fold(0.0f32, f32::max) + 0.02;
    let count = (total * sampleRate as f32) as usize;
    let mut mix = vec![0.0f32; count];
    let dt = 1.0 / sampleRate as f32;
    for v in &vs {
        let mut phase = 0.0f32;
        let first = (v.start * sampleRate as f32) as usize;
        let last = (((v.start + v.length) * sampleRate as f32) as usize).min(count);
        for (i, slot) in mix.iter_mut().enumerate().take(last).skip(first) {
            let t = i as f32 * dt - v.start;
            let progress = (t / v.length).clamp(0.0, 1.0);
            let hz = v.fromHz * (v.toHz / v.fromHz).powf(progress);
            phase = (phase + hz * dt).fract();
            let mut s = 0.0;
            for &(mult, amp) in v.harmonics {
                if hz * mult < sampleRate as f32 * 0.45 {
                    s += (phase * mult * TAU).sin() * amp;
                }
            }
            *slot += s * v.gain * envelope(t, v.length, 0.004, v.decay);
        }
    }
    let peak = mix.iter().fold(0.0f32, |m, &s| m.max(s.abs())).max(1e-6);
    let target = maxPeak * volume.clamp(0.0, 1.0);
    let scale = target / peak * 32767.0;
    mix.iter().map(|&s| (s * scale).round().clamp(-32767.0, 32767.0) as i16).collect()
}

pub fn wavBytes(samples: &[i16]) -> Vec<u8> {
    let dataLen = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + dataLen as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + dataLen).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&sampleRate.to_le_bytes());
    out.extend_from_slice(&(sampleRate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&dataLen.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

pub fn synthesize(cue: Cue, volume: f32) -> Vec<u8> {
    wavBytes(&synthesizeSamples(cue, volume))
}

struct Inner {
    enabled: bool,
    volume: f32,
    wavs: Vec<Vec<u8>>,
}

pub struct Sounds {
    inner: Mutex<Inner>,
}

fn stopPlayback() {
    unsafe {
        let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
    }
}

impl Sounds {
    pub fn new(volume: f32, enabled: bool) -> Self {
        let wavs = allCues.iter().map(|&c| synthesize(c, volume)).collect();
        Self { inner: Mutex::new(Inner { enabled, volume, wavs }) }
    }

    pub fn configure(&self, volume: f32, enabled: bool) {
        let mut g = self.inner.lock();
        g.enabled = enabled;
        if (g.volume - volume).abs() > 1e-4 {
            stopPlayback();
            g.wavs = allCues.iter().map(|&c| synthesize(c, volume)).collect();
            g.volume = volume;
        }
    }

    pub fn play(&self, cue: Cue) {
        let g = self.inner.lock();
        if !g.enabled || g.volume <= 0.0 {
            return;
        }
        let wav = &g.wavs[cue.index()];
        let ok = unsafe { PlaySoundW(PCWSTR(wav.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
        if !ok.as_bool() {
            log::warn!("PlaySoundW falhou para {cue:?}");
        }
    }
}

impl Drop for Sounds {
    fn drop(&mut self) {
        stopPlayback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavsAreValidAndScaled() {
        for cue in allCues {
            let s = synthesizeSamples(cue, 1.0);
            let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap() as f32 / 32767.0;
            assert!((peak - maxPeak).abs() < 0.01, "{cue:?} {peak}");
            let ms = s.len() as f32 * 1000.0 / sampleRate as f32;
            assert!(ms > 50.0 && ms < 400.0, "{cue:?} {ms}");
            assert!(s.last().unwrap().unsigned_abs() < 200);
            let w = synthesize(cue, 0.5);
            assert_eq!(&w[0..4], b"RIFF");
            assert_eq!(&w[8..16], b"WAVEfmt ");
            assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
        }
        assert!(synthesizeSamples(Cue::Error, 0.0).iter().all(|&v| v == 0));
    }

    #[test]
    fn playsQuietly() {
        let volume = 0.08;
        let peakDb = 20.0 * (maxPeak * volume).log10();
        assert!(peakDb <= -30.0, "{peakDb}");
        let s = Sounds::new(volume, true);
        s.play(Cue::ClipSaved);
        std::thread::sleep(std::time::Duration::from_millis(400));
        s.configure(0.0, true);
        s.play(Cue::Error);
    }
}
