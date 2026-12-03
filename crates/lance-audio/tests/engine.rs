use lance_audio::*;
use lance_ipc::{AudioSource, TrackConfig, TrackLevel};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

static serial: Mutex<()> = Mutex::new(());

fn outDir() -> PathBuf {
    let d = std::env::var("LANCE_AUDIO_TEST_OUT").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join("lance-audio-test"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ffmpeg() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/ffmpeg/bin/ffmpeg.exe")
}

fn toneExe() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_lance-audio-tone"))
}

#[derive(Default)]
struct Collected {
    packets: Vec<AudioPacket>,
    levels: Vec<Vec<TrackLevel>>,
}

fn startEngine(tracks: Vec<TrackConfig>) -> (AudioEngine, Arc<Mutex<Collected>>) {
    let c = Arc::new(Mutex::new(Collected::default()));
    let (a, b) = (c.clone(), c.clone());
    let settings = AudioEngineSettings { tracks, sampleRate: 48_000, bitrateKbps: 192 };
    let engine = AudioEngine::start(settings, Box::new(move |p| a.lock().unwrap().packets.push(p)), Box::new(move |l| b.lock().unwrap().levels.push(l))).unwrap();
    (engine, c)
}

fn track(id: &str, sources: Vec<AudioSource>) -> TrackConfig {
    TrackConfig { id: id.into(), name: id.into(), sources }
}

fn decode(name: &str, packets: &[&AudioPacket]) -> Vec<f32> {
    let dir = outDir();
    let aacPath = dir.join(format!("{name}.aac"));
    let rawPath = dir.join(format!("{name}.f32"));
    let mut f = std::fs::File::create(&aacPath).unwrap();
    for p in packets {
        f.write_all(&adtsHeader(p.data.len())).unwrap();
        f.write_all(&p.data).unwrap();
    }
    drop(f);
    let out = Command::new(ffmpeg()).args(["-hide_banner", "-v", "error", "-y", "-f", "aac", "-i"]).arg(&aacPath).args(["-f", "f32le", "-ac", "2", "-ar", "48000"]).arg(&rawPath).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(out.status.success() && stderr.trim().is_empty(), "ffmpeg decode errors for {name}: {stderr}");
    let bytes = std::fs::read(&rawPath).unwrap();
    bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

fn left(x: &[f32]) -> Vec<f32> {
    x.chunks_exact(2).map(|c| c[0]).collect()
}

fn toneAmplitude(x: &[f32], freq: f64) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    let w = 2.0 * std::f64::consts::PI * freq / 48_000.0;
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, &v) in x.iter().enumerate() {
        re += v as f64 * (w * i as f64).cos();
        im -= v as f64 * (w * i as f64).sin();
    }
    2.0 * (re * re + im * im).sqrt() / x.len() as f64
}

fn toneLevel(x: &[f32], freq: f64) -> f64 {
    let win = 2400;
    let w = 2.0 * std::f64::consts::PI * freq / 48_000.0;
    let hann: Vec<f64> = (0..win).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / win as f64).cos()).collect();
    let norm: f64 = hann.iter().sum();
    let mut total = 0.0;
    let mut count = 0;
    for seg in x.chunks_exact(win) {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in seg.iter().enumerate() {
            let a = v as f64 * hann[i];
            re += a * (w * i as f64).cos();
            im -= a * (w * i as f64).sin();
        }
        total += 2.0 * (re * re + im * im).sqrt() / norm;
        count += 1;
    }
    if count == 0 { 0.0 } else { total / count as f64 }
}

fn toneFrequency(x: &[f32], nominal: f64) -> f64 {
    let win = 2400usize;
    let w = 2.0 * std::f64::consts::PI * nominal / 48_000.0;
    let phases: Vec<f64> = x.chunks_exact(win).enumerate().map(|(k, seg)| {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in seg.iter().enumerate() {
            let n = (k * win + i) as f64;
            re += v as f64 * (w * n).cos();
            im -= v as f64 * (w * n).sin();
        }
        im.atan2(re)
    }).collect();
    if phases.len() < 2 {
        return 0.0;
    }
    let mut sum = 0.0;
    for p in phases.windows(2) {
        let mut d = p[1] - p[0];
        while d > std::f64::consts::PI {
            d -= 2.0 * std::f64::consts::PI;
        }
        while d < -std::f64::consts::PI {
            d += 2.0 * std::f64::consts::PI;
        }
        sum += d;
    }
    nominal - sum / (phases.len() - 1) as f64 / (2.0 * std::f64::consts::PI) / (win as f64 / 48_000.0)
}

fn toneOnset(x: &[f32], freq: f64, threshold: f64) -> Option<usize> {
    let win = 240;
    let mut i = 0;
    while i + win <= x.len() {
        if toneAmplitude(&x[i..i + win], freq) > threshold {
            return Some(i + win / 2);
        }
        i += 12;
    }
    None
}

fn db(v: f64) -> f64 {
    20.0 * v.max(1e-12).log10()
}

fn trackPackets(c: &Collected, t: usize) -> Vec<&AudioPacket> {
    c.packets.iter().filter(|p| p.track == t).collect()
}

fn checkTimeline(packets: &[&AudioPacket], startHns: i64) {
    for (k, p) in packets.iter().enumerate() {
        assert_eq!(p.ptsHns, packetPts(startHns, k as u64), "packet {k} pts");
        assert_eq!(p.durationHns, packetPts(startHns, k as u64 + 1) - p.ptsHns);
        if k > 0 {
            assert!(p.ptsHns > packets[k - 1].ptsHns);
            assert_eq!(p.ptsHns, packets[k - 1].ptsHns + packets[k - 1].durationHns);
        }
        assert!(!p.data.is_empty());
    }
}

fn printStats(engine: &AudioEngine) {
    for s in engine.sourceStats() {
        println!(
            "  source t{} '{}' pid={} active={} fin={} pkts={} silent={} disc={} tsErr={} frames={} errs={} opens={} late=[{:.1},{:.1}]ms drift={:.2}ms seeks={} leads={} jumps={} ovf={} buffered={} rate={} err='{}'",
            s.track,
            s.label,
            s.pid,
            s.active,
            s.finished,
            s.packets,
            s.silentPackets,
            s.discontinuities,
            s.timestampErrors,
            s.frames,
            s.errors,
            s.opens,
            s.minLateHns as f64 / 10_000.0,
            s.maxLateHns as f64 / 10_000.0,
            s.driftErrorHns / 10_000.0,
            s.seeks,
            s.leads,
            s.jumps,
            s.overflows,
            s.bufferedFrames,
            s.inputRate,
            s.lastError
        );
    }
}

fn cpuTimeHns() -> i64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u).unwrap() };
    let f = |t: FILETIME| ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64;
    f(k) + f(u)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryProcessCycleTime(process: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
}

fn cpuCycles() -> u64 {
    let mut c = 0u64;
    unsafe { QueryProcessCycleTime(windows::Win32::System::Threading::GetCurrentProcess().0, &mut c) };
    c
}

fn tsc() -> u64 {
    unsafe { std::arch::x86_64::_rdtsc() }
}

#[test]
fn listsDevicesAndApps() {
    let _g = serial.lock().unwrap_or_else(|e| e.into_inner());
    let devices = listDevices().unwrap();
    println!("listDevices():");
    for d in &devices {
        println!("  {:?} default={} '{}' {}", d.flow, d.isDefault, d.name, d.id);
    }
    assert!(!devices.is_empty());
    let apps = listAudioApps().unwrap();
    println!("listAudioApps():");
    for a in &apps {
        println!("  pid={} exe='{}' display='{}' active={} path='{}'", a.pid, a.exeName, a.displayName, a.active, a.exePath);
    }
    println!("{}", serde_json::to_string(&apps).unwrap());
}

#[test]
fn encoderDelayMatchesConstant() {
    let _g = serial.lock().unwrap_or_else(|e| e.into_inner());
    let mut enc = AacEncoder::new(192).unwrap();
    assert_eq!(enc.codecPrivate(), vec![0x11, 0x90]);
    let total = 96_000usize;
    let mut seed = 12345u32;
    let mut pcm = vec![0i16; total * 2];
    for i in 24_000..36_000 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let v = ((seed >> 16) as i16 as i32 / 4) as i16;
        pcm[2 * i] = v;
        pcm[2 * i + 1] = v;
    }
    let mut packets = Vec::new();
    let started = Instant::now();
    for chunk in pcm.chunks(960) {
        enc.encode(chunk, &mut |d| packets.push(d.to_vec())).unwrap();
    }
    enc.finish(&mut |d| packets.push(d.to_vec())).unwrap();
    println!("AAC encode cost: {:.2} ms per second of audio (mostly silence + 0.25 s noise)", started.elapsed().as_secs_f64() * 1000.0 / 2.0);
    let mut busy = Vec::new();
    let mut enc2 = AacEncoder::new(192).unwrap();
    let mut seed2 = 99u32;
    let noise: Vec<i16> = (0..96_000 * 2).map(|_| { seed2 = seed2.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); ((seed2 >> 16) as i16) / 8 }).collect();
    let t = Instant::now();
    for chunk in noise.chunks(960) {
        enc2.encode(chunk, &mut |d| busy.push(d.len())).unwrap();
    }
    println!("AAC encode cost on full-band noise: {:.2} ms per second of audio, avg packet {} bytes", t.elapsed().as_secs_f64() * 1000.0 / 2.0, busy.iter().sum::<usize>() / busy.len().max(1));
    assert_eq!(packets.len(), total.div_ceil(1024));
    let fake: Vec<AudioPacket> = packets.into_iter().map(|data| AudioPacket { track: 0, data, ptsHns: 0, durationHns: 0 }).collect();
    let refs: Vec<&AudioPacket> = fake.iter().collect();
    let dec = left(&decode("delay-probe", &refs));
    assert_eq!(dec.len(), refs.len() * 1024);
    let input: Vec<f64> = (0..total).map(|i| pcm[2 * i] as f64 / 32768.0).collect();
    let mut best = (i64::MIN, f64::MIN);
    for lag in -3000i64..3000 {
        let mut s = 0.0;
        for (i, x) in input.iter().enumerate().take(36_000).skip(24_000) {
            let j = i as i64 + lag;
            if j >= 0 && (j as usize) < dec.len() {
                s += x * dec[j as usize] as f64;
            }
        }
        if s > best.1 {
            best = (lag, s);
        }
    }
    println!("measured AAC encoder+decoder delay: {} samples (constant encoderDelaySamples = {encoderDelaySamples})", best.0);
    assert_eq!(best.0, encoderDelaySamples);
}

#[test]
fn appCaptureIsolatesToneAndStaysInSync() {
    let _g = serial.lock().unwrap_or_else(|e| e.into_inner());
    let dir = outDir();
    let other = dir.join("lance-audio-tone2.exe");
    std::fs::copy(toneExe(), &other).unwrap();
    let tracks = vec![
        track("app", vec![AudioSource::App { exeName: "lance-audio-tone.exe".into(), displayName: "Tom de teste".into(), gain: 1.0 }]),
        track("outros", vec![AudioSource::OtherApps { gain: 1.0 }]),
        track("sistema", vec![AudioSource::SystemOutput { deviceId: None, gain: 1.0 }]),
    ];
    let (engine, collected) = startEngine(tracks);
    let startHns = engine.startHns();
    std::thread::sleep(Duration::from_millis(700));
    let mut a = Command::new(toneExe()).args(["--freq", "1000", "--seconds", "3", "--db", "-30", "--delay-ms", "600"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut b = Command::new(&other).args(["--freq", "3000", "--seconds", "3", "--db", "-30", "--delay-ms", "600"]).stdout(Stdio::piped()).spawn().unwrap();
    let pidA = a.id();
    std::thread::sleep(Duration::from_millis(2000));
    let status = engine.trackStatus();
    println!("trackStatus during playback: {status:?}");
    printStats(&engine);
    let attached = status[0].activeSources.iter().any(|s| s.contains(&format!("pid {pidA}")));
    a.wait().unwrap();
    b.wait().unwrap();
    let mut outA = String::new();
    std::io::Read::read_to_string(a.stdout.as_mut().unwrap(), &mut outA).unwrap();
    std::thread::sleep(Duration::from_millis(3500));
    let after = engine.trackStatus();
    println!("trackStatus after exit: {after:?}");
    printStats(&engine);
    engine.stop();
    let c = collected.lock().unwrap();
    assert!(attached, "app source was not attached: {status:?}");
    assert!(after[0].activeSources.is_empty(), "app source not detached: {after:?}");
    let names = ["app", "outros", "sistema"];
    let mut decoded = Vec::new();
    for (t, name) in names.iter().enumerate() {
        let pk = trackPackets(&c, t);
        checkTimeline(&pk, startHns);
        decoded.push(left(&decode(&format!("tone-{name}"), &pk)));
    }
    let toneAt = outA.lines().find_map(|l| l.strip_prefix("toneStartHns=")).and_then(|v| v.trim().parse::<i64>().ok()).expect("helper did not report tone start");
    let onsetIndex = ((toneAt - startHns) as f64 * 48_000.0 / 1e7).round() as i64;
    let x = &decoded[0];
    let window = |from: i64, len: usize| -> Vec<f32> {
        let s = from.max(0) as usize;
        x[s.min(x.len())..(s + len).min(x.len())].to_vec()
    };
    let mid = window(onsetIndex + 24_000, 48_000);
    let amp1 = toneLevel(&mid, 1000.0);
    let amp3 = toneLevel(&mid, 3000.0);
    let expected = 10f64.powf(-30.0 / 20.0);
    let freq = toneFrequency(&mid, 1000.0);
    println!("app track: 1 kHz at {:.2} dBFS (expected {:.2}), 3 kHz at {:.2} dBFS, measured frequency {freq:.3} Hz", db(amp1), db(expected), db(amp3));
    let threshold = amp1 * 0.5;
    let firstAbove = x.iter().position(|v| (*v as f64).abs() > threshold).unwrap_or(0) as i64;
    let measuredHns = startHns + (firstAbove as f64 * 1e7 / 48_000.0) as i64;
    let offsetMs = (measuredHns - toneAt) as f64 / 10_000.0;
    println!("tone onset: helper clock says {:.1} ms after startHns, decoded track has it at {:.1} ms (offset {:+.1} ms)", (toneAt - startHns) as f64 / 10_000.0, (measuredHns - startHns) as f64 / 10_000.0, offsetMs);
    let o = &decoded[1];
    let s = &decoded[2];
    let onsetApp = toneOnset(x, 1000.0, expected * 0.5).unwrap_or(0) as f64 / 48.0;
    let onsetSys = toneOnset(s, 1000.0, expected * 0.5).unwrap_or(0) as f64 / 48.0;
    println!("1 kHz onset (5 ms Goertzel window): app track {onsetApp:.1} ms, systemOutput track {onsetSys:.1} ms after startHns (difference {:+.1} ms)", onsetSys - onsetApp);
    let range = |v: &Vec<f32>| -> Vec<f32> {
        let st = (onsetIndex + 24_000).max(0) as usize;
        v[st.min(v.len())..(st + 48_000).min(v.len())].to_vec()
    };
    let quiet = |v: &Vec<f32>| -> f64 {
        let st = (onsetIndex - 28_800).max(0) as usize;
        let en = (onsetIndex - 4_800).max(0) as usize;
        let seg = &v[st.min(v.len())..en.min(v.len())];
        (seg.iter().map(|a| (*a as f64) * (*a as f64)).sum::<f64>() / seg.len().max(1) as f64).sqrt()
    };
    let (baseOther, baseSys) = (quiet(o), quiet(s));
    println!("pre-tone baseline: otherApps {:.1} dBFS rms, systemOutput {:.1} dBFS rms", db(baseOther), db(baseSys));
    let leakGain = range(o).iter().zip(&mid).map(|(a, b)| *a as f64 * *b as f64).sum::<f64>() / mid.iter().map(|b| *b as f64 * *b as f64).sum::<f64>();
    println!("projection of otherApps onto the app track tone: {:.1} dB", db(leakGain.abs()));
    let (o1, o3) = (toneLevel(&range(o), 1000.0), toneLevel(&range(o), 3000.0));
    let (s1, s3) = (toneLevel(&range(s), 1000.0), toneLevel(&range(s), 3000.0));
    println!("otherApps track: 1 kHz {:.2} dBFS, 3 kHz {:.2} dBFS", db(o1), db(o3));
    println!("systemOutput track: 1 kHz {:.2} dBFS, 3 kHz {:.2} dBFS", db(s1), db(s3));
    let lv: Vec<&TrackLevel> = c.levels.iter().map(|l| &l[0]).collect();
    let peakApp = lv.iter().map(|l| l.peakDb).fold(-200.0f32, f32::max);
    println!("levels events: {}, app track max peak {:.2} dBFS", c.levels.len(), peakApp);
    assert!((db(amp1) - db(expected)).abs() < 1.0, "1 kHz level {}", db(amp1));
    assert!((freq - 1000.0).abs() < 1.0, "tone frequency {freq}");
    assert!(db(amp3) < db(amp1) - 40.0, "3 kHz leaked into app track");
    assert!(db(o3) > db(expected) - 3.0, "3 kHz missing in otherApps");
    assert!(leakGain.abs() < 0.1, "1 kHz tone leaked into otherApps (projection {leakGain})");
    if baseOther < 1e-4 {
        assert!(db(o1) < db(o3) - 40.0, "1 kHz leaked into otherApps");
    }
    assert!(db(s1) > db(expected) - 6.0 && db(s3) > db(expected) - 6.0, "system output missing tones");
    assert!(offsetMs.abs() < 40.0, "onset offset {offsetMs} ms");
    if baseSys < 1e-4 {
        assert!((onsetSys - onsetApp).abs() < 40.0, "process vs endpoint loopback onset mismatch");
    } else {
        println!("other audio is playing on the system output; process vs endpoint onset comparison skipped");
    }
    assert!((peakApp + 30.0).abs() < 1.5, "meter peak {peakApp}");
}

#[test]
fn idleTracksAreContinuousAndCheap() {
    let _g = serial.lock().unwrap_or_else(|e| e.into_inner());
    let tracks = vec![
        track("geral", vec![AudioSource::OtherApps { gain: 1.0 }]),
        track("chat", vec![AudioSource::App { exeName: "Discord.exe".into(), displayName: "Discord".into(), gain: 1.0 }]),
        track("mic", vec![AudioSource::Microphone { deviceId: None, gain: 1.0 }]),
    ];
    let wall0 = Instant::now();
    let (engine, collected) = startEngine(tracks);
    let startHns = engine.startHns();
    std::thread::sleep(Duration::from_secs(2));
    let (cpu0, cyc0, tsc0) = (cpuTimeHns(), cpuCycles(), tsc());
    let w0 = Instant::now();
    std::thread::sleep(Duration::from_secs(18));
    let (cpu1, cyc1, tsc1) = (cpuTimeHns(), cpuCycles(), tsc());
    let wall = w0.elapsed().as_secs_f64();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let oneCore = (cyc1 - cyc0) as f64 / (tsc1 - tsc0) as f64 * 100.0;
    let sampled = (cpu1 - cpu0) as f64 / 1e7 / wall * 100.0;
    println!("engine CPU with 3 idle tracks (cycle accounting): {:.3}% of one core, {:.4}% of the machine ({cores} logical CPUs), measured over {wall:.1} s; tick-sampled GetProcessTimes says {sampled:.3}%", oneCore, oneCore / cores);
    println!("trackStatus: {:?}", engine.trackStatus());
    printStats(&engine);
    let stats = engine.sourceStats();
    let elapsed = wall0.elapsed();
    engine.stop();
    let c = collected.lock().unwrap();
    let expected = 20.0 * 48_000.0 / 1024.0;
    for t in 0..3 {
        let pk = trackPackets(&c, t);
        checkTimeline(&pk, startHns);
        let n = pk.len() as f64;
        println!("track {t}: {} packets in {:.2} s (expected {expected:.1} for 20 s, deviation {:+.2}%)", pk.len(), elapsed.as_secs_f64(), (n - expected) / expected * 100.0);
        assert!((n - expected).abs() / expected < 0.01, "track {t} packet count {n}");
    }
    let mic = stats.iter().find(|s| s.label.starts_with("Microfone")).expect("mic source");
    assert!(mic.opens >= 1 && mic.errors == 0, "mic: {mic:?}");
    for s in &stats {
        assert_eq!(s.errors, 0, "source error: {s:?}");
    }
    assert!(c.levels.len() >= 380, "levels {}", c.levels.len());
}
