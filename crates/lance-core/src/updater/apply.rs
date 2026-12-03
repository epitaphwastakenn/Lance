use super::release::Ver;
use super::state::{Installing, JustUpdated, UpdateFile};
use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, HANDLE, STILL_ACTIVE};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS, GetExitCodeProcess, OpenMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::core::PWSTR;

pub const uninstallers: [&str; 2] = ["Uninstall Lance.exe", "Desinstalar Lance.exe"];
pub const portableMarkers: [&str; 4] = ["Uninstall.cmd", "uninstall.ps1", "Desinstalar.cmd", "desinstalar.ps1"];
pub const installCap: u32 = 2;
pub const installGap: u64 = 24 * 3600;
pub const busyExit: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Installed,
    Portable,
    Dev,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Installed => "installed",
            Mode::Portable => "portable",
            Mode::Dev => "dev",
        }
    }

    pub fn canApply(self) -> bool {
        self != Mode::Dev
    }
}

pub fn detectMode(exeDir: &Path, debugBuild: bool) -> Mode {
    if debugBuild {
        return Mode::Dev;
    }
    if uninstallers.iter().any(|n| exeDir.join(n).is_file()) {
        return Mode::Installed;
    }
    if portableMarkers.iter().any(|n| exeDir.join(n).is_file()) {
        return Mode::Portable;
    }
    Mode::Dev
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallTrigger {
    Manual,
    Startup,
}

impl InstallTrigger {
    pub fn name(self) -> &'static str {
        match self {
            InstallTrigger::Manual => "manual",
            InstallTrigger::Startup => "startup",
        }
    }
}

struct OwnedProcess(HANDLE);

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn openProcess(pid: u32) -> Option<OwnedProcess> {
    if pid == 0 {
        return None;
    }
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().map(OwnedProcess) }
}

fn imagePath(p: &OwnedProcess) -> Option<PathBuf> {
    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    unsafe { QueryFullProcessImageNameW(p.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size) }.ok()?;
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..size as usize])))
}

fn alive(p: &OwnedProcess) -> bool {
    let mut code = 0u32;
    unsafe { GetExitCodeProcess(p.0, &mut code) }.is_ok() && code == STILL_ACTIVE.0 as u32
}

pub fn processImage(pid: u32) -> Option<PathBuf> {
    let p = openProcess(pid)?;
    if !alive(&p) {
        return None;
    }
    imagePath(&p)
}

pub fn isInstallerName(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("lance-setup") || n.starts_with("lance-update")
}

pub fn installerAlive(pid: u32) -> bool {
    processImage(pid).and_then(|p| p.file_name().map(|n| isInstallerName(&n.to_string_lossy()))).unwrap_or(false)
}

pub fn waitInstaller(pid: u32, limit: Duration) -> bool {
    let until = Instant::now() + limit;
    while installerAlive(pid) {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

pub fn canon(p: &Path) -> String {
    let resolved = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let text = resolved.to_string_lossy().replace('/', "\\");
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    plain.trim_end_matches('\\').to_lowercase()
}

pub fn sameDir(a: &Path, b: &Path) -> bool {
    canon(a) == canon(b)
}

pub fn isInside(child: &Path, parent: &Path) -> bool {
    let c = canon(child);
    let p = canon(parent);
    !p.is_empty() && (c == p || c.starts_with(&format!("{p}\\")))
}

pub fn allPids() -> Vec<u32> {
    let mut pids = vec![0u32; 4096];
    loop {
        let mut needed = 0u32;
        let bytes = (pids.len() * 4) as u32;
        if unsafe { EnumProcesses(pids.as_mut_ptr(), bytes, &mut needed) }.is_err() {
            return Vec::new();
        }
        if needed < bytes || pids.len() >= 1 << 20 {
            pids.truncate(needed as usize / 4);
            return pids;
        }
        pids.resize(pids.len() * 2, 0);
    }
}

pub fn uiMutexName() -> String {
    crate::paths::perPipe(r"Local\LanceUi", &crate::paths::activePipe())
}

pub fn namedMutexExists(name: &str) -> bool {
    let w = crate::util::wide(name);
    match unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w.pcwstr()) } {
        Ok(h) => {
            unsafe {
                let _ = CloseHandle(h);
            }
            true
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

pub fn uiRunning(exeDir: &Path) -> bool {
    if !namedMutexExists(&uiMutexName()) {
        return false;
    }
    let dir = canon(exeDir);
    allPids().into_iter().any(|pid| {
        let Some(p) = openProcess(pid) else { return false };
        let Some(path) = imagePath(&p) else { return false };
        path.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(crate::uilaunch::uiExeName)) && path.parent().is_some_and(|d| canon(d) == dir)
    })
}

pub fn trimDir(dir: &Path) -> String {
    dir.to_string_lossy().trim_end_matches(['\\', '/']).to_string()
}

pub fn resultPath(updatesDir: &Path, attemptId: &str) -> PathBuf {
    updatesDir.join(format!("result-{attemptId}.json"))
}

pub fn installerArgs(pid: u32, relaunchUi: bool, resultFile: &Path, mode: Mode, exeDir: &Path) -> Vec<String> {
    let mut args = vec!["/UPDATE".to_string(), format!("/WAITPID={pid}"), format!("/RELAUNCH={}", if relaunchUi { "core,ui" } else { "core" }), format!("/RESULT={}", resultFile.display())];
    if mode == Mode::Portable {
        args.push("/PORTABLE".into());
    }
    args.push(format!("/D={}", trimDir(exeDir)));
    args
}

pub fn installerLocation(updatesDir: &Path, exeDir: &Path, attemptId: &str, temp: &Path, downloaded: &Path) -> PathBuf {
    if isInside(updatesDir, exeDir) { temp.join(format!("Lance-Update-{attemptId}.exe")) } else { downloaded.to_path_buf() }
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, exe: &Path, args: &[String], cwd: &Path) -> std::io::Result<u32>;
}

pub struct ProcessSpawner;

impl Spawner for ProcessSpawner {
    fn spawn(&self, exe: &Path, args: &[String], cwd: &Path) -> std::io::Result<u32> {
        let run = |flags: u32| {
            Command::new(exe).args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).env_remove("LANCE_VERSION_OVERRIDE").creation_flags(flags).spawn()
        };
        let base = DETACHED_PROCESS.0 | CREATE_NEW_PROCESS_GROUP.0;
        let child = match run(base | CREATE_BREAKAWAY_FROM_JOB.0) {
            Ok(c) => c,
            Err(e) if e.raw_os_error() == Some(5) => run(base)?,
            Err(e) => return Err(e),
        };
        Ok(child.id())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct InstallResult {
    pub code: i32,
    pub version: String,
    pub from: String,
    pub message: String,
    pub log: String,
    pub finishedUtc: String,
}

pub fn readResult(path: &Path) -> Option<InstallResult> {
    let bytes = std::fs::read(path).ok()?;
    let text = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(&bytes);
    match serde_json::from_slice(text) {
        Ok(r) => Some(r),
        Err(e) => {
            log::warn!("update: unreadable result {}: {e}", path.display());
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reconciled {
    Success { from: String, to: String },
    Failed { code: i32, message: String },
    Busy { message: String },
    StillInstalling,
}

pub const unfinishedMessage: &str = "the installer did not finish; see %TEMP%\\Lance-Setup.log";

fn versionKey(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(u32::MAX)).collect()
}

pub fn reconcile(file: &mut UpdateFile, current: Ver, now: u64, result: Option<InstallResult>, installerAlive: bool) -> Option<Reconciled> {
    let inst = file.installing.clone()?;
    let outcome = match result {
        Some(r) if r.code == 0 && !r.version.trim().is_empty() && versionKey(&r.version) != versionKey(&inst.version) => Reconciled::Failed { code: 0, message: format!("the installer contains version {}, not {}", r.version.trim(), inst.version) },
        Some(r) if r.code == 0 =>Reconciled::Success { from: inst.from.clone(), to: inst.version.clone() },
        Some(r) if r.code == busyExit => Reconciled::Busy { message: if r.message.is_empty() { "Lance was busy; nothing was changed".into() } else { r.message } },
        Some(r) => Reconciled::Failed { code: r.code, message: if r.message.is_empty() { format!("the installer failed with code {}", r.code) } else { r.message } },
        None if installerAlive => return Some(Reconciled::StillInstalling),
        None if inst.version.parse::<Ver>().ok() == Some(current) => Reconciled::Success { from: inst.from.clone(), to: inst.version.clone() },
        None => Reconciled::Failed { code: -1, message: unfinishedMessage.into() },
    };
    file.installing = None;
    match &outcome {
        Reconciled::Success { from, to } => {
            file.justUpdated = Some(JustUpdated { from: from.clone(), to: to.clone(), atUnix: now });
            file.downloaded = None;
            file.attempts.remove(to);
            if file.latest.as_ref().is_some_and(|l| l.version == *to) {
                file.etag.clear();
            }
        }
        Reconciled::Busy { message } => {
            let a = file.attempt(&inst.version);
            a.installs = a.installs.saturating_sub(1);
            a.lastError = message.clone();
            a.errorCode = "busy".into();
        }
        Reconciled::Failed { message, .. } => {
            let a = file.attempt(&inst.version);
            a.lastError = message.clone();
            a.errorCode = "installFailed".into();
        }
        Reconciled::StillInstalling => {}
    }
    Some(outcome)
}

pub fn probeInstall(updatesDir: &Path, inst: &Installing) -> (Option<InstallResult>, bool) {
    let result = readResult(&resultPath(updatesDir, &inst.attemptId));
    let alive = result.is_none() && installerAlive(inst.installerPid);
    (result, alive)
}

pub fn afterReconcile(updatesDir: &Path, inst: &Installing, outcome: &Reconciled) {
    if matches!(outcome, Reconciled::StillInstalling) {
        return;
    }
    if !inst.exe.is_empty() {
        let exe = PathBuf::from(&inst.exe);
        let temp = exe.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("lance-update-"));
        if temp {
            let _ = std::fs::remove_file(&exe);
        }
    }
    if let Reconciled::Success { to, .. } = outcome {
        let _ = std::fs::remove_file(updatesDir.join(super::download::setupName(to)));
    }
}

pub struct StartupFacts {
    pub check: bool,
    pub auto: bool,
    pub mode: Mode,
    pub uiRunning: bool,
    pub now: u64,
}

pub fn startupTarget(file: &UpdateFile, facts: &StartupFacts, current: Ver, skip: Option<Ver>) -> Option<String> {
    if !(facts.check && facts.auto) || !facts.mode.canApply() || facts.uiRunning || file.installing.is_some() {
        return None;
    }
    let d = file.downloaded.as_ref()?;
    let l = file.latest.as_ref()?;
    let v = l.ver()?;
    if v <= current || Some(v) == skip || d.version != l.version || !d.sha256.eq_ignore_ascii_case(&l.sha256) {
        return None;
    }
    let a = file.attemptOf(&l.version);
    let recent = a.lastInstallUnix > 0 && facts.now < a.lastInstallUnix.saturating_add(installGap);
    if a.installs >= installCap || recent {
        return None;
    }
    Some(l.version.clone())
}

#[cfg(test)]
mod tests {
    use super::super::state::{Attempt, Downloaded, Latest};
    use super::*;

    fn v(t: &str) -> Ver {
        t.parse().unwrap()
    }

    #[test]
    fn modeFollowsTheFilesNextToTheExe() {
        let dir = crate::util::testDir("updater-mode");
        assert_eq!(detectMode(&dir, false), Mode::Dev);
        std::fs::write(dir.join("Desinstalar.cmd"), b"x").unwrap();
        assert_eq!(detectMode(&dir, false), Mode::Portable);
        assert_eq!(detectMode(&dir, true), Mode::Dev);
        std::fs::remove_file(dir.join("Desinstalar.cmd")).unwrap();
        std::fs::write(dir.join("Uninstall.cmd"), b"x").unwrap();
        assert_eq!(detectMode(&dir, false), Mode::Portable);
        std::fs::write(dir.join("Desinstalar Lance.exe"), b"x").unwrap();
        assert_eq!(detectMode(&dir, false), Mode::Installed);
        std::fs::remove_file(dir.join("Desinstalar Lance.exe")).unwrap();
        std::fs::write(dir.join("Uninstall Lance.exe"), b"x").unwrap();
        assert_eq!(detectMode(&dir, false), Mode::Installed);
        assert_eq!(detectMode(&dir, true), Mode::Dev);
        assert_eq!((Mode::Installed.name(), Mode::Portable.name(), Mode::Dev.name()), ("installed", "portable", "dev"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installerArgumentsKeepDirLast() {
        let updates = Path::new(r"C:\Users\A B\AppData\Local\Lance\updates");
        let exeDir = Path::new(r"C:\Users\A B\AppData\Local\Programs\Lance\");
        let result = resultPath(updates, "0011223344556677");
        let args = installerArgs(4242, true, &result, Mode::Installed, exeDir);
        assert_eq!(args, vec!["/UPDATE", "/WAITPID=4242", "/RELAUNCH=core,ui", r"/RESULT=C:\Users\A B\AppData\Local\Lance\updates\result-0011223344556677.json", r"/D=C:\Users\A B\AppData\Local\Programs\Lance"]);
        let portable = installerArgs(7, false, &result, Mode::Portable, Path::new(r"D:\Games\Lance Portable"));
        assert_eq!(portable[2], "/RELAUNCH=core");
        assert_eq!(portable[4], "/PORTABLE");
        assert_eq!(portable.last().unwrap(), r"/D=D:\Games\Lance Portable");
        assert!(!args.iter().any(|a| a == "/PORTABLE"));
        assert!(result.starts_with(updates));
        let temp = Path::new(r"C:\Temp");
        let dl = updates.join("Lance-Setup-1.1.0.exe");
        assert_eq!(installerLocation(updates, exeDir, "ab", temp, &dl), dl);
        let inside = Path::new(r"C:\Users\A B\AppData\Local\Lance");
        assert_eq!(installerLocation(updates, inside, "ab", temp, &dl), temp.join("Lance-Update-ab.exe"));
        assert!(isInside(updates, Path::new(r"c:\users\a b\appdata\local\lance\")));
        assert!(!isInside(Path::new(r"C:\Lance2\updates"), Path::new(r"C:\Lance")));
    }

    fn installing() -> UpdateFile {
        let mut f = UpdateFile::default();
        f.latest = Some(Latest { version: "1.1.0".into(), sha256: "ab".repeat(32), ..Default::default() });
        f.downloaded = Some(Downloaded { version: "1.1.0".into(), file: "Lance-Setup-1.1.0.exe".into(), sha256: "ab".repeat(32), size: 10 });
        f.installing = Some(Installing { version: "1.1.0".into(), from: "1.0.0".into(), attemptId: "aa".into(), installerPid: 99, startedUnix: 100, trigger: "manual".into(), relaunchUi: false, exe: String::new() });
        *f.attempt("1.1.0") = Attempt { installs: 1, lastInstallUnix: 100, ..Default::default() };
        f
    }

    fn result(code: i32, message: &str) -> Option<InstallResult> {
        Some(InstallResult { code, message: message.into(), ..Default::default() })
    }

    #[test]
    fn reconcileMatrix() {
        let now = 500;
        let mut f = installing();
        assert_eq!(reconcile(&mut f, v("1.1.0"), now, result(0, ""), false), Some(Reconciled::Success { from: "1.0.0".into(), to: "1.1.0".into() }));
        assert!(f.installing.is_none() && f.downloaded.is_none() && !f.attempts.contains_key("1.1.0"));
        assert_eq!(f.justUpdated, Some(JustUpdated { from: "1.0.0".into(), to: "1.1.0".into(), atUnix: now }));
        assert_eq!(reconcile(&mut f, v("1.1.0"), now, None, false), None);

        let mut f = installing();
        assert!(matches!(reconcile(&mut f, v("1.0.0"), now, result(1, "swap failed"), false), Some(Reconciled::Failed { code: 1, .. })));
        let a = f.attemptOf("1.1.0");
        assert_eq!((a.installs, a.errorCode.as_str(), a.lastError.as_str()), (1, "installFailed", "swap failed"));
        assert!(f.installing.is_none() && f.downloaded.is_some());

        let mut f = installing();
        assert!(matches!(reconcile(&mut f, v("1.0.0"), now, result(4, ""), false), Some(Reconciled::Busy { .. })));
        let a = f.attemptOf("1.1.0");
        assert_eq!((a.installs, a.errorCode.as_str()), (0, "busy"));

        let mut f = installing();
        assert_eq!(reconcile(&mut f, v("1.0.0"), now, None, true), Some(Reconciled::StillInstalling));
        assert!(f.installing.is_some());

        let mut f = installing();
        assert!(matches!(reconcile(&mut f, v("1.1.0"), now, None, false), Some(Reconciled::Success { .. })));

        let mut f = installing();
        assert_eq!(reconcile(&mut f, v("1.0.0"), now, None, false), Some(Reconciled::Failed { code: -1, message: unfinishedMessage.into() }));
        assert_eq!(f.attemptOf("1.1.0").errorCode, "installFailed");

        let mut f = installing();
        assert!(matches!(reconcile(&mut f, v("1.1.0"), now, result(1, "x"), false), Some(Reconciled::Failed { .. })));

        let mut f = installing();
        let mislabeled = Some(InstallResult { code: 0, version: "1.0.0".into(), ..Default::default() });
        assert_eq!(reconcile(&mut f, v("1.0.0"), now, mislabeled, false), Some(Reconciled::Failed { code: 0, message: "the installer contains version 1.0.0, not 1.1.0".into() }));
        let a = f.attemptOf("1.1.0");
        assert_eq!((a.installs, a.errorCode.as_str()), (1, "installFailed"));
        assert!(f.downloaded.is_some() && f.justUpdated.is_none());

        let mut f = installing();
        let fourParts = Some(InstallResult { code: 0, version: "1.1.0.0".into(), ..Default::default() });
        assert!(matches!(reconcile(&mut f, v("1.1.0"), now, fourParts, false), Some(Reconciled::Success { .. })));
    }

    #[test]
    fn foldersCompareThroughJunctions() {
        let dir = crate::util::testDir("updater-junction");
        let real = dir.join("real");
        std::fs::create_dir_all(real.join("sub")).unwrap();
        let link = dir.join("link");
        let native = |p: &Path| p.to_string_lossy().replace('/', "\\");
        let made = Command::new("cmd").args(["/C", "mklink", "/J", &native(&link), &native(&real)]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        assert!(made, "mklink /J failed");
        assert!(sameDir(&link, &real));
        assert!(sameDir(&link.join("sub"), &real.join("sub")));
        assert!(isInside(&link.join("sub"), &real));
        assert!(isInside(&real.join("sub"), &link));
        assert!(!sameDir(&link, &dir));
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn facts(now: u64) -> StartupFacts {
        StartupFacts { check: true, auto: true, mode: Mode::Installed, uiRunning: false, now }
    }

    #[test]
    fn startupDecisionTable() {
        let mut f = installing();
        f.installing = None;
        f.attempts.clear();
        let cur = v("1.0.0");
        let now = 1_000_000;
        assert_eq!(startupTarget(&f, &facts(now), cur, None).as_deref(), Some("1.1.0"));
        assert_eq!(startupTarget(&f, &StartupFacts { check: false, ..facts(now) }, cur, None), None);
        assert_eq!(startupTarget(&f, &StartupFacts { auto: false, ..facts(now) }, cur, None), None);
        assert_eq!(startupTarget(&f, &StartupFacts { mode: Mode::Dev, ..facts(now) }, cur, None), None);
        assert_eq!(startupTarget(&f, &StartupFacts { mode: Mode::Portable, ..facts(now) }, cur, None).as_deref(), Some("1.1.0"));
        assert_eq!(startupTarget(&f, &StartupFacts { uiRunning: true, ..facts(now) }, cur, None), None);
        assert_eq!(startupTarget(&f, &facts(now), v("1.1.0"), None), None);
        assert_eq!(startupTarget(&f, &facts(now), cur, Some(v("1.1.0"))), None);
        f.attempt("1.1.0").installs = 1;
        f.attempt("1.1.0").lastInstallUnix = now - 3600;
        assert_eq!(startupTarget(&f, &facts(now), cur, None), None);
        f.attempt("1.1.0").lastInstallUnix = now - installGap - 1;
        assert_eq!(startupTarget(&f, &facts(now), cur, None).as_deref(), Some("1.1.0"));
        f.attempt("1.1.0").installs = 2;
        assert_eq!(startupTarget(&f, &facts(now), cur, None), None);
        f.attempts.clear();
        f.downloaded.as_mut().unwrap().sha256 = "cd".repeat(32);
        assert_eq!(startupTarget(&f, &facts(now), cur, None), None);
        f.downloaded = None;
        assert_eq!(startupTarget(&f, &facts(now), cur, None), None);
        let mut busy = installing();
        busy.attempts.clear();
        assert_eq!(startupTarget(&busy, &facts(now), cur, None), None);
    }

    #[test]
    fn processProbes() {
        assert!(processImage(std::process::id()).is_some());
        assert!(!installerAlive(std::process::id()));
        assert!(!installerAlive(0));
        assert!(isInstallerName("Lance-Setup.exe") && isInstallerName("lance-update-ab.exe") && !isInstallerName("lance-core.exe"));
        let dir = crate::util::testDir("updater-ui");
        assert!(!uiRunning(&dir));
        assert!(allPids().contains(&std::process::id()));
        assert!(waitInstaller(0, Duration::from_millis(10)));
        assert!(!namedMutexExists(r"Local\LanceUi-updater-test-none"));
        assert!(uiMutexName().starts_with(r"Local\LanceUi"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
