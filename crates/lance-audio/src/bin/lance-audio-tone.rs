use anyhow::{Context, Result};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

struct Args {
    freq: f64,
    seconds: f64,
    db: f64,
    delayMs: f64,
    tailMs: f64,
}

fn parseArgs() -> Args {
    let mut a = Args { freq: 1000.0, seconds: 3.0, db: -30.0, delayMs: 0.0, tailMs: 300.0 };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i + 1 < v.len() {
        let x: f64 = v[i + 1].parse().unwrap_or(0.0);
        match v[i].as_str() {
            "--freq" => a.freq = x,
            "--seconds" => a.seconds = x,
            "--db" => a.db = x.min(-20.0),
            "--delay-ms" => a.delayMs = x,
            "--tail-ms" => a.tailMs = x,
            _ => {}
        }
        i += 2;
    }
    a
}

fn main() -> Result<()> {
    let args = parseArgs();
    let rate = 48_000u32;
    unsafe {
        _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let fmt = WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16,
                nChannels: 2,
                nSamplesPerSec: rate,
                nAvgBytesPerSec: rate * 8,
                nBlockAlign: 8,
                wBitsPerSample: 32,
                cbSize: 22,
            },
            Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
            dwChannelMask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
            SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 1_000_000, 0, &fmt as *const _ as *const WAVEFORMATEX, None).context("Initialize")?;
        let event = CreateEventW(None, false, false, None)?;
        client.SetEventHandle(event)?;
        let bufferFrames = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        let clock: IAudioClock = client.GetService()?;
        let clockFreq = clock.GetFrequency()? as f64;
        let p = render.GetBuffer(bufferFrames)?;
        std::ptr::write_bytes(p, 0, bufferFrames as usize * 8);
        render.ReleaseBuffer(bufferFrames, 0)?;
        let mut written = bufferFrames as u64;
        let toneStart = written + (args.delayMs * rate as f64 / 1000.0) as u64;
        let toneFrames = (args.seconds * rate as f64) as u64;
        let total = toneStart + toneFrames + (args.tailMs * rate as f64 / 1000.0) as u64;
        let amp = 10f64.powf(args.db / 20.0);
        let ramp = rate as f64 * 0.002;
        client.Start()?;
        let mut estimates: Vec<i64> = Vec::new();
        while written < total {
            WaitForSingleObject(event, 2000);
            let padding = client.GetCurrentPadding()?;
            let avail = bufferFrames - padding;
            if avail == 0 {
                continue;
            }
            let p = render.GetBuffer(avail)? as *mut f32;
            let out = std::slice::from_raw_parts_mut(p, avail as usize * 2);
            for f in 0..avail as u64 {
                let n = written + f;
                let v = if n >= toneStart && n < toneStart + toneFrames {
                    let t = (n - toneStart) as f64;
                    let left = (toneStart + toneFrames - n) as f64;
                    let env = (t / ramp).min(1.0).min(left / ramp);
                    (amp * env * (2.0 * std::f64::consts::PI * args.freq * t / rate as f64).sin()) as f32
                } else {
                    0.0
                };
                out[2 * f as usize] = v;
                out[2 * f as usize + 1] = v;
            }
            render.ReleaseBuffer(avail, 0)?;
            written += avail as u64;
            let mut pos = 0u64;
            let mut qpc = 0u64;
            if clock.GetPosition(&mut pos, Some(&mut qpc)).is_ok() && pos > 0 {
                let played = pos as f64 / clockFreq;
                let toneAt = qpc as f64 + (toneStart as f64 / rate as f64 - played) * 1e7;
                if played * rate as f64 > toneStart as f64 && estimates.len() < 200 {
                    estimates.push(toneAt as i64);
                }
            }
        }
        WaitForSingleObject(event, 200);
        _ = client.Stop();
        estimates.sort_unstable();
        if !estimates.is_empty() {
            println!("toneStartHns={}", estimates[estimates.len() / 2]);
        }
    }
    Ok(())
}
