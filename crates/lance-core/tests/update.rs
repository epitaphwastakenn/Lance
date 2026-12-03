mod common {
    pub mod fakerelease;
}

use common::fakerelease::{Fail, FakeRelease, Release};
use lance_core::updater::hash::sha256File;
use lance_core::updater::{Mode, Spawner, UpdateHost, Updater, UpdaterOptions, Ver};
use lance_core::winhttp::UrlPolicy;
use lance_ipc::{UpdateConfig, UpdateInfo, UpdateState};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const setupBytes: usize = 1_500_000;

struct FakeHost {
    cfg: Mutex<UpdateConfig>,
    blocked: Mutex<Option<&'static str>>,
    emits: Mutex<Vec<UpdateInfo>>,
    quits: AtomicUsize,
    quitAt: Mutex<Option<Instant>>,
}

impl FakeHost {
    fn new(cfg: UpdateConfig) -> Arc<FakeHost> {
        Arc::new(FakeHost { cfg: Mutex::new(cfg), blocked: Mutex::new(None), emits: Mutex::new(Vec::new()), quits: AtomicUsize::new(0), quitAt: Mutex::new(None) })
    }

    fn block(&self, b: Option<&'static str>) {
        *self.blocked.lock().unwrap() = b;
    }

    fn states(&self) -> Vec<UpdateState> {
        let mut out: Vec<UpdateState> = Vec::new();
        for e in self.emits.lock().unwrap().iter() {
            if out.last() != Some(&e.state) {
                out.push(e.state);
            }
        }
        out
    }

    fn lastState(&self) -> Option<UpdateState> {
        self.emits.lock().unwrap().last().map(|e| e.state)
    }

    fn quits(&self) -> usize {
        self.quits.load(Ordering::Acquire)
    }
}

impl UpdateHost for FakeHost {
    fn blocker(&self) -> Option<&'static str> {
        *self.blocked.lock().unwrap()
    }

    fn updateConfig(&self) -> UpdateConfig {
        self.cfg.lock().unwrap().clone()
    }

    fn emit(&self, info: &UpdateInfo) {
        self.emits.lock().unwrap().push(info.clone());
    }

    fn refreshTray(&self) {}

    fn quit(&self) {
        self.quits.fetch_add(1, Ordering::AcqRel);
        *self.quitAt.lock().unwrap() = Some(Instant::now());
    }
}

struct Spawned {
    exe: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
    at: Instant,
}

#[derive(Default)]
struct FakeSpawner {
    calls: Mutex<Vec<Spawned>>,
    fail: AtomicBool,
}

impl Spawner for FakeSpawner {
    fn spawn(&self, exe: &Path, args: &[String], cwd: &Path) -> std::io::Result<u32> {
        self.calls.lock().unwrap().push(Spawned { exe: exe.to_path_buf(), args: args.to_vec(), cwd: cwd.to_path_buf(), at: Instant::now() });
        if self.fail.load(Ordering::Acquire) {
            return Err(std::io::Error::from_raw_os_error(5));
        }
        Ok(4_000_000_000)
    }
}

fn payload(size: usize) -> Vec<u8> {
    let mut x = 0x2545_f491_4f6c_dd1du64;
    (0..size)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

struct Rig {
    server: FakeRelease,
    host: Arc<FakeHost>,
    spawner: Arc<FakeSpawner>,
    root: PathBuf,
    dir: PathBuf,
    exeDir: PathBuf,
    size: usize,
}

impl Rig {
    fn new(name: &str, fail: Fail, size: usize, cfg: UpdateConfig) -> Rig {
        let root = lance_core::util::testDir(name);
        let dir = root.join("updates");
        let exeDir = root.join("Programas").join("Lance");
        std::fs::create_dir_all(&exeDir).unwrap();
        let server = FakeRelease::start(0, Release { tag: "v1.1.0".into(), setup: Arc::new(payload(size)), fail }, false).unwrap();
        Rig { server, host: FakeHost::new(cfg), spawner: Arc::new(FakeSpawner::default()), root, dir, exeDir, size }
    }

    fn options(&self) -> UpdaterOptions {
        UpdaterOptions {
            apiBase: self.server.base(),
            policy: UrlPolicy::only(&format!("http://127.0.0.1:{}", self.server.port)),
            dir: self.dir.clone(),
            exeDir: self.exeDir.clone(),
            current: "1.0.0".parse::<Ver>().unwrap(),
            mode: Mode::Installed,
            firstDelay: Duration::ZERO,
            interval: Duration::from_secs(3600),
            minGap: Duration::ZERO,
            retryDelay: Duration::from_millis(100),
            blockedPoll: Duration::from_millis(100),
            quitDelay: Duration::from_millis(500),
            manualGap: Duration::ZERO,
            bytesPerSecond: 0,
            spawner: self.spawner.clone(),
        }
    }

    fn start(&self) -> Arc<Updater> {
        Updater::start(self.options(), self.host.clone())
    }

    fn setup(&self) -> PathBuf {
        self.dir.join("Lance-Setup-1.1.0.exe")
    }

    fn part(&self) -> PathBuf {
        self.dir.join("Lance-Setup-1.1.0.exe.part")
    }

    fn rangeLines(&self) -> Vec<String> {
        self.server.log().into_iter().filter(|l| l.contains("Range: bytes=")).collect()
    }

    fn waitReady(&self, u: &Updater) {
        waitFor("ready", Duration::from_secs(60), || u.info().state == UpdateState::Ready && self.host.lastState() == Some(UpdateState::Ready));
    }

    fn finish(self, u: Arc<Updater>) {
        u.stop();
        drop(u);
        let root = self.root.clone();
        drop(self);
        let _ = std::fs::remove_dir_all(root);
    }
}

fn waitFor(what: &str, timeout: Duration, mut done: impl FnMut() -> bool) {
    let until = Instant::now() + timeout;
    while !done() {
        assert!(Instant::now() < until, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn settle(d: Duration) {
    std::thread::sleep(d);
}

#[test]
fn checkDownloadAndReady() {
    let r = Rig::new("upd-ready", Fail::None, setupBytes, UpdateConfig::default());
    let u = r.start();
    r.waitReady(&u);
    let info = u.info();
    assert_eq!((info.current.as_str(), info.latest.as_str(), info.mode.as_str()), ("1.0.0", "1.1.0", "installed"));
    assert_eq!((info.downloaded, info.total), (r.size as u64, r.size as u64));
    assert!(info.canInstall && info.errorCode.is_empty() && info.blockedBy.is_empty(), "{info:?}");
    assert_eq!(sha256File(&r.setup(), None).unwrap(), r.server.sha());
    assert!(!r.part().exists());
    let f = lance_core::updater::state::load(&r.dir);
    let d = f.downloaded.expect("downloaded in state.json");
    assert_eq!((d.version.as_str(), d.sha256.as_str(), d.size), ("1.1.0", r.server.sha().as_str(), r.size as u64));
    assert_eq!(f.etag, "\"1\"");
    let states = r.host.states();
    let from = states.iter().position(|s| *s == UpdateState::Checking).expect("a checking event");
    assert_eq!(&states[from..], &[UpdateState::Checking, UpdateState::Downloading, UpdateState::Ready], "{states:?}");
    assert_eq!(r.server.setupTransfers(), 1);
    assert!(r.rangeLines().is_empty());
    r.finish(u);
}

#[test]
fn secondCheckIsNotModified() {
    let r = Rig::new("upd-304", Fail::None, setupBytes, UpdateConfig::default());
    let u = r.start();
    r.waitReady(&u);
    let info = u.checkManual().expect("manual check");
    assert_eq!(info.state, UpdateState::Ready);
    let log = r.server.log();
    let latest: Vec<&String> = log.iter().filter(|l| l.contains("/releases/latest")).collect();
    assert_eq!(latest.len(), 2, "{log:#?}");
    assert!(latest[1].contains("if-none-match=\"1\"") && latest[1].ends_with("-> 304"), "{}", latest[1]);
    assert_eq!(r.server.setupTransfers(), 1);
    assert_eq!(u.info().state, UpdateState::Ready);
    assert!(r.setup().exists());
    r.finish(u);
}

#[test]
fn truncatedTransferResumes() {
    let r = Rig::new("upd-resume", Fail::Truncate, 2_000_000, UpdateConfig::default());
    let u = r.start();
    r.waitReady(&u);
    let ranges = r.rangeLines();
    assert_eq!(ranges.len(), 1, "{:#?}", r.server.log());
    let at: u64 = ranges[0].split("Range: bytes=").nth(1).and_then(|s| s.split('-').next()).and_then(|n| n.parse().ok()).unwrap();
    assert!(at > 0 && at < r.size as u64, "{}", ranges[0]);
    assert!(ranges[0].ends_with("-> 206"), "{}", ranges[0]);
    assert_eq!(sha256File(&r.setup(), None).unwrap(), r.server.sha());
    assert_eq!(r.server.setupTransfers(), 2);
    r.finish(u);
}

#[test]
fn badHashIsRejectedThreeTimes() {
    let r = Rig::new("upd-hash", Fail::Hash, 600_000, UpdateConfig::default());
    let u = r.start();
    waitFor("three failed downloads", Duration::from_secs(60), || u.stateFile().attemptOf("1.1.0").downloads == 3 && u.info().state == UpdateState::Failed);
    settle(Duration::from_millis(800));
    let info = u.info();
    assert_eq!((info.state, info.errorCode.as_str()), (UpdateState::Failed, "checksum"), "{info:?}");
    assert!(info.error.contains("sha256"), "{}", info.error);
    assert_eq!(r.server.setupTransfers(), 3);
    assert_eq!(u.stateFile().attemptOf("1.1.0").downloads, 3);
    assert!(!r.part().exists() && !r.setup().exists());
    assert!(!r.host.states().contains(&UpdateState::Ready));
    assert!(u.stateFile().downloaded.is_none());
    r.finish(u);
}

#[test]
fn evilRedirectIsRefused() {
    let r = Rig::new("upd-evil", Fail::RedirectEvil, 300_000, UpdateConfig::default());
    let u = r.start();
    waitFor("network error", Duration::from_secs(30), || u.info().errorCode == "network");
    let info = u.info();
    assert!(info.error.contains("example.invalid"), "{}", info.error);
    let log = r.server.log();
    assert_eq!(log.iter().filter(|l| l.contains("-> 302 http://example.invalid/x")).count(), 1, "{log:#?}");
    assert!(!log.iter().any(|l| l.contains("/cdn/Lance-Setup.exe")), "{log:#?}");
    assert_eq!(r.server.setupTransfers(), 0);
    assert!(!r.part().exists() && !r.setup().exists());
    settle(Duration::from_millis(500));
    assert_eq!(r.server.count("/dl/v1.1.0/Lance-Setup.exe"), 1);
    r.finish(u);
}

#[test]
fn rateLimitPostponesTheNextCheck() {
    let r = Rig::new("upd-rate", Fail::RateLimit, 1000, UpdateConfig::default());
    let u = r.start();
    waitFor("rate limited", Duration::from_secs(30), || u.info().errorCode == "rateLimited");
    let f = u.stateFile();
    assert!(f.nextCheckUnix >= r.server.rateReset(), "{} < {}", f.nextCheckUnix, r.server.rateReset());
    assert!(f.latest.is_none());
    settle(Duration::from_millis(1500));
    assert_eq!(r.server.count("/releases/latest"), 1, "{:#?}", r.server.log());
    assert_eq!(r.server.log().len(), 1);
    r.finish(u);
}

#[test]
fn checksOffMeansNoTraffic() {
    let r = Rig::new("upd-off", Fail::None, 1000, UpdateConfig { check: false, ..Default::default() });
    let u = r.start();
    settle(Duration::from_millis(1500));
    assert!(r.server.log().is_empty(), "{:#?}", r.server.log());
    let info = u.info();
    assert_eq!((info.state, info.errorCode.as_str(), info.canInstall), (UpdateState::Disabled, "disabled", false));
    assert_eq!(u.checkManual().unwrap_err().code, "update.disabled");
    assert_eq!(u.installManual().unwrap_err().code, "update.disabled");
    assert!(r.server.log().is_empty());
    r.finish(u);
}

#[test]
fn blockerPausesAndResumesTheDownload() {
    let size = 3 * 1024 * 1024;
    let r = Rig::new("upd-busy", Fail::None, size, UpdateConfig::default());
    let mut o = r.options();
    o.bytesPerSecond = 1024 * 1024;
    let u = Updater::start(o, r.host.clone());
    waitFor("download under way", Duration::from_secs(30), || {
        let i = u.info();
        i.state == UpdateState::Downloading && i.downloaded >= 256 * 1024
    });
    r.host.block(Some("recording"));
    waitFor("paused", Duration::from_secs(10), || {
        let i = u.info();
        i.state == UpdateState::Available && i.blockedBy == "recording"
    });
    let info = u.info();
    assert!(!info.canInstall, "{info:?}");
    let have = std::fs::metadata(r.part()).map(|m| m.len()).unwrap_or(0);
    assert!(have > 0 && have < size as u64, "{have}");
    let err = u.installManual().unwrap_err();
    assert_eq!(err.code, "update.busy");
    let transfers = r.server.setupTransfers();
    settle(Duration::from_millis(600));
    assert_eq!(r.server.setupTransfers(), transfers);
    assert_ne!(u.info().state, UpdateState::Downloading);
    assert_eq!(std::fs::metadata(r.part()).map(|m| m.len()).unwrap_or(0), have);
    r.host.block(None);
    r.waitReady(&u);
    let ranges = r.rangeLines();
    assert_eq!(ranges.len(), 1, "{:#?}", r.server.log());
    assert!(ranges[0].contains(&format!("Range: bytes={have}-")), "{} vs {have}", ranges[0]);
    assert_eq!(sha256File(&r.setup(), None).unwrap(), r.server.sha());
    assert!(r.spawner.calls.lock().unwrap().is_empty());
    r.finish(u);
}

#[test]
fn manualInstallSpawnsTheInstallerAndQuits() {
    let r = Rig::new("upd-install", Fail::None, setupBytes, UpdateConfig::default());
    let u = r.start();
    r.waitReady(&u);
    let accepted = u.installManual().expect("install accepted");
    assert!(accepted.accepted);
    waitFor("quit", Duration::from_secs(15), || r.host.quits() == 1);
    let f = u.stateFile();
    let inst = f.installing.clone().expect("installing recorded");
    assert_eq!((inst.version.as_str(), inst.from.as_str(), inst.trigger.as_str(), inst.relaunchUi, inst.installerPid), ("1.1.0", "1.0.0", "manual", false, 4_000_000_000));
    assert_eq!(f.attemptOf("1.1.0").installs, 1);
    let calls = r.spawner.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    let c = &calls[0];
    assert_eq!(c.exe, r.setup());
    assert_eq!(c.cwd, r.dir);
    let result = r.dir.join(format!("result-{}.json", inst.attemptId));
    let expected = vec!["/UPDATE".to_string(), format!("/WAITPID={}", std::process::id()), "/RELAUNCH=core".into(), format!("/RESULT={}", result.display()), format!("/D={}", r.exeDir.display())];
    assert_eq!(c.args, expected);
    let quitAt = r.host.quitAt.lock().unwrap().expect("quit time");
    let waited = quitAt.duration_since(c.at);
    assert!(waited >= Duration::from_millis(450) && waited < Duration::from_secs(5), "{waited:?}");
    drop(calls);
    let info = u.info();
    assert_eq!((info.state, info.canInstall), (UpdateState::Installing, false));
    assert_eq!(r.host.lastState(), Some(UpdateState::Installing));
    let again = u.installManual().expect("second request");
    assert_eq!((again.accepted, again.state), (true, UpdateState::Installing));
    settle(Duration::from_millis(800));
    assert_eq!(r.host.quits(), 1);
    assert_eq!(r.spawner.calls.lock().unwrap().len(), 1);
    let onDisk = lance_core::updater::state::load(&r.dir);
    assert_eq!(onDisk.installing.map(|i| i.attemptId), Some(inst.attemptId));
    r.finish(u);
}

#[test]
fn failedSpawnNeverAnnouncesInstalling() {
    let r = Rig::new("upd-spawnfail", Fail::None, setupBytes, UpdateConfig::default());
    r.spawner.fail.store(true, Ordering::Release);
    let u = r.start();
    r.waitReady(&u);
    u.installManual().expect("install accepted");
    waitFor("installFailed", Duration::from_secs(15), || u.info().errorCode == "installFailed" && r.host.lastState() == Some(u.info().state));
    settle(Duration::from_millis(800));
    assert_eq!(r.spawner.calls.lock().unwrap().len(), 1);
    assert!(!r.host.states().contains(&UpdateState::Installing), "{:?}", r.host.states());
    assert_eq!(r.host.quits(), 0);
    assert!(u.stateFile().installing.is_none());
    assert!(u.info().state != UpdateState::Installing);
    r.finish(u);
}

#[test]
fn autoOffOnlyAnnounces() {
    let r = Rig::new("upd-noauto", Fail::None, setupBytes, UpdateConfig { auto: false, ..Default::default() });
    let u = r.start();
    waitFor("available", Duration::from_secs(30), || u.info().state == UpdateState::Available && r.host.lastState() == Some(UpdateState::Available));
    settle(Duration::from_millis(800));
    let info = u.info();
    assert_eq!((info.state, info.latest.as_str(), info.downloaded, info.total, info.canInstall), (UpdateState::Available, "1.1.0", 0, r.size as u64, true));
    assert_eq!(r.server.count("Lance-Setup.exe"), 0, "{:#?}", r.server.log());
    assert!(!r.part().exists() && !r.setup().exists());
    assert!(!r.host.states().contains(&UpdateState::Downloading));
    r.finish(u);
}
