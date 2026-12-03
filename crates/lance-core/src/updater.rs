pub mod apply;
pub mod download;
pub mod hash;
pub mod release;
pub mod state;

use crate::config::ConfigStore;
use crate::i18n::Msg;
use crate::paths;
use crate::util::{isoLocal, nowUnix};
use crate::winhttp::{Http, UrlPolicy};
use apply::{InstallTrigger, Reconciled, StartupFacts};
use download::{Control, DownloadError};
use lance_ipc::{InstallAccepted, UpdateConfig, UpdateInfo, UpdateState};
use parking_lot::{Condvar, Mutex};
use release::{GhRelease, Ignored, ShaError};
use state::{Downloaded, Installing, Latest, UpdateFile};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

pub use apply::{Mode, ProcessSpawner, Spawner};
pub use release::Ver;

pub const githubApi: &str = "https://api.github.com/repos/epitaphwastakenn/Lance";
const maxJsonBytes: usize = 1024 * 1024;
const maxSumsBytes: usize = 64 * 1024;
const maxChecksumDownloads: u32 = 3;
const recentUpdate: u64 = 24 * 3600;
const manualWait: Duration = Duration::from_secs(25);
const idleTick: Duration = Duration::from_secs(2);
const progressEvery: Duration = Duration::from_millis(500);
const installerGrace: Duration = Duration::from_secs(5);
const quitBusyLimit: Duration = Duration::from_secs(600);

pub trait UpdateHost: Send + Sync {
    fn blocker(&self) -> Option<&'static str>;
    fn updateConfig(&self) -> UpdateConfig;
    fn emit(&self, info: &UpdateInfo);
    fn refreshTray(&self);
    fn quit(&self);
}

#[derive(Clone)]
pub struct UpdaterOptions {
    pub apiBase: String,
    pub policy: UrlPolicy,
    pub dir: PathBuf,
    pub exeDir: PathBuf,
    pub current: Ver,
    pub mode: Mode,
    pub firstDelay: Duration,
    pub interval: Duration,
    pub minGap: Duration,
    pub retryDelay: Duration,
    pub blockedPoll: Duration,
    pub quitDelay: Duration,
    pub manualGap: Duration,
    pub bytesPerSecond: u64,
    pub spawner: Arc<dyn Spawner>,
}

fn envValue(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

impl UpdaterOptions {
    pub fn production() -> Self {
        let exeDir = paths::exeDir();
        Self {
            apiBase: githubApi.into(),
            policy: UrlPolicy::github(),
            dir: paths::updatesDir(),
            mode: apply::detectMode(&exeDir, cfg!(debug_assertions)),
            exeDir,
            current: env!("CARGO_PKG_VERSION").parse().unwrap_or_default(),
            firstDelay: Duration::from_secs(60),
            interval: Duration::from_secs(6 * 3600),
            minGap: Duration::from_secs(30 * 60),
            retryDelay: Duration::from_secs(15 * 60),
            blockedPoll: Duration::from_secs(30),
            quitDelay: Duration::from_millis(500),
            manualGap: Duration::from_secs(60),
            bytesPerSecond: 4 * 1024 * 1024,
            spawner: Arc::new(ProcessSpawner),
        }
    }

    pub fn fromEnv() -> Self {
        let mut o = Self::production();
        let names = ["LANCE_UPDATE_URL", "LANCE_UPDATE_DELAY", "LANCE_UPDATE_INTERVAL", "LANCE_VERSION_OVERRIDE"];
        let home = std::env::var_os("LANCE_HOME").is_some_and(|v| !v.is_empty());
        if !home {
            for n in names.iter().filter(|n| envValue(n).is_some()) {
                log::warn!("update: {n} ignored because LANCE_HOME is not set");
            }
            return o;
        }
        if let Some(url) = envValue("LANCE_UPDATE_URL") {
            o.apiBase = url.trim_end_matches('/').to_string();
            o.policy = UrlPolicy::only(&url);
        }
        if let Some(d) = envValue("LANCE_UPDATE_DELAY").and_then(|v| v.parse::<u64>().ok()) {
            o.firstDelay = Duration::from_secs(d);
        }
        if let Some(i) = envValue("LANCE_UPDATE_INTERVAL").and_then(|v| v.parse::<u64>().ok()).filter(|&i| i > 0) {
            o.interval = Duration::from_secs(i);
            o.minGap = Duration::ZERO;
        }
        if let Some(v) = envValue("LANCE_VERSION_OVERRIDE").and_then(|v| v.parse::<Ver>().ok()) {
            o.current = v;
        }
        if names.iter().any(|n| envValue(n).is_some()) {
            log::info!("update: test overrides: api {} delay {} s interval {} s current {}", o.apiBase, o.firstDelay.as_secs(), o.interval.as_secs(), o.current);
        }
        o
    }
}

pub fn firstCheckAt(file: &UpdateFile, now: u64, firstDelay: Duration, minGap: Duration, interval: Duration) -> u64 {
    let base = now + firstDelay.as_secs();
    let last = file.lastCheckUnix;
    if last == 0 || last > now || now - last >= minGap.as_secs() {
        return base;
    }
    let cap = now + interval.as_secs() + interval.as_secs() / 10 + 6 * 3600 + 60;
    let next = if file.nextCheckUnix > now && file.nextCheckUnix <= cap { file.nextCheckUnix } else { last + interval.as_secs() };
    base.max(next)
}

pub fn backoff(failures: u32, interval: Duration) -> Duration {
    let step = match failures {
        0 | 1 => Duration::from_secs(15 * 60),
        2 => Duration::from_secs(3600),
        _ => interval,
    };
    step.min(interval)
}

pub fn jittered(interval: Duration, unit: f64) -> Duration {
    interval.mul_f64(0.9 + 0.2 * unit.clamp(0.0, 1.0))
}

pub fn rateLimitUntil(now: u64, remaining: Option<&str>, reset: Option<&str>, retryAfter: Option<&str>) -> u64 {
    let reset = reset.and_then(|r| r.trim().parse::<u64>().ok());
    if remaining.is_some_and(|r| r.trim() == "0") {
        if let Some(r) = reset {
            return r.max(now) + 60;
        }
    }
    let wait = retryAfter.and_then(|r| r.trim().parse::<u64>().ok()).unwrap_or(3600).clamp(60, 6 * 3600);
    now + wait
}

pub fn target(file: &UpdateFile, current: Ver, skip: Option<Ver>) -> Option<&Latest> {
    let l = file.latest.as_ref()?;
    let v = l.ver()?;
    (v > current && Some(v) != skip).then_some(l)
}

pub fn dropInstalled(dir: &Path, file: &mut UpdateFile, current: Ver) -> bool {
    let old = |v: &str| v.parse::<Ver>().is_ok_and(|v| v <= current);
    let mut changed = false;
    if let Some(d) = file.downloaded.clone().filter(|d| old(&d.version)) {
        let _ = std::fs::remove_file(dir.join(&d.file));
        file.downloaded = None;
        changed = true;
    }
    let before = file.attempts.len();
    file.attempts.retain(|v, _| !old(v));
    changed || file.attempts.len() != before
}

pub fn readyFor(dir: &Path, file: &UpdateFile, l: &Latest) -> bool {
    file.downloaded.as_ref().is_some_and(|d| d.version == l.version && d.sha256.eq_ignore_ascii_case(&l.sha256) && d.size == l.setupSize && dir.join(&d.file).is_file())
}

fn today(now: u64) -> u64 {
    now / 86_400
}

pub fn downloadAllowed(file: &UpdateFile, version: &str, now: u64) -> bool {
    let a = file.attemptOf(version);
    a.downloads < maxChecksumDownloads || a.downloadDay != today(now)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    Checking,
    Downloading,
    Installing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateTip {
    Ready(String),
    Updated(String),
}

struct Runtime {
    file: UpdateFile,
    phase: Phase,
    done: u64,
    total: u64,
    error: Option<(String, String)>,
    nextCheck: Instant,
    checkNow: bool,
    checksDone: u64,
    pendingInstall: Option<bool>,
    lastReconcile: Option<Instant>,
    unpaced: bool,
    downloadAt: Option<Instant>,
    downloadFailures: u32,
    lastManual: Option<Instant>,
    stop: bool,
    lastEmitted: Option<UpdateInfo>,
    lastProgress: Option<Instant>,
}

pub struct Updater {
    o: UpdaterOptions,
    host: Arc<dyn UpdateHost>,
    rt: Mutex<Runtime>,
    cv: Condvar,
    cancel: Arc<AtomicBool>,
    checkOff: AtomicBool,
    autoOff: AtomicBool,
    quitting: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

enum Job {
    Stop,
    Check,
    Download,
    Install(bool),
}

enum Checked {
    Found(Latest, String),
    NotModified,
    Nothing(String, Ignored),
    NoRelease,
    RateLimited(u64, String),
    Checksum(String, String),
    Network(String),
}

fn checkRelease(http: &Http, apiBase: &str, etag: &str, current: Ver, skip: Option<Ver>) -> Checked {
    let url = format!("{}/releases/latest", apiBase.trim_end_matches('/'));
    let mut headers = vec![("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")];
    if !etag.is_empty() {
        headers.push(("If-None-Match", etag));
    }
    let mut r = match http.get(&url, &headers, true) {
        Ok(r) => r,
        Err(e) => return Checked::Network(format!("{e:#}")),
    };
    match r.status {
        200 => {}
        304 => return Checked::NotModified,
        404 => return Checked::NoRelease,
        403 | 429 => {
            let until = rateLimitUntil(nowUnix(), r.header("x-ratelimit-remaining").as_deref(), r.header("x-ratelimit-reset").as_deref(), r.header("Retry-After").as_deref());
            return Checked::RateLimited(until, format!("HTTP {} from {}", r.status, r.finalUrl));
        }
        s => return Checked::Network(format!("HTTP {s} from {}", r.finalUrl)),
    }
    let newEtag = r.header("ETag").unwrap_or_default();
    let body = match r.readToEnd(maxJsonBytes) {
        Ok(b) => b,
        Err(e) => return Checked::Network(format!("{e:#}")),
    };
    drop(r);
    let rel: GhRelease = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(e) => return Checked::Network(format!("bad release JSON: {e}")),
    };
    let c = match release::select(&rel, current, skip) {
        Ok(c) => c,
        Err(why) => return Checked::Nothing(newEtag, why),
    };
    let mut s = match http.get(&c.sums.browser_download_url, &[("Accept", "application/octet-stream")], false) {
        Ok(s) => s,
        Err(e) => return Checked::Network(format!("{e:#}")),
    };
    if s.status != 200 {
        return Checked::Network(format!("HTTP {} from {}", s.status, s.finalUrl));
    }
    let text = match s.readToEnd(maxSumsBytes) {
        Ok(t) => String::from_utf8_lossy(&t).into_owned(),
        Err(e) => return Checked::Network(format!("{e:#}")),
    };
    let sha = match release::setupSha(&release::parseSums(&text), c.setup.digest.as_deref()) {
        Ok(h) => h,
        Err(ShaError::Missing) => return Checked::Checksum(format!("{} does not list {}", release::sumsAsset, release::setupAsset), newEtag),
        Err(ShaError::DigestMismatch) => return Checked::Checksum(format!("the asset digest and {} disagree for {}", release::sumsAsset, c.tag), newEtag),
    };
    let l = Latest { version: c.version.to_string(), tag: c.tag, notes: c.notes, publishedAt: c.publishedAt, pageUrl: c.pageUrl, setupUrl: c.setup.browser_download_url, setupSize: c.setup.size, sha256: sha };
    Checked::Found(l, newEtag)
}

fn reconcileOnDisk(o: &UpdaterOptions, file: &mut UpdateFile) -> Option<Reconciled> {
    let inst = file.installing.clone()?;
    let (result, alive) = apply::probeInstall(&o.dir, &inst);
    let outcome = apply::reconcile(file, o.current, nowUnix(), result, alive)?;
    apply::afterReconcile(&o.dir, &inst, &outcome);
    match &outcome {
        Reconciled::Success { from, to } => log::info!("update: reconcile: updated {from} -> {to} (attempt {})", inst.attemptId),
        Reconciled::Failed { code, message } => log::warn!("update: reconcile: install of {} failed (code {code}): {message}", inst.version),
        Reconciled::Busy { message } => log::warn!("update: reconcile: installer found Lance busy: {message}"),
        Reconciled::StillInstalling => log::info!("update: reconcile: installer pid {} still running", inst.installerPid),
    }
    if outcome != Reconciled::StillInstalling {
        if let Err(e) = state::save(&o.dir, file) {
            log::error!("update: saving state: {e:#}");
        }
    }
    Some(outcome)
}

enum PrepareError {
    Checksum(String),
    Other(String),
}

fn prepareInstaller(o: &UpdaterOptions, l: &Latest, attemptId: &str) -> Result<PathBuf, PrepareError> {
    let downloaded = o.dir.join(download::setupName(&l.version));
    download::verify(&downloaded, l.setupSize, &l.sha256, None).map_err(PrepareError::Checksum)?;
    let exe = apply::installerLocation(&o.dir, &o.exeDir, attemptId, &std::env::temp_dir(), &downloaded);
    if exe != downloaded {
        std::fs::copy(&downloaded, &exe).map_err(|e| PrepareError::Other(format!("copying the installer to {}: {e}", exe.display())))?;
        if let Err(e) = download::verify(&exe, l.setupSize, &l.sha256, None) {
            let _ = std::fs::remove_file(&exe);
            return Err(PrepareError::Checksum(e));
        }
    }
    Ok(exe)
}

fn spawnInstaller(o: &UpdaterOptions, l: &Latest, trigger: InstallTrigger, relaunchUi: bool) -> Result<Installing, PrepareError> {
    let attemptId = hash::randomId();
    let exe = prepareInstaller(o, l, &attemptId)?;
    let args = apply::installerArgs(std::process::id(), relaunchUi, &apply::resultPath(&o.dir, &attemptId), o.mode, &o.exeDir);
    std::fs::create_dir_all(&o.dir).ok();
    let pid = o.spawner.spawn(&exe, &args, &o.dir).map_err(|e| PrepareError::Other(format!("starting {}: {e}", exe.display())))?;
    log::info!("update: installing {} (trigger {}, pid {pid}): \"{}\" {}", l.version, trigger.name(), exe.display(), args.join(" "));
    Ok(Installing { version: l.version.clone(), from: o.current.to_string(), attemptId, installerPid: pid, startedUnix: nowUnix(), trigger: trigger.name().into(), relaunchUi, exe: exe.to_string_lossy().into_owned() })
}

fn recordInstall(file: &mut UpdateFile, inst: Installing) {
    let a = file.attempt(&inst.version);
    a.installs += 1;
    a.lastInstallUnix = inst.startedUnix;
    a.errorCode.clear();
    a.lastError.clear();
    file.installing = Some(inst);
}

fn forgetDownload(dir: &Path, file: &mut UpdateFile, version: &str) {
    let _ = std::fs::remove_file(dir.join(download::setupName(version)));
    if file.downloaded.as_ref().is_some_and(|d| d.version == version) {
        file.downloaded = None;
    }
}

pub fn startupApply(background: bool) -> bool {
    let o = UpdaterOptions::fromEnv();
    let config = ConfigStore::system().loadOrDefault();
    let mut file = state::load(&o.dir);
    if reconcileOnDisk(&o, &mut file) == Some(Reconciled::StillInstalling) {
        let pid = file.installing.as_ref().map_or(0, |i| i.installerPid);
        if !apply::waitInstaller(pid, installerGrace) || reconcileOnDisk(&o, &mut file) == Some(Reconciled::StillInstalling) {
            log::info!("update: an installer is running (pid {pid}); exiting");
            return true;
        }
    }
    let u = &config.updates;
    if !(u.check && u.auto) || !o.mode.canApply() {
        return false;
    }
    let skip = u.skipVersion.parse::<Ver>().ok();
    let facts = StartupFacts { check: u.check, auto: u.auto, mode: o.mode, uiRunning: apply::uiRunning(&o.exeDir), now: nowUnix() };
    let Some(version) = apply::startupTarget(&file, &facts, o.current, skip) else { return false };
    let Some(l) = file.latest.clone().filter(|l| l.version == version) else { return false };
    match spawnInstaller(&o, &l, InstallTrigger::Startup, !background) {
        Ok(inst) => {
            recordInstall(&mut file, inst);
            if let Err(e) = state::save(&o.dir, &file) {
                log::error!("update: saving state: {e:#}");
            }
            log::info!("update: startup install of {version} started; this core exits before capture starts");
            true
        }
        Err(PrepareError::Checksum(e)) => {
            log::warn!("update: startup install skipped, the installer failed verification: {e}");
            forgetDownload(&o.dir, &mut file, &version);
            let _ = state::save(&o.dir, &file);
            false
        }
        Err(PrepareError::Other(e)) => {
            log::error!("update: startup install failed: {e}");
            false
        }
    }
}

fn blockerMsg(b: &str) -> Msg {
    let code = match b {
        "recording" => "update.blocker.recording",
        "saving" => "update.blocker.saving",
        _ => "update.blocker.voiceTest",
    };
    Msg::new("update.busy").inner(Msg::new(code))
}

struct DownloadCtl<'a> {
    u: &'a Updater,
}

impl Control for DownloadCtl<'_> {
    fn blocker(&self) -> Option<&'static str> {
        self.u.host.blocker()
    }

    fn stopped(&self) -> bool {
        let rt = self.u.rt.lock();
        rt.stop || self.u.checkOff.load(Ordering::Acquire) || (self.u.autoOff.load(Ordering::Acquire) && rt.pendingInstall.is_none())
    }

    fn unpaced(&self) -> bool {
        let rt = self.u.rt.lock();
        rt.unpaced || rt.pendingInstall.is_some()
    }

    fn progress(&self, done: u64, total: u64) {
        let due = {
            let mut rt = self.u.rt.lock();
            rt.done = done;
            rt.total = total;
            let due = rt.lastProgress.is_none_or(|t| t.elapsed() >= progressEvery);
            if due {
                rt.lastProgress = Some(Instant::now());
            }
            due
        };
        if due {
            self.u.publish(false);
        }
    }

    fn cancelFlag(&self) -> Option<&AtomicBool> {
        Some(&self.u.cancel)
    }
}

impl Updater {
    pub fn start(o: UpdaterOptions, host: Arc<dyn UpdateHost>) -> Arc<Updater> {
        let mut file = state::load(&o.dir);
        reconcileOnDisk(&o, &mut file);
        if file.installing.is_none() && dropInstalled(&o.dir, &mut file, o.current) {
            log::info!("update: dropped downloads and attempts for versions up to {}", o.current);
            if let Err(e) = state::save(&o.dir, &file) {
                log::error!("update: saving state: {e:#}");
            }
        }
        let removed = download::cleanup(&o.dir, o.current, &file, SystemTime::now());
        if !removed.is_empty() {
            log::info!("update: removed old files: {}", removed.join(", "));
        }
        let now = nowUnix();
        let first = firstCheckAt(&file, now, o.firstDelay, o.minGap, o.interval);
        let cfg = host.updateConfig();
        log::info!("update: version {} ({}), first check in {} s, check {} auto {}", o.current, o.mode.name(), first.saturating_sub(now), cfg.check, cfg.auto);
        let rt = Runtime {
            file,
            phase: Phase::Idle,
            done: 0,
            total: 0,
            error: None,
            nextCheck: Instant::now() + Duration::from_secs(first.saturating_sub(now)),
            checkNow: false,
            checksDone: 0,
            pendingInstall: None,
            lastReconcile: None,
            unpaced: false,
            downloadAt: None,
            downloadFailures: 0,
            lastManual: None,
            stop: false,
            lastEmitted: None,
            lastProgress: None,
        };
        let u = Arc::new(Updater {
            o,
            host,
            rt: Mutex::new(rt),
            cv: Condvar::new(),
            cancel: Arc::new(AtomicBool::new(false)),
            checkOff: AtomicBool::new(!cfg.check),
            autoOff: AtomicBool::new(!cfg.auto),
            quitting: AtomicBool::new(false),
            thread: Mutex::new(None),
        });
        let me = u.clone();
        match std::thread::Builder::new().name("lance-update".into()).spawn(move || me.run()) {
            Ok(h) => *u.thread.lock() = Some(h),
            Err(e) => log::error!("update: can't start the update thread: {e}"),
        }
        u
    }

    pub fn options(&self) -> &UpdaterOptions {
        &self.o
    }

    pub fn stop(&self) {
        {
            let mut rt = self.rt.lock();
            rt.stop = true;
        }
        self.cancel.store(true, Ordering::Release);
        self.cv.notify_all();
        let handle = self.thread.lock().take();
        if let Some(h) = handle {
            if h.thread().id() == std::thread::current().id() {
                return;
            }
            let until = Instant::now() + Duration::from_secs(1);
            while !h.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }

    pub fn stateFile(&self) -> UpdateFile {
        self.rt.lock().file.clone()
    }

    pub fn closingForInstall(&self) -> bool {
        if self.quitting.load(Ordering::Acquire) {
            return true;
        }
        let rt = self.rt.lock();
        rt.phase == Phase::Installing || rt.file.installing.is_some()
    }

    fn forgetRelease(&self, rt: &mut Runtime) {
        if let Some(d) = rt.file.downloaded.clone() {
            forgetDownload(&self.o.dir, &mut rt.file, &d.version);
        }
        if let Some(l) = rt.file.latest.take() {
            let _ = std::fs::remove_file(self.o.dir.join(download::partName(&l.version)));
        }
    }

    fn skip(cfg: &UpdateConfig) -> Option<Ver> {
        cfg.skipVersion.parse().ok()
    }

    fn compute(&self, rt: &Runtime, cfg: &UpdateConfig, blocker: Option<&'static str>, now: u64) -> UpdateInfo {
        let f = &rt.file;
        let t = target(f, self.o.current, Self::skip(cfg));
        let ready = t.is_some_and(|l| readyFor(&self.o.dir, f, l));
        let attempt = t.map(|l| f.attemptOf(&l.version)).unwrap_or_default();
        let busyPhase = matches!(rt.phase, Phase::Checking | Phase::Downloading | Phase::Installing);
        let state = if !cfg.check {
            UpdateState::Disabled
        } else if rt.phase == Phase::Checking {
            UpdateState::Checking
        } else if rt.phase == Phase::Downloading {
            UpdateState::Downloading
        } else if rt.phase == Phase::Installing || f.installing.is_some() {
            UpdateState::Installing
        } else {
            match t {
                None => UpdateState::Idle,
                Some(_) if ready => {
                    if attempt.errorCode.is_empty() { UpdateState::Ready } else { UpdateState::Failed }
                }
                Some(_) => {
                    let failed = attempt.errorCode == "checksum" || rt.error.as_ref().is_some_and(|(c, _)| c == "noSpace" || c == "checksum");
                    if failed { UpdateState::Failed } else { UpdateState::Available }
                }
            }
        };
        let (mut errorCode, mut error) = match &rt.error {
            Some((c, e)) => (c.clone(), e.clone()),
            None if !busyPhase && t.is_some() => (attempt.errorCode.clone(), attempt.lastError.clone()),
            None => (String::new(), String::new()),
        };
        if state == UpdateState::Disabled {
            errorCode = "disabled".into();
            error = "updates are turned off".into();
        } else if errorCode.is_empty() && !self.o.mode.canApply() && t.is_some() {
            errorCode = "devBuild".into();
            error = "development build: updates are only checked".into();
        }
        let blockedBy = blocker.unwrap_or("").to_string();
        let canInstall = matches!(state, UpdateState::Available | UpdateState::Ready | UpdateState::Failed) && self.o.mode.canApply() && blockedBy.is_empty();
        let latest = f.latest.as_ref();
        let (done, total) = match (rt.phase, t) {
            (Phase::Downloading, _) => (rt.done, rt.total),
            (_, Some(l)) => (if ready { l.setupSize } else { 0 }, l.setupSize),
            _ => (0, 0),
        };
        let current = self.o.current.to_string();
        let justUpdatedFrom = f.justUpdated.as_ref().filter(|j| j.to == current && now < j.atUnix.saturating_add(recentUpdate)).map(|j| j.from.clone()).unwrap_or_default();
        UpdateInfo {
            state,
            current,
            latest: latest.map(|l| l.version.clone()).unwrap_or_default(),
            notes: latest.map(|l| l.notes.clone()).unwrap_or_default(),
            publishedAt: latest.map(|l| l.publishedAt.clone()).unwrap_or_default(),
            pageUrl: latest.map(|l| l.pageUrl.clone()).unwrap_or_default(),
            downloaded: done,
            total,
            lastCheck: if f.lastCheckUnix > 0 { isoLocal(f.lastCheckUnix) } else { String::new() },
            mode: self.o.mode.name().into(),
            blockedBy,
            errorCode,
            error,
            attempts: attempt.installs,
            canInstall,
            justUpdatedFrom,
        }
    }

    pub fn info(&self) -> UpdateInfo {
        let cfg = self.host.updateConfig();
        let blocker = self.host.blocker();
        let rt = self.rt.lock();
        self.compute(&rt, &cfg, blocker, nowUnix())
    }

    pub fn tip(&self) -> Option<UpdateTip> {
        let info = self.info();
        if !info.justUpdatedFrom.is_empty() {
            return Some(UpdateTip::Updated(info.current));
        }
        (info.state == UpdateState::Ready).then_some(UpdateTip::Ready(info.latest))
    }

    pub fn trayItem(&self) -> Option<(Ver, bool)> {
        let info = self.info();
        if !matches!(info.state, UpdateState::Available | UpdateState::Ready | UpdateState::Failed) {
            return None;
        }
        info.latest.parse::<Ver>().ok().map(|v| (v, info.canInstall))
    }

    fn publish(&self, force: bool) {
        let info = self.info();
        let changed = {
            let mut rt = self.rt.lock();
            let previous = rt.lastEmitted.replace(info.clone());
            if !force && previous.as_ref() == Some(&info) {
                return;
            }
            previous.is_none_or(|p| p.state != info.state || p.latest != info.latest || p.canInstall != info.canInstall || p.justUpdatedFrom != info.justUpdatedFrom)
        };
        self.host.emit(&info);
        if changed {
            self.host.refreshTray();
        }
    }

    fn save(&self, file: &UpdateFile) {
        if let Err(e) = state::save(&self.o.dir, file) {
            log::error!("update: saving state: {e:#}");
        }
    }

    fn wantDownload(&self, rt: &Runtime, cfg: &UpdateConfig, now: Instant) -> bool {
        if !(cfg.check && cfg.auto) || !self.o.mode.canApply() || rt.file.installing.is_some() {
            return false;
        }
        let Some(l) = target(&rt.file, self.o.current, Self::skip(cfg)) else { return false };
        !readyFor(&self.o.dir, &rt.file, l) && downloadAllowed(&rt.file, &l.version, nowUnix()) && rt.downloadAt.is_none_or(|t| now >= t)
    }

    fn nextJob(&self) -> Job {
        loop {
            let cfg = self.host.updateConfig();
            let mut rt = self.rt.lock();
            if rt.stop {
                return Job::Stop;
            }
            let now = Instant::now();
            if rt.file.installing.is_some() && rt.phase != Phase::Installing && rt.lastReconcile.is_none_or(|t| now >= t + idleTick) {
                rt.lastReconcile = Some(now);
                let r = &mut *rt;
                if reconcileOnDisk(&self.o, &mut r.file).is_some_and(|x| x != Reconciled::StillInstalling) {
                    drop(rt);
                    self.cv.notify_all();
                    self.publish(false);
                    continue;
                }
            }
            if let Some(relaunchUi) = rt.pendingInstall {
                let t = target(&rt.file, self.o.current, Self::skip(&cfg)).cloned();
                match t {
                    Some(l) if cfg.check && self.o.mode.canApply() && rt.file.installing.is_none() => {
                        return if readyFor(&self.o.dir, &rt.file, &l) { Job::Install(relaunchUi) } else { Job::Download };
                    }
                    _ => rt.pendingInstall = None,
                }
            }
            if cfg.check && (rt.checkNow || now >= rt.nextCheck) && rt.file.installing.is_none() {
                rt.checkNow = false;
                return Job::Check;
            }
            if self.wantDownload(&rt, &cfg, now) {
                return Job::Download;
            }
            let mut wake = now + idleTick;
            if cfg.check {
                wake = wake.min(rt.nextCheck);
            }
            if let Some(t) = rt.downloadAt {
                wake = wake.min(t.max(now));
            }
            self.cv.wait_until(&mut rt, wake);
            let stop = rt.stop;
            drop(rt);
            if !stop {
                self.publish(false);
            }
        }
    }

    fn run(self: Arc<Self>) {
        crate::util::setThreadBelowNormal();
        let http = match Http::new(self.o.policy.clone(), self.cancel.clone()) {
            Ok(h) => Some(h),
            Err(e) => {
                log::error!("update: WinHTTP unavailable: {e:#}");
                None
            }
        };
        self.publish(false);
        loop {
            match self.nextJob() {
                Job::Stop => break,
                Job::Check => self.doCheck(http.as_ref()),
                Job::Download => self.doDownload(http.as_ref()),
                Job::Install(relaunchUi) => self.doInstall(relaunchUi),
            }
        }
        log::info!("update: thread stopped");
    }

    fn doCheck(&self, http: Option<&Http>) {
        let cfg = self.host.updateConfig();
        let etag = {
            let mut rt = self.rt.lock();
            rt.phase = Phase::Checking;
            if matches!(rt.error.as_ref().map(|e| e.0.as_str()), Some("network" | "rateLimited" | "busy")) {
                rt.error = None;
            }
            rt.file.etag.clone()
        };
        self.publish(false);
        let outcome = match http {
            Some(h) => checkRelease(h, &self.o.apiBase, &etag, self.o.current, Self::skip(&cfg)),
            None => Checked::Network("WinHTTP unavailable".into()),
        };
        let now = nowUnix();
        let mut next = now + jittered(self.o.interval, hash::randomUnit()).as_secs().max(1);
        let mut rt = self.rt.lock();
        rt.phase = Phase::Idle;
        let line = match outcome {
            Checked::Found(l, tag) => {
                rt.file.failures = 0;
                rt.error = None;
                rt.file.etag = tag;
                let stale = rt.file.downloaded.as_ref().is_some_and(|d| d.version == l.version && !d.sha256.eq_ignore_ascii_case(&l.sha256));
                if stale {
                    forgetDownload(&self.o.dir, &mut rt.file, &l.version);
                    rt.file.attempts.remove(&l.version);
                }
                let text = format!("update: check: {} available (current {}){}", l.version, self.o.current, if stale { "; assets changed, old download discarded" } else { "" });
                rt.file.latest = Some(l);
                text
            }
            Checked::NotModified => {
                rt.file.failures = 0;
                format!("update: check: not modified (latest {})", rt.file.latest.as_ref().map_or("none", |l| l.version.as_str()))
            }
            Checked::Nothing(tag, why) => {
                rt.file.failures = 0;
                rt.error = None;
                rt.file.etag = tag;
                if matches!(why, Ignored::NoSetup | Ignored::NoSums) {
                    rt.file.latest = None;
                } else {
                    self.forgetRelease(&mut rt);
                }
                format!("update: check: no update ({why:?}, current {})", self.o.current)
            }
            Checked::NoRelease => {
                rt.file.failures = 0;
                rt.error = None;
                rt.file.etag.clear();
                self.forgetRelease(&mut rt);
                "update: check: no published release".to_string()
            }
            Checked::RateLimited(until, text) => {
                next = until.max(now + 60);
                rt.error = Some(("rateLimited".into(), text.clone()));
                format!("update: check: rate limited ({text}); next check in {} s", next - now)
            }
            Checked::Checksum(text, tag) => {
                rt.file.failures = 0;
                rt.file.etag = tag;
                self.forgetRelease(&mut rt);
                rt.error = Some(("checksum".into(), text.clone()));
                format!("update: check: release rejected: {text}")
            }
            Checked::Network(text) => {
                rt.file.failures += 1;
                next = now + backoff(rt.file.failures, self.o.interval).as_secs().max(1);
                rt.error = Some(("network".into(), text.clone()));
                format!("update: check failed ({text}); retry in {} s", next - now)
            }
        };
        rt.file.lastCheckUnix = now;
        rt.file.nextCheckUnix = next;
        rt.nextCheck = Instant::now() + Duration::from_secs(next - now);
        rt.checksDone += 1;
        let file = rt.file.clone();
        let downloadNext = rt.pendingInstall.is_some() || self.wantDownload(&rt, &cfg, Instant::now());
        drop(rt);
        self.cv.notify_all();
        log::info!("{line}");
        self.save(&file);
        if !downloadNext {
            self.publish(false);
        }
    }

    fn doDownload(&self, http: Option<&Http>) {
        let cfg = self.host.updateConfig();
        if self.host.blocker().is_some() {
            let mut rt = self.rt.lock();
            rt.downloadAt = Some(Instant::now() + self.o.blockedPoll);
            rt.pendingInstall = None;
            return;
        }
        let latest = {
            let mut rt = self.rt.lock();
            let Some(l) = target(&rt.file, self.o.current, Self::skip(&cfg)).cloned() else { return };
            rt.phase = Phase::Downloading;
            rt.done = std::fs::metadata(self.o.dir.join(download::partName(&l.version))).map(|m| m.len()).unwrap_or(0).min(l.setupSize);
            rt.total = l.setupSize;
            rt.error = None;
            rt.lastProgress = Some(Instant::now());
            l
        };
        self.publish(true);
        let Some(http) = http else {
            self.finishDownload(&latest, Err(DownloadError::Network("WinHTTP unavailable".into())));
            return;
        };
        log::info!("update: download of {} started ({} bytes)", latest.version, latest.setupSize);
        let pace = self.o.bytesPerSecond;
        let result = download::download(http, &self.o.dir, &latest, pace, &DownloadCtl { u: self });
        self.finishDownload(&latest, result);
    }

    fn finishDownload(&self, latest: &Latest, result: Result<PathBuf, DownloadError>) {
        let now = nowUnix();
        let mut rt = self.rt.lock();
        rt.phase = Phase::Idle;
        let line = match &result {
            Ok(path) => {
                if let Some(old) = rt.file.downloaded.clone().filter(|d| d.version != latest.version) {
                    let _ = std::fs::remove_file(self.o.dir.join(&old.file));
                }
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| download::setupName(&latest.version));
                rt.file.downloaded = Some(Downloaded { version: latest.version.clone(), file: name, sha256: latest.sha256.to_ascii_lowercase(), size: latest.setupSize });
                let a = rt.file.attempt(&latest.version);
                if a.errorCode == "checksum" {
                    a.errorCode.clear();
                    a.lastError.clear();
                }
                rt.downloadFailures = 0;
                rt.downloadAt = None;
                rt.unpaced = false;
                rt.error = None;
                Some(format!("update: download of {} finished and verified", latest.version))
            }
            Err(DownloadError::Blocked(b)) => {
                rt.downloadAt = Some(Instant::now() + self.o.blockedPoll);
                rt.pendingInstall = None;
                Some(format!("update: download of {} paused ({b})", latest.version))
            }
            Err(DownloadError::Stopped) => {
                rt.pendingInstall = None;
                None
            }
            Err(DownloadError::NoSpace { need, free }) => {
                rt.downloadAt = Some(rt.nextCheck);
                rt.pendingInstall = None;
                let text = format!("not enough disk space: need {need} bytes, {free} free");
                rt.error = Some(("noSpace".into(), text.clone()));
                Some(format!("update: download of {} refused: {text}", latest.version))
            }
            Err(DownloadError::Checksum(text)) => {
                let day = today(now);
                let a = rt.file.attempt(&latest.version);
                if a.downloadDay != day {
                    a.downloadDay = day;
                    a.downloads = 0;
                }
                a.downloads += 1;
                a.errorCode = "checksum".into();
                a.lastError = text.clone();
                let n = a.downloads;
                rt.downloadAt = Some(Instant::now() + self.o.retryDelay);
                rt.pendingInstall = None;
                rt.error = Some(("checksum".into(), text.clone()));
                Some(format!("update: download of {} failed verification ({n} today): {text}", latest.version))
            }
            Err(DownloadError::Network(text)) => {
                rt.downloadFailures += 1;
                rt.downloadAt = Some(Instant::now() + backoff(rt.downloadFailures, self.o.interval));
                rt.pendingInstall = None;
                rt.error = Some(("network".into(), text.clone()));
                Some(format!("update: download of {} failed: {text}", latest.version))
            }
        };
        let file = rt.file.clone();
        drop(rt);
        if let Some(l) = line {
            log::info!("{l}");
        }
        self.save(&file);
        self.cv.notify_all();
        self.publish(result.is_ok());
    }

    fn doInstall(&self, relaunchUi: bool) {
        let cfg = self.host.updateConfig();
        let latest = {
            let mut rt = self.rt.lock();
            rt.pendingInstall = None;
            let Some(l) = target(&rt.file, self.o.current, Self::skip(&cfg)).cloned() else { return };
            rt.phase = Phase::Installing;
            l
        };
        if let Some(b) = self.host.blocker() {
            log::info!("update: install of {} refused ({b})", latest.version);
            {
                let mut rt = self.rt.lock();
                rt.phase = Phase::Idle;
                rt.error = Some(("busy".into(), format!("busy: {b}")));
            }
            self.publish(false);
            return;
        }
        match spawnInstaller(&self.o, &latest, InstallTrigger::Manual, relaunchUi) {
            Ok(inst) => {
                let file = {
                    let mut rt = self.rt.lock();
                    recordInstall(&mut rt.file, inst);
                    rt.error = None;
                    rt.file.clone()
                };
                self.save(&file);
                self.publish(true);
                self.scheduleQuit();
            }
            Err(e) => {
                let file = {
                    let mut rt = self.rt.lock();
                    rt.phase = Phase::Idle;
                    match &e {
                        PrepareError::Checksum(text) => {
                            log::warn!("update: the downloaded installer failed verification: {text}");
                            forgetDownload(&self.o.dir, &mut rt.file, &latest.version);
                            rt.error = Some(("checksum".into(), text.clone()));
                        }
                        PrepareError::Other(text) => {
                            log::error!("update: install failed to start: {text}");
                            rt.error = Some(("installFailed".into(), text.clone()));
                        }
                    }
                    rt.file.clone()
                };
                self.save(&file);
                self.publish(true);
            }
        }
    }

    fn scheduleQuit(&self) {
        let until = Instant::now() + self.o.quitDelay;
        let limit = until + quitBusyLimit;
        let mut waiting = None;
        loop {
            if self.rt.lock().stop {
                return;
            }
            let now = Instant::now();
            if now >= until {
                let b = self.host.blocker();
                if b.is_none() || now >= limit {
                    if let Some(b) = b {
                        log::warn!("update: still busy ({b}) after {} s; closing anyway", quitBusyLimit.as_secs());
                    }
                    break;
                }
                if waiting != b {
                    log::info!("update: waiting for Lance to finish ({}) before closing", b.unwrap_or(""));
                    waiting = b;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if !self.quitting.swap(true, Ordering::AcqRel) {
            log::info!("update: closing Lance for the installer");
            self.host.quit();
        }
    }

    pub fn checkManual(&self) -> Result<UpdateInfo, Msg> {
        let cfg = self.host.updateConfig();
        if !cfg.check {
            return Err(Msg::new("update.disabled"));
        }
        {
            let mut rt = self.rt.lock();
            if let Some(t) = rt.lastManual {
                let left = self.o.manualGap.saturating_sub(t.elapsed());
                if !left.is_zero() {
                    return Err(Msg::new("update.tryAgainIn").arg(left.as_secs_f64().ceil() as u64));
                }
            }
            rt.lastManual = Some(Instant::now());
            let busy = matches!(rt.phase, Phase::Downloading | Phase::Installing) || rt.file.installing.is_some();
            if !busy {
                let seq = rt.checksDone + if rt.phase == Phase::Checking { 1 } else { 0 };
                rt.checkNow = true;
                self.cv.notify_all();
                let deadline = Instant::now() + manualWait;
                while rt.checksDone <= seq && !rt.stop {
                    if self.cv.wait_until(&mut rt, deadline).timed_out() {
                        break;
                    }
                }
            }
        }
        Ok(self.info())
    }

    pub fn installManual(&self) -> Result<InstallAccepted, Msg> {
        let cfg = self.host.updateConfig();
        if !cfg.check {
            return Err(Msg::new("update.disabled"));
        }
        if !self.o.mode.canApply() {
            return Err(Msg::new("update.devBuild"));
        }
        if let Some(b) = self.host.blocker() {
            return Err(blockerMsg(b));
        }
        let relaunchUi = apply::uiRunning(&self.o.exeDir);
        let file = {
            let mut rt = self.rt.lock();
            if rt.file.installing.is_some() || rt.phase == Phase::Installing {
                return Ok(InstallAccepted { accepted: true, state: UpdateState::Installing });
            }
            let Some(version) = target(&rt.file, self.o.current, Self::skip(&cfg)).map(|l| l.version.clone()) else {
                return Err(Msg::new("update.none"));
            };
            let a = rt.file.attempt(&version);
            a.installs = 0;
            a.downloads = 0;
            a.errorCode.clear();
            a.lastError.clear();
            rt.error = None;
            rt.pendingInstall = Some(relaunchUi);
            rt.unpaced = true;
            rt.downloadAt = None;
            log::info!("update: install of {version} requested (relaunch ui: {relaunchUi})");
            rt.file.clone()
        };
        self.save(&file);
        self.cv.notify_all();
        self.publish(false);
        Ok(InstallAccepted { accepted: true, state: self.info().state })
    }

    pub fn configChanged(&self, previous: &UpdateConfig, cfg: &UpdateConfig) {
        self.checkOff.store(!cfg.check, Ordering::Release);
        self.autoOff.store(!cfg.auto, Ordering::Release);
        let file = {
            let mut rt = self.rt.lock();
            if !cfg.check {
                rt.pendingInstall = None;
            } else if !previous.check {
                rt.nextCheck = Instant::now() + Duration::from_secs(5);
                rt.error = None;
            }
            if cfg.skipVersion != previous.skipVersion {
                rt.file.etag.clear();
                let skipped = Self::skip(cfg).map(|v| v.to_string());
                if let Some(v) = skipped.filter(|v| rt.file.latest.as_ref().is_some_and(|l| l.version == *v)) {
                    log::info!("update: version {v} skipped");
                    forgetDownload(&self.o.dir, &mut rt.file, &v);
                    let _ = std::fs::remove_file(self.o.dir.join(download::partName(&v)));
                    rt.pendingInstall = None;
                }
                Some(rt.file.clone())
            } else {
                None
            }
        };
        if let Some(f) = file {
            self.save(&f);
        }
        self.cv.notify_all();
        self.publish(true);
    }

    pub fn requestCheck(&self) {
        self.rt.lock().checkNow = true;
        self.cv.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::winhttp::Url;

    #[test]
    fn policyAllowsGithubHosts() {
        let p = UrlPolicy::github();
        for ok in ["https://api.github.com/repos/o/r/releases/latest", "https://github.com/o/r/releases/download/v1/Lance-Setup.exe", "https://release-assets.githubusercontent.com/x?sig=1", "https://objects.githubusercontent.com/github-production-release-asset/1", "HTTPS://GitHub.com/x"] {
            assert!(p.check(ok).is_ok(), "{ok}");
        }
        for bad in ["http://github.com/", "https://github.com.evil.io/", "https://evilgithubusercontent.com/", "https://github.com@evil.io/", "ftp://github.com/", "https://githubusercontent.com/", "https://api.github.com:8443/x", "https://user:pw@api.github.com/", "github.com/x", "https://.githubusercontent.com/"] {
            assert!(p.check(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn loopbackPolicyAllowsOnlyThatOrigin() {
        let p = UrlPolicy::only("http://127.0.0.1:53111/repos/o/r");
        assert!(p.check("http://127.0.0.1:53111/repos/o/r/releases/latest").is_ok());
        assert!(p.check("http://127.0.0.1:53111/cdn/x?sig=1").is_ok());
        assert!(p.check("http://127.0.0.1:53112/x").is_err());
        assert!(p.check("http://localhost:53111/x").is_err());
        assert!(p.check("http://example.invalid/x").is_err());
        assert!(p.check("https://github.com/x").is_err());
        assert!(UrlPolicy { allowLoopbackHttp: false, ..p.clone() }.check("http://127.0.0.1:53111/x").is_err());
        let evil = UrlPolicy::only("http://example.invalid:80/");
        assert!(evil.check("http://example.invalid/x").is_err());
    }

    #[test]
    fn urlsParseAndResolve() {
        let u = Url::parse("https://GitHub.com/o/r/releases/download/v1/a.exe?x=1#frag").unwrap();
        assert_eq!((u.scheme.as_str(), u.host.as_str(), u.port, u.path.as_str()), ("https", "github.com", 443, "/o/r/releases/download/v1/a.exe?x=1"));
        assert_eq!(Url::parse("http://127.0.0.1:8080").unwrap().path, "/");
        assert_eq!(Url::parse("http://[::1]:9/x").unwrap().host, "[::1]");
        assert!(Url::parse("http://h:0/").is_err() && Url::parse("http://h:x/").is_err() && Url::parse("http:///x").is_err() && Url::parse("https://a b/").is_err());
        let base = Url::parse("http://127.0.0.1:5/dl/v1/a.exe").unwrap();
        assert_eq!(base.resolve("/cdn/a.exe?sig=2").unwrap().text(), "http://127.0.0.1:5/cdn/a.exe?sig=2");
        assert_eq!(base.resolve("b.exe").unwrap().text(), "http://127.0.0.1:5/dl/v1/b.exe");
        assert_eq!(base.resolve("//example.invalid/x").unwrap().text(), "http://example.invalid/x");
        assert_eq!(base.resolve("https://release-assets.githubusercontent.com/y").unwrap().text(), "https://release-assets.githubusercontent.com/y");
    }

    #[test]
    fn scheduleRules() {
        let hour = Duration::from_secs(3600);
        let interval = 6 * hour;
        let minGap = Duration::from_secs(1800);
        let now = 1_000_000u64;
        let delay = Duration::from_secs(60);
        assert_eq!(firstCheckAt(&UpdateFile::default(), now, delay, minGap, interval), now + 60);
        let recent = UpdateFile { lastCheckUnix: now - 600, nextCheckUnix: now - 600 + 21_000, ..Default::default() };
        assert_eq!(firstCheckAt(&recent, now, delay, minGap, interval), now - 600 + 21_000);
        let recentNoNext = UpdateFile { lastCheckUnix: now - 600, ..Default::default() };
        assert_eq!(firstCheckAt(&recentNoNext, now, delay, minGap, interval), now - 600 + 6 * 3600);
        let old = UpdateFile { lastCheckUnix: now - 3600, nextCheckUnix: now + 5 * 3600, ..Default::default() };
        assert_eq!(firstCheckAt(&old, now, delay, minGap, interval), now + 60);
        let future = UpdateFile { lastCheckUnix: now + 10 * 86_400, nextCheckUnix: now + 11 * 86_400, ..Default::default() };
        assert_eq!(firstCheckAt(&future, now, delay, minGap, interval), now + 60);
        let bogus = UpdateFile { lastCheckUnix: now - 60, nextCheckUnix: now + 30 * 86_400, ..Default::default() };
        assert_eq!(firstCheckAt(&bogus, now, delay, minGap, interval), now - 60 + 6 * 3600);
        assert_eq!(firstCheckAt(&recent, now, delay, Duration::ZERO, Duration::from_secs(5)), now + 60);
        assert_eq!(backoff(1, interval), Duration::from_secs(900));
        assert_eq!(backoff(2, interval), hour);
        assert_eq!(backoff(3, interval), interval);
        assert_eq!(backoff(9, interval), interval);
        assert_eq!(backoff(1, Duration::from_secs(5)), Duration::from_secs(5));
        assert_eq!(rateLimitUntil(now, Some("0"), Some(&(now + 900).to_string()), None), now + 960);
        assert_eq!(rateLimitUntil(now, Some("0"), Some("5"), None), now + 60);
        assert_eq!(rateLimitUntil(now, Some("12"), Some(&(now + 900).to_string()), Some("10")), now + 60);
        assert_eq!(rateLimitUntil(now, None, None, Some("120")), now + 120);
        assert_eq!(rateLimitUntil(now, None, None, Some("999999")), now + 6 * 3600);
        assert_eq!(rateLimitUntil(now, None, None, None), now + 3600);
        assert_eq!(jittered(interval, 0.0), interval.mul_f64(0.9));
        assert_eq!(jittered(interval, 1.0), interval.mul_f64(1.1));
        let j = jittered(interval, hash::randomUnit());
        assert!(j >= interval.mul_f64(0.9) && j <= interval.mul_f64(1.1));
    }

    #[test]
    fn targetAndDownloadGates() {
        let mut f = UpdateFile::default();
        let cur: Ver = "1.0.0".parse().unwrap();
        assert!(target(&f, cur, None).is_none());
        f.latest = Some(Latest { version: "1.1.0".into(), sha256: "ab".repeat(32), setupSize: 3, ..Default::default() });
        assert_eq!(target(&f, cur, None).map(|l| l.version.as_str()), Some("1.1.0"));
        assert!(target(&f, cur, Some("1.1.0".parse().unwrap())).is_none());
        assert!(target(&f, "1.1.0".parse().unwrap(), None).is_none());
        f.downloaded = Some(Downloaded { version: "1.1.0".into(), file: "Lance-Setup-1.1.0.exe".into(), sha256: "AB".repeat(32), size: 3 });
        f.attempt("1.1.0").errorCode = "installFailed".into();
        assert!(target(&f, "1.1.0".parse().unwrap(), None).is_none());
        assert!(target(&f, "1.2.0".parse().unwrap(), None).is_none());
        let dir = crate::util::testDir("updater-ready");
        assert!(!readyFor(&dir, &f, f.latest.as_ref().unwrap()));
        std::fs::write(dir.join("Lance-Setup-1.1.0.exe"), b"abc").unwrap();
        assert!(readyFor(&dir, &f, f.latest.as_ref().unwrap()));
        let now = 20_000 * 86_400;
        assert!(downloadAllowed(&f, "1.1.0", now));
        f.attempt("1.1.0").downloads = 3;
        f.attempt("1.1.0").downloadDay = 20_000;
        assert!(!downloadAllowed(&f, "1.1.0", now));
        assert!(downloadAllowed(&f, "1.1.0", now + 86_400));
        assert!(!dropInstalled(&dir, &mut f, "1.0.0".parse().unwrap()));
        assert!(f.downloaded.is_some() && f.attempts.contains_key("1.1.0"));
        f.attempt("0.9.0").installs = 1;
        assert!(dropInstalled(&dir, &mut f, "1.1.0".parse().unwrap()));
        assert!(f.downloaded.is_none() && f.attempts.is_empty() && !dir.join("Lance-Setup-1.1.0.exe").exists());
        assert!(!dropInstalled(&dir, &mut f, "1.1.0".parse().unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn blockersMapToMessages() {
        use crate::i18n::Lang;
        assert_eq!(blockerMsg("recording").text(Lang::En), "Can't update now: a recording is in progress");
        assert_eq!(blockerMsg("saving").code, "update.busy");
        assert!(blockerMsg("voiceTest").text(Lang::PtBr).contains("teste de voz"));
    }
}
