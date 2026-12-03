use anyhow::{Context, Result};
use lance_ipc::time::nowHns;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{SPEAKER_FRONT_LEFT, SPEAKER_FRONT_RIGHT, WAVE_FORMAT_EXTENSIBLE};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

const rate: u32 = 48_000;
const beepFrames: u64 = 2_400;

fn chirp(k: u64) -> f32 {
    let t = k as f64 / rate as f64;
    let span = beepFrames as f64 / rate as f64;
    let phase = std::f64::consts::TAU * (500.0 * t + 5500.0 * t * t / (2.0 * span));
    let ramp = (k.min(beepFrames - 1 - k) as f64 / 96.0).min(1.0);
    (phase.sin() * ramp) as f32
}

struct Args {
    trials: u32,
    beeps: u32,
    gapMs: u64,
    amplitude: f32,
    restartRender: bool,
    engine: bool,
    child: bool,
    bufferMs: i64
}

fn parseArgs() -> Args {
    let mut a = Args { trials: 6, beeps: 8, gapMs: 250, amplitude: 0.02, restartRender: false, engine: false, child: false, bufferMs: 200 };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        let next = v.get(i + 1).cloned().unwrap_or_default();
        match v[i].as_str() {
            "--trials" => a.trials = next.parse().unwrap(),
            "--beeps" => a.beeps = next.parse().unwrap(),
            "--gap-ms" => a.gapMs = next.parse().unwrap(),
            "--amplitude" => a.amplitude = next.parse().unwrap(),
            "--buffer-ms" => a.bufferMs = next.parse().unwrap(),
            "--restart-render" => {
                a.restartRender = true;
                i += 1;
                continue;
            }
            "--child" => {
                a.child = true;
                i += 1;
                continue;
            }
            "--engine" => {
                a.engine = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        i += 2;
    }
    a
}

fn floatStereo() -> WAVEFORMATEXTENSIBLE {
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX { wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16, nChannels: 2, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 22 },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
        dwChannelMask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    }
}

fn device() -> Result<IMMDevice> {
    let en: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
    Ok(unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole) }?)
}

struct Render {
    stop: Arc<AtomicBool>,
    next: Arc<AtomicI64>,
    done: Arc<AtomicI64>,
    thread: Option<std::thread::JoinHandle<()>>
}

fn renderLoop(stop: Arc<AtomicBool>, next: Arc<AtomicI64>, done: Arc<AtomicI64>, amplitude: f32) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let client: IAudioClient = device()?.Activate(CLSCTX_ALL, None)?;
        let fmt = floatStereo();
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 400_000, 0, &fmt as *const _ as *const WAVEFORMATEX, None).context("render Initialize")?;
        let event = CreateEventW(None, false, false, None)?;
        client.SetEventHandle(event)?;
        let size = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        let clock: IAudioClock = client.GetService()?;
        let freq = clock.GetFrequency()? as f64;
        let mut written = 0u64;
        let mut beepAt: Option<u64> = None;
        let mut estimates: Vec<i64> = Vec::new();
        client.Start()?;
        while !stop.load(Ordering::Relaxed) {
            WaitForSingleObject(event, 200);
            let padding = client.GetCurrentPadding()?;
            let avail = size - padding;
            if beepAt.is_none() && next.load(Ordering::Acquire) == 1 {
                next.store(0, Ordering::Release);
                beepAt = Some(written + 960);
                estimates.clear();
            }
            if avail > 0 {
                let p = render.GetBuffer(avail)? as *mut f32;
                let out = std::slice::from_raw_parts_mut(p, avail as usize * 2);
                for f in 0..avail as u64 {
                    let n = written + f;
                    let v = match beepAt {
                        Some(s) if n >= s && n < s + beepFrames => amplitude * chirp(n - s),
                        _ => 0.0
                    };
                    out[2 * f as usize] = v;
                    out[2 * f as usize + 1] = v;
                }
                render.ReleaseBuffer(avail, 0)?;
                written += avail as u64;
            }
            if let Some(s) = beepAt {
                let mut pos = 0u64;
                let mut qpc = 0u64;
                if clock.GetPosition(&mut pos, Some(&mut qpc)).is_ok() {
                    let played = pos as f64 / freq * rate as f64;
                    estimates.push(qpc as i64 + ((s as f64 - played) / rate as f64 * 1e7) as i64);
                    if played > (s + beepFrames) as f64 {
                        estimates.sort_unstable();
                        done.store(estimates[estimates.len() / 2], Ordering::Release);
                        beepAt = None;
                    }
                }
            }
        }
        let _ = client.Stop();
    }
    Ok(())
}

impl Render {
    fn start(amplitude: f32) -> Render {
        let stop = Arc::new(AtomicBool::new(false));
        let next = Arc::new(AtomicI64::new(0));
        let done = Arc::new(AtomicI64::new(0));
        let (s, n, d) = (stop.clone(), next.clone(), done.clone());
        let thread = std::thread::spawn(move || {
            if let Err(e) = renderLoop(s, n, d, amplitude) {
                eprintln!("render: {e:#}");
            }
        });
        std::thread::sleep(Duration::from_millis(300));
        Render { stop, next, done, thread: Some(thread) }
    }

    fn beep(&self) -> Option<i64> {
        self.done.store(0, Ordering::Release);
        self.next.store(1, Ordering::Release);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(2) {
            let d = self.done.load(Ordering::Acquire);
            if d != 0 {
                return Some(d);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }
}

impl Drop for Render {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Packet {
    qpc: i64,
    devPos: u64,
    arrival: i64,
    frames: u32,
    flags: u32,
    firstFrame: u64
}

struct Loop {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    event: windows::Win32::Foundation::HANDLE,
    packets: Vec<Packet>,
    samples: Vec<f32>,
    total: u64
}

impl Loop {
    fn open(bufferMs: i64) -> Result<Loop> {
        unsafe {
            let client: IAudioClient = device()?.Activate(CLSCTX_ALL, None)?;
            let fmt = floatStereo();
            let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, bufferMs * 10_000, 0, &fmt as *const _ as *const WAVEFORMATEX, None).context("loopback Initialize")?;
            let event = CreateEventW(None, false, false, None)?;
            client.SetEventHandle(event)?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Loop { client, capture, event, packets: Vec::new(), samples: Vec::new(), total: 0 })
        }
    }

    fn pump(&mut self, until: Instant) -> Result<()> {
        while Instant::now() < until {
            unsafe {
                WaitForSingleObject(self.event, 100);
                loop {
                    let n = self.capture.GetNextPacketSize()?;
                    if n == 0 {
                        break;
                    }
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let mut frames = 0u32;
                    let mut flags = 0u32;
                    let mut devPos = 0u64;
                    let mut qpc = 0u64;
                    self.capture.GetBuffer(&mut data, &mut frames, &mut flags, Some(&mut devPos), Some(&mut qpc))?;
                    let arrival = nowHns();
                    self.packets.push(Packet { qpc: qpc as i64, devPos, arrival, frames, flags, firstFrame: self.total });
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        self.samples.extend(std::iter::repeat_n(0.0, frames as usize));
                    } else {
                        let s = std::slice::from_raw_parts(data as *const f32, frames as usize * 2);
                        self.samples.extend(s.chunks_exact(2).map(|c| 0.5 * (c[0] + c[1])));
                    }
                    self.total += frames as u64;
                    self.capture.ReleaseBuffer(frames)?;
                }
            }
        }
        Ok(())
    }

    fn stampOf(&self, frame: u64) -> Option<(i64, Packet)> {
        let p = self.packets.iter().rev().find(|p| p.firstFrame <= frame)?;
        Some((p.qpc + ((frame - p.firstFrame) as f64 * 1e7 / rate as f64) as i64, *p))
    }

    fn onsetAfter(&self, fromFrame: u64) -> Option<f64> {
        findChirp(&self.samples, fromFrame as usize, 0.005)
    }
}

fn findChirp(samples: &[f32], start: usize, minPeak: f64) -> Option<f64> {
    let template: Vec<f32> = (0..beepFrames).map(chirp).collect();
    let energy: f64 = template.iter().map(|v| (*v as f64).powi(2)).sum();
    let end = samples.len().checked_sub(beepFrames as usize)?;
    if end <= start + 2 {
        return None;
    }
    let corr: Vec<f64> = (start..end).map(|i| template.iter().zip(&samples[i..]).map(|(a, b)| (*a * *b) as f64).sum::<f64>() / energy).collect();
    let (best, peak) = corr.iter().enumerate().fold((0, f64::MIN), |(bi, bv), (i, v)| if *v > bv { (i, *v) } else { (bi, bv) });
    let noise = { let mut v: Vec<f64> = corr.iter().map(|c| c.abs()).collect(); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] };
    if peak < minPeak || peak < 8.0 * noise || best == 0 || best + 1 >= corr.len() {
        return None;
    }
    let (a, b, c) = (corr[best - 1], corr[best], corr[best + 1]);
    let denom = a - 2.0 * b + c;
    let frac = if denom.abs() > 1e-12 { 0.5 * (a - c) / denom } else { 0.0 };
    Some((start + best) as f64 + frac)
}

impl Drop for Loop {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

fn stats(v: &[f64]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    format!("média {mean:.2} dp {sd:.2} [{lo:.2}, {hi:.2}]")
}

fn decodeTrack(packets: &[lance_audio::AudioPacket], track: usize, name: &str) -> Result<Vec<f32>> {
    let dir = std::env::temp_dir().join("lance-loopprobe");
    std::fs::create_dir_all(&dir)?;
    let aac = dir.join(format!("{name}.aac"));
    let raw = dir.join(format!("{name}.f32"));
    let mut bytes = Vec::new();
    for p in packets.iter().filter(|p| p.track == track) {
        bytes.extend_from_slice(&lance_audio::adtsHeader(p.data.len()));
        bytes.extend_from_slice(&p.data);
    }
    std::fs::write(&aac, bytes)?;
    let ffmpeg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/ffmpeg/bin/ffmpeg.exe");
    let out = std::process::Command::new(ffmpeg).args(["-hide_banner", "-v", "error", "-y", "-f", "aac", "-i"]).arg(&aac).args(["-f", "f32le", "-ac", "1", "-ar", "48000"]).arg(&raw).output()?;
    let data = std::fs::read(&raw);
    let _ = std::fs::remove_file(&aac);
    let _ = std::fs::remove_file(&raw);
    anyhow::ensure!(out.status.success(), "ffmpeg: {}", String::from_utf8_lossy(&out.stderr));
    let data = data?;
    Ok(data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
}

fn engineTrials(a: &Args) -> Result<()> {
    use lance_ipc::{AudioSource, TrackConfig};
    let exe = std::env::current_exe()?.file_name().unwrap().to_string_lossy().into_owned();
    let tracks = vec![
        TrackConfig { id: "sys".into(), name: "sys".into(), sources: vec![AudioSource::SystemOutput { deviceId: None, gain: 1.0 }] },
        TrackConfig { id: "app".into(), name: "app".into(), sources: vec![AudioSource::App { exeName: exe, displayName: String::new(), gain: 1.0 }] }
    ];
    let names = ["sys", "app"];
    let mut means: Vec<Vec<f64>> = vec![Vec::new(); names.len()];
    for trial in 0..a.trials {
        let collected = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let c = collected.clone();
        let settings = lance_audio::AudioEngineSettings { tracks: tracks.clone(), sampleRate: 48_000, bitrateKbps: 192 };
        let engine = lance_audio::AudioEngine::start(settings, Box::new(move |p| c.lock().push(p)), Box::new(|_| {}))?;
        let startHns = engine.startHns();
        std::thread::sleep(Duration::from_millis(300));
        let me = std::env::current_exe()?;
        let out = std::process::Command::new(me).args(["--child", "--beeps", &a.beeps.to_string(), "--gap-ms", &a.gapMs.to_string(), "--amplitude", &a.amplitude.to_string()]).output()?;
        let plays: Vec<i64> = String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.strip_prefix("play ").and_then(|x| x.trim().parse().ok())).collect();
        std::thread::sleep(Duration::from_millis(400));
        let sources = engine.sourceStats();
        engine.stop();
        let packets = std::mem::take(&mut *collected.lock());
        let mut line = format!("motor {trial}:");
        for (t, name) in names.iter().enumerate() {
            let x = decodeTrack(&packets, t, &format!("t{trial}-{name}"))?;
            let mut lags = Vec::new();
            for &play in &plays {
                let expected = ((play - startHns) as f64 * rate as f64 / 1e7) as i64;
                let from = (expected - 4_800).max(0) as usize;
                let to = ((expected + 9_600) as usize + beepFrames as usize).min(x.len());
                if from >= to {
                    continue;
                }
                if let Some(on) = findChirp(&x[..to], from, 0.003) {
                    let stamp = startHns + (on * 1e7 / rate as f64) as i64;
                    lags.push((stamp - play) as f64 / 1e4);
                }
            }
            if !lags.is_empty() {
                means[t].push(lags.iter().sum::<f64>() / lags.len() as f64);
            }
            line.push_str(&format!(" {name} {} ({}/{})", stats(&lags), lags.len(), plays.len()));
        }
        let ts: Vec<String> = sources.iter().map(|s| format!("{} lat {:.1}..{:.1} ms tsErr {} jumps {} seeks {}", s.label, s.minLateHns as f64 / 1e4, s.maxLateHns as f64 / 1e4, s.timestampErrors, s.jumps, s.seeks)).collect();
        println!("{line} | {}", ts.join("; "));
    }
    for (t, name) in names.iter().enumerate() {
        println!("{name}: médias por motor {:?} -> {}", means[t].iter().map(|m| (m * 100.0).round() / 100.0).collect::<Vec<_>>(), stats(&means[t]));
    }
    Ok(())
}

fn main() -> Result<()> {
    let a = parseArgs();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let client: IAudioClient = device()?.Activate(CLSCTX_ALL, None)?;
        let mix = client.GetMixFormat()?;
        let (mut period, mut minPeriod) = (0i64, 0i64);
        client.GetDevicePeriod(Some(&mut period), Some(&mut minPeriod))?;
        let m = std::ptr::read_unaligned(mix);
        let (hz, ch, bits) = (m.nSamplesPerSec, m.nChannels, m.wBitsPerSample);
        println!("dispositivo: mix {hz} Hz {ch} ch {bits} bits, período {:.2} ms (mín {:.2})", period as f64 / 1e4, minPeriod as f64 / 1e4);
        CoTaskMemFree(Some(mix as *const _));
    }
    if a.child {
        let r = Render::start(a.amplitude);
        std::thread::sleep(Duration::from_millis(1200));
        for _ in 0..a.beeps {
            if let Some(h) = r.beep() {
                println!("play {h}");
            }
            std::thread::sleep(Duration::from_millis(a.gapMs));
        }
        return Ok(());
    }
    if a.engine {
        return engineTrials(&a);
    }
    let mut render = Some(Render::start(a.amplitude));
    let mut means = Vec::new();
    for trial in 0..a.trials {
        if a.restartRender && trial > 0 {
            drop(render.take());
            render = Some(Render::start(a.amplitude));
        }
        let r = render.as_ref().unwrap();
        let mut lp = Loop::open(a.bufferMs)?;
        lp.pump(Instant::now() + Duration::from_millis(300))?;
        let mut lags = Vec::new();
        let mut arrivalLags = Vec::new();
        let mut errors = 0;
        let mut cursor = lp.total;
        for _ in 0..a.beeps {
            let Some(playHns) = r.beep() else { continue };
            lp.pump(Instant::now() + Duration::from_millis(a.gapMs))?;
            let Some(onF) = lp.onsetAfter(cursor) else { continue };
            let on = onF as u64;
            cursor = on + beepFrames;
            let Some((stamp, p)) = lp.stampOf(on) else { continue };
            let stamp = stamp + ((onF - on as f64) * 1e7 / rate as f64) as i64;
            if p.flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 || p.qpc == 0 {
                errors += 1;
            }
            lags.push((stamp - playHns) as f64 / 1e4);
            arrivalLags.push((p.arrival - p.qpc) as f64 / 1e4 - p.frames as f64 / 48.0);
        }
        let pk = &lp.packets;
        let sizes: std::collections::BTreeMap<u32, usize> = pk.iter().fold(Default::default(), |mut m, p| {
            *m.entry(p.frames).or_default() += 1;
            m
        });
        let flagged = pk.iter().filter(|p| p.flags != 0).count();
        let devSlope = if pk.len() > 10 {
            let (f, l) = (pk[pk.len() / 4], pk[pk.len() - 1]);
            (l.qpc - f.qpc) as f64 / ((l.devPos - f.devPos) as f64 / rate as f64 * 1e7)
        } else {
            0.0
        };
        let posGap: Vec<i64> = pk.windows(2).map(|w| w[1].devPos as i64 - w[0].devPos as i64 - w[0].frames as i64).filter(|g| *g != 0).collect();
        println!("tentativa {trial}: bipes {} lag(loopback−IAudioClock) ms {} | chegada−fim do pacote ms {} | pacotes {} tamanhos {sizes:?} com flags {flagged} erro de timestamp {errors} | qpc/devPos {devSlope:.6} saltos devPos {:?}", lags.len(), stats(&lags), stats(&arrivalLags), pk.len(), &posGap[..posGap.len().min(5)]);
        if !lags.is_empty() {
            means.push(lags.iter().sum::<f64>() / lags.len() as f64);
        }
    }
    println!("médias por tentativa: {:?} -> {}", means.iter().map(|m| (m * 100.0).round() / 100.0).collect::<Vec<_>>(), stats(&means));
    Ok(())
}
