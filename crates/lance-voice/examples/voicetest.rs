use lance_voice::{VoiceEngine, VoiceLang, VoiceSettings, WavRecognizer, calibrateFromWavs, readWav16k, recognizeWav};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

fn settings(root: &Path) -> VoiceSettings {
    let language = VoiceLang::parse(&std::env::var("LANCE_LANG").unwrap_or_else(|_| "pt-BR".into()));
    let mut config = lance_ipc::VoiceConfig::default();
    if let Ok(a) = std::env::var("LANCE_ALIASES") {
        let list = a.split(',').map(String::from).collect();
        match language {
            VoiceLang::PtBr => config.wakeWords[0].aliases = list,
            VoiceLang::En => config.wakeWords[0].aliasesEn = list
        }
    }
    if let Ok(m) = std::env::var("LANCE_MIC") {
        config.micDeviceId = Some(m);
    }
    let model = match language {
        VoiceLang::PtBr => "vosk-model",
        VoiceLang::En => "vosk-model-en"
    };
    VoiceSettings { config, modelDir: root.join("third_party").join(model), voskDir: root.join("third_party").join("vosk"), language }
}

fn processCycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn QueryProcessCycleTime(p: isize, c: *mut u64) -> i32;
    }
    let mut c = 0u64;
    unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut c) };
    c
}

fn workingSetMb() -> f64 {
    #[repr(C)]
    #[derive(Default)]
    struct Counters { cb: u32, faults: u32, peakWs: usize, ws: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(p: isize, c: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, ..Default::default() };
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    c.ws as f64 / 1048576.0
}

fn processCpu() -> Duration {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetProcessTimes(p: isize, c: *mut u64, e: *mut u64, k: *mut u64, u: *mut u64) -> i32;
    }
    let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u) };
    Duration::from_nanos((k + u) * 100)
}

fn wavCases(root: &Path, dir: &Path) {
    let s = settings(root);
    let tsv = std::fs::read_to_string(dir.join("cases.tsv")).unwrap();
    let mut live = WavRecognizer::new(&s).unwrap();
    let mut test = WavRecognizer::new(&s).unwrap();
    test.setTestMode(true);
    println!("aliases {:?}", live.aliases());
    let mut pass = 0;
    let mut total = 0;
    let mut finals = Vec::new();
    let mut computes = Vec::new();
    for line in tsv.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        let (name, expected, text) = (f[0], f[3], f[4]);
        let path = dir.join(format!("{name}.wav"));
        let heard = recognizeWav(&s, &path).unwrap();
        let samples = readWav16k(&path).unwrap();
        let reports = live.recognizeSamples(&samples);
        let testReports = test.recognizeSamples(&samples);
        let got = if heard.accepted { heard.command.clone().unwrap_or_default() } else { "-".to_string() };
        let gotPersistent = reports.iter().find(|r| r.heard.accepted).and_then(|r| r.heard.command.clone()).unwrap_or_else(|| "-".to_string());
        let ok = got == expected && gotPersistent == expected;
        total += 1;
        if ok {
            pass += 1;
        }
        for r in &reports {
            finals.push(r.finalizeMs);
            computes.push((r.computeMs, (r.endMs - r.startMs) as f64));
        }
        let fullText = testReports.iter().map(|r| r.heard.text.clone()).collect::<Vec<_>>().join(" | ");
        let timing = reports.iter().map(|r| format!("{:.1}/{:.1}ms@{}ms", r.computeMs, r.finalizeMs, r.endMs - r.startMs)).collect::<Vec<_>>().join(",");
        println!(
            "{}\t{}\t{}\texpected={}\tgot={}\tconf={:.2}\treason={}\theard=\"{}\"\tsaid=\"{}\"\ttiming={}",
            if ok { "PASS" } else { "FAIL" },
            name,
            reports.len(),
            expected,
            got,
            heard.confidence,
            heard.reason.unwrap_or_default(),
            fullText,
            text,
            timing
        );
    }
    finals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let avgFinal = finals.iter().sum::<f64>() / finals.len().max(1) as f64;
    let rtf = computes.iter().map(|c| c.0).sum::<f64>() / computes.iter().map(|c| c.1).sum::<f64>().max(1.0);
    println!("result {pass}/{total}");
    println!("finalize ms: avg {:.2} max {:.2}; utterance compute/audio ratio {:.4}", avgFinal, finals.last().copied().unwrap_or(0.0), rtf);
}

fn live(root: &Path, seconds: u64, testMode: bool) {
    let s = settings(root);
    let heardCount = Arc::new(AtomicU32::new(0));
    let hc = heardCount.clone();
    let t0 = Instant::now();
    let cpu0 = processCpu();
    let engine = VoiceEngine::start(s, Box::new(|c| println!("COMMAND {c:?}")), Box::new(move |h| {
        hc.fetch_add(1, Ordering::Relaxed);
        println!("HEARD {:?}", h);
    }))
    .unwrap();
    engine.setTestMode(testMode);
    let startCost = t0.elapsed();
    let cpuStart = processCpu();
    let cyc0 = processCycles();
    let tsc0 = unsafe { core::arch::x86_64::_rdtsc() };
    println!("working set {:.1} MB", workingSetMb());
    println!("engine started in {:.0} ms (startup cpu {:.0} ms), state {:?}", startCost.as_secs_f64() * 1000.0, (cpuStart - cpu0).as_secs_f64() * 1000.0, engine.state());
    let w0 = Instant::now();
    let mut states = std::collections::BTreeMap::new();
    while w0.elapsed() < Duration::from_secs(seconds) {
        std::thread::sleep(Duration::from_millis(250));
        if w0.elapsed().as_millis() % 10000 < 250 {
            println!("t={:.0}s {:?}", w0.elapsed().as_secs_f64(), engine.stats());
        }
        *states.entry(format!("{:?}", engine.state())).or_insert(0u32) += 1;
    }
    let wall = w0.elapsed();
    let cpu = processCpu() - cpuStart;
    let cyc = processCycles() - cyc0;
    let tsc = unsafe { core::arch::x86_64::_rdtsc() } - tsc0;
    println!("cycles {} over tsc {} => {:.4}% of one core (cycle-accurate); stats {:?}", cyc, tsc, cyc as f64 / tsc as f64 * 100.0, engine.stats());
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let ofCore = cpu.as_secs_f64() / wall.as_secs_f64() * 100.0;
    println!("wall {:.1}s cpu {:.3}s => {:.3}% of one core, {:.4}% of machine ({} logical cpus); heard events {}; states {:?}", wall.as_secs_f64(), cpu.as_secs_f64(), ofCore, ofCore / cores, cores, heardCount.load(Ordering::Relaxed), states);
    let t = Instant::now();
    engine.stop();
    println!("stopped in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
}

fn calibration(root: &Path, dir: &Path, word: &str, files: &[String]) {
    let s = settings(root);
    let paths: Vec<PathBuf> = files.iter().map(|f| dir.join(f)).collect();
    let t = Instant::now();
    let r = calibrateFromWavs(&s, word, &paths).unwrap();
    println!("calibration {:?} in {:.0} ms", r, t.elapsed().as_secs_f64() * 1000.0);
}

struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, r: &log::Record) {
        eprintln!("[{}] {}", r.level(), r.args());
    }

    fn flush(&self) {}
}

static logger: StderrLog = StderrLog;

fn liveCalibration(root: &Path, samples: u32) {
    let engine = VoiceEngine::start(settings(root), Box::new(|c| println!("COMMAND {c:?}")), Box::new(|h| println!("HEARD {h:?}"))).unwrap();
    let words: Vec<String> = ["Jarvis", "jarbas", "clipe", "clipar", "gravação", "ei jarbas"].iter().map(|s| s.to_string()).collect();
    println!("checkWords {:?}", engine.checkWords(&words));
    std::thread::sleep(Duration::from_millis(500));
    let t = Instant::now();
    let r = engine.calibrate("Jarvis", samples, &|p| println!("progress {:?} at {:.1}s", p, t.elapsed().as_secs_f64()));
    println!("calibrate -> {:?} after {:.1}s", r, t.elapsed().as_secs_f64());
    engine.stop();
}

fn main() {
    let _ = log::set_logger(&logger).map(|_| log::set_max_level(log::LevelFilter::Info));
    let args: Vec<String> = std::env::args().collect();
    let root = PathBuf::from(&args[2]);
    match args[1].as_str() {
        "wav" => wavCases(&root, Path::new(&args[3])),
        "live" => live(&root, args[3].parse().unwrap(), args.get(4).map(|s| s == "test").unwrap_or(false)),
        "livecal" => liveCalibration(&root, args[3].parse().unwrap()),
        "calib" => calibration(&root, Path::new(&args[3]), &args[4], &args[5..]),
        _ => eprintln!("usage: voicetest wav|live|calib <root> ...")
    }
}
