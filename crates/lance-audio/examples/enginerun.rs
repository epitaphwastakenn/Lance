use lance_audio::*;
use lance_ipc::{AudioSource, TrackConfig};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, _m: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        eprintln!("[{:.3}] {} {}", lance_ipc::time::nowHns() as f64 / 1e7, r.level(), r.args());
    }
    fn flush(&self) {}
}

static logger: StderrLog = StderrLog;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
}

fn threadCycles() -> std::collections::HashMap<u32, (String, u64)> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
    use windows::Win32::System::Threading::{GetCurrentProcessId, GetThreadDescription, OpenThread, THREAD_QUERY_LIMITED_INFORMATION};
    let mut map = std::collections::HashMap::new();
    unsafe {
        let pid = GetCurrentProcessId();
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return map };
        let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut ok = Thread32First(snap, &mut e).is_ok();
        while ok {
            if e.th32OwnerProcessID == pid
                && let Ok(h) = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, e.th32ThreadID)
            {
                let name = GetThreadDescription(h).ok().map(|p| { let s = p.to_string().unwrap_or_default(); windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(p.0 as _))); s }).unwrap_or_default();
                let mut c = 0u64;
                QueryThreadCycleTime(h.0, &mut c);
                map.insert(e.th32ThreadID, (name, c));
                _ = CloseHandle(h);
            }
            ok = Thread32Next(snap, &mut e).is_ok();
        }
        _ = CloseHandle(snap);
    }
    map
}

fn main() {
    log::set_logger(&logger).unwrap();
    log::set_max_level(log::LevelFilter::Info);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = args.first().and_then(|s| s.parse().ok()).unwrap_or(10);
    let mut tracks = Vec::new();
    for spec in args.iter().skip(1) {
        let source = match spec.as_str() {
            "system" => AudioSource::SystemOutput { deviceId: None, gain: 1.0 },
            "mic" => AudioSource::Microphone { deviceId: None, gain: 1.0 },
            "other" => AudioSource::OtherApps { gain: 1.0 },
            exe => AudioSource::App { exeName: exe.into(), displayName: String::new(), gain: 1.0 },
        };
        tracks.push(TrackConfig { id: spec.clone(), name: spec.clone(), sources: vec![source] });
    }
    let counts: Arc<Vec<AtomicU64>> = Arc::new((0..tracks.len()).map(|_| AtomicU64::new(0)).collect());
    let c = counts.clone();
    let settings = AudioEngineSettings { tracks, sampleRate: 48_000, bitrateKbps: 192 };
    let engine = AudioEngine::start(settings, Box::new(move |p| { c[p.track].fetch_add(1, Ordering::Relaxed); }), Box::new(|_| {})).unwrap();
    let t = Instant::now();
    let mut base = None;
    while t.elapsed() < Duration::from_secs(seconds) {
        if base.is_none() && t.elapsed() >= Duration::from_secs(2) {
            base = Some((threadCycles(), unsafe { std::arch::x86_64::_rdtsc() }));
        }
        std::thread::sleep(Duration::from_secs(1));
        let n: Vec<u64> = counts.iter().map(|a| a.load(Ordering::Relaxed)).collect();
        eprintln!("t={:.1}s packets {n:?} status {:?}", t.elapsed().as_secs_f64(), engine.trackStatus());
        for s in engine.sourceStats() {
            eprintln!("   t{} {} act={} fin={} pk={} sil={} err={} opens={} drift={:.2}ms seeks={} leads={} '{}'", s.track, s.label, s.active, s.finished, s.packets, s.silentPackets, s.errors, s.opens, s.driftErrorHns / 1e4, s.seeks, s.leads, s.lastError);
        }
    }
    if let Some((before, tsc0)) = base {
        let after = threadCycles();
        let span = (unsafe { std::arch::x86_64::_rdtsc() } - tsc0) as f64;
        let mut groups: std::collections::BTreeMap<String, (usize, f64)> = std::collections::BTreeMap::new();
        for (id, (name, c)) in &after {
            let prev = before.get(id).map(|v| v.1).unwrap_or(0);
            let label = if name.starts_with("lance-audio-pid") { "lance-audio-pid*".to_string() } else if name.is_empty() { "(unnamed)".to_string() } else { name.clone() };
            let g = groups.entry(label).or_default();
            g.0 += 1;
            g.1 += (c - prev) as f64 / span * 100.0;
        }
        let total: f64 = groups.values().map(|g| g.1).sum();
        for (name, (n, pct)) in &groups {
            eprintln!("cpu {name} x{n}: {pct:.3}% of one core");
        }
        eprintln!("cpu total: {total:.3}% of one core");
    }
    engine.stop();
    eprintln!("stopped");
}
