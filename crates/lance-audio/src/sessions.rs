use crate::capture::runProcessSource;
use crate::com::{self, takePwstr, waitAny, ComApartment, Event};
use crate::process::{ancestors, fileDescription, parentMap, procInfo, ProcInfo};
use crate::source::{SourceHandle, SourceKind};
use crate::Shared;
use anyhow::{anyhow, Result};
use lance_ipc::time::nowHns;
use lance_ipc::{AudioAppInfo, AudioDeviceInfo, DeviceFlow};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread::JoinHandle;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows_core::{implement, Interface, PCWSTR};

const rescanMs: u32 = 2000;
const retryHns: i64 = 100_000_000;

pub fn withMta<T: Send>(f: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|s| {
        s.spawn(|| {
            let _com = ComApartment::mta();
            f()
        })
        .join()
        .map_err(|_| anyhow!("audio enumeration panicked"))?
    })
}

pub fn normalizeExe(name: &str) -> String {
    let n = name.trim().to_lowercase();
    let n = n.rsplit(['\\', '/']).next().unwrap_or("").to_string();
    if n.is_empty() || n.ends_with(".exe") { n } else { format!("{n}.exe") }
}

#[derive(Clone, Debug)]
pub struct SessionEntry {
    pub pid: u32,
    pub active: bool,
    pub displayName: String,
}

fn resolveIndirect(s: String) -> String {
    if !s.starts_with('@') {
        return s;
    }
    let src: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buf = [0u16; 512];
    match unsafe { SHLoadIndirectString(PCWSTR(src.as_ptr()), &mut buf, None) } {
        Ok(()) => {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        }
        Err(_) => String::new(),
    }
}

pub fn collectSessions(manager: &IAudioSessionManager2, out: &mut Vec<SessionEntry>, withNames: bool) {
    unsafe {
        let Ok(list) = manager.GetSessionEnumerator() else { return };
        let count = list.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(control) = list.GetSession(i) else { continue };
            let Ok(c2) = control.cast::<IAudioSessionControl2>() else { continue };
            if c2.IsSystemSoundsSession() == S_OK {
                continue;
            }
            let state = c2.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let Ok(pid) = c2.GetProcessId() else { continue };
            if pid == 0 {
                continue;
            }
            let displayName = if withNames { c2.GetDisplayName().map(takePwstr).map(resolveIndirect).unwrap_or_default() } else { String::new() };
            out.push(SessionEntry { pid, active: state == AudioSessionStateActive, displayName });
        }
    }
}

fn renderDevices(en: &IMMDeviceEnumerator) -> Vec<IMMDevice> {
    let mut v = Vec::new();
    unsafe {
        if let Ok(list) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
            for i in 0..list.GetCount().unwrap_or(0) {
                if let Ok(d) = list.Item(i) {
                    v.push(d);
                }
            }
        }
    }
    v
}

fn sessionManager(device: &IMMDevice) -> Option<IAudioSessionManager2> {
    unsafe { device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) }.ok()
}

pub fn listAudioApps() -> Result<Vec<AudioAppInfo>> {
    withMta(|| {
        let en = com::enumerator()?;
        let mut sessions = Vec::new();
        for d in renderDevices(&en) {
            if let Some(m) = sessionManager(&d) {
                collectSessions(&m, &mut sessions, true);
            }
        }
        let own = std::process::id();
        let mut byPid: HashMap<u32, (bool, String)> = HashMap::new();
        for s in sessions {
            if s.pid == own {
                continue;
            }
            let e = byPid.entry(s.pid).or_insert((false, String::new()));
            e.0 |= s.active;
            if e.1.is_empty() {
                e.1 = s.displayName;
            }
        }
        let mut apps = Vec::new();
        for (pid, (active, sessionName)) in byPid {
            let Some(info) = procInfo(pid) else { continue };
            if info.exeLower == "audiodg.exe" || info.exeName.is_empty() {
                continue;
            }
            let displayName = if !sessionName.trim().is_empty() {
                sessionName.trim().to_string()
            } else if let Some(d) = fileDescription(&info.exePath) {
                d
            } else {
                info.exeName.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()
            };
            apps.push(AudioAppInfo { pid, exeName: info.exeName, displayName, exePath: info.exePath, active });
        }
        apps.sort_by(|a, b| b.active.cmp(&a.active).then(a.displayName.to_lowercase().cmp(&b.displayName.to_lowercase())).then(a.pid.cmp(&b.pid)));
        Ok(apps)
    })
}

pub fn listDevices() -> Result<Vec<AudioDeviceInfo>> {
    withMta(|| {
        let en = com::enumerator()?;
        let defaultRender = com::defaultDeviceId(&en, eRender);
        let defaultCapture = com::defaultDeviceId(&en, eCapture);
        let mut out = Vec::new();
        unsafe {
            let list = en.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE)?;
            for i in 0..list.GetCount()? {
                let Ok(d) = list.Item(i) else { continue };
                let id = com::deviceId(&d);
                let flow = match d.cast::<IMMEndpoint>().and_then(|e| e.GetDataFlow()) {
                    Ok(f) if f == eCapture => DeviceFlow::Capture,
                    _ => DeviceFlow::Render,
                };
                let isDefault = match flow {
                    DeviceFlow::Render => id == defaultRender,
                    DeviceFlow::Capture => id == defaultCapture,
                };
                out.push(AudioDeviceInfo { name: com::friendlyName(&d), id, flow, isDefault });
            }
        }
        out.sort_by(|a, b| (a.flow as u8).cmp(&(b.flow as u8)).then(b.isDefault.cmp(&a.isDefault)).then(a.name.cmp(&b.name)));
        Ok(out)
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum DynKind {
    App { exe: String },
    OtherApps,
}

#[derive(Clone, Debug)]
pub struct DynamicSpec {
    pub track: usize,
    pub kind: DynKind,
    pub gain: f32,
    pub display: String,
}

#[derive(Clone, Debug)]
pub struct SessionProc {
    pub pid: u32,
    pub info: ProcInfo,
}

fn hasAncestorIn(p: &SessionProc, set: &HashMap<u32, u64>, parents: &HashMap<u32, u32>) -> bool {
    for a in ancestors(p.pid, parents) {
        if let Some(&created) = set.get(&a) {
            return created == 0 || p.info.created == 0 || created <= p.info.created;
        }
    }
    false
}

pub fn selectPids(kind: &DynKind, procs: &[SessionProc], assigned: &HashSet<String>, parents: &HashMap<u32, u32>, onDefault: &HashSet<u32>) -> Vec<u32> {
    match kind {
        DynKind::App { exe } => {
            let matches: Vec<&SessionProc> = procs.iter().filter(|p| &p.info.exeLower == exe).collect();
            let set: HashMap<u32, u64> = matches.iter().map(|p| (p.pid, p.info.created)).collect();
            matches.iter().filter(|p| !hasAncestorIn(p, &set, parents)).map(|p| p.pid).collect()
        }
        DynKind::OtherApps => {
            let excluded: Vec<&SessionProc> = procs.iter().filter(|p| assigned.contains(&p.info.exeLower)).collect();
            let candidates: Vec<&SessionProc> =
                procs.iter().filter(|p| !assigned.contains(&p.info.exeLower) && p.info.exeLower != "audiodg.exe" && p.pid > 4 && onDefault.contains(&p.pid)).collect();
            let candidateSet: HashMap<u32, u64> = candidates.iter().map(|p| (p.pid, p.info.created)).collect();
            let mut unsafePids = HashSet::new();
            for e in &excluded {
                for a in ancestors(e.pid, parents) {
                    if let Some(&created) = candidateSet.get(&a)
                        && (created == 0 || e.info.created == 0 || created <= e.info.created)
                    {
                        unsafePids.insert(a);
                    }
                }
            }
            let safe: Vec<&SessionProc> = candidates.into_iter().filter(|p| !unsafePids.contains(&p.pid)).collect();
            let safeSet: HashMap<u32, u64> = safe.iter().map(|p| (p.pid, p.info.created)).collect();
            safe.iter().filter(|p| !hasAncestorIn(p, &safeSet, parents)).map(|p| p.pid).collect()
        }
    }
}

#[implement(IAudioSessionNotification)]
struct SessionNotifier {
    event: Arc<Event>,
}

impl IAudioSessionNotification_Impl for SessionNotifier_Impl {
    fn OnSessionCreated(&self, _session: windows_core::Ref<IAudioSessionControl>) -> windows_core::Result<()> {
        self.event.set();
        Ok(())
    }
}

struct Client {
    handle: Arc<SourceHandle>,
    created: u64,
}

pub struct Watcher {
    shared: Arc<Shared>,
    specs: Vec<DynamicSpec>,
    statics: Vec<Arc<SourceHandle>>,
    assigned: HashSet<String>,
    notify: Arc<Event>,
    managers: Vec<(String, IAudioSessionManager2)>,
    clients: HashMap<(usize, u32), Client>,
    threads: Vec<JoinHandle<()>>,
    failed: HashMap<(usize, u32), i64>,
    lastPids: Vec<u32>,
    parents: HashMap<u32, u32>,
    ownPid: u32,
}

impl Watcher {
    pub fn new(shared: Arc<Shared>, specs: Vec<DynamicSpec>, statics: Vec<Arc<SourceHandle>>, assigned: HashSet<String>, notify: Arc<Event>) -> Self {
        Self {
            shared,
            specs,
            statics,
            assigned,
            notify,
            managers: Vec::new(),
            clients: HashMap::new(),
            threads: Vec::new(),
            failed: HashMap::new(),
            lastPids: Vec::new(),
            parents: HashMap::new(),
            ownPid: std::process::id(),
        }
    }

    pub fn run(mut self) {
        let _com = ComApartment::mta();
        let en = match com::enumerator() {
            Ok(e) => e,
            Err(e) => {
                log::error!("audio watcher: {e:#}");
                return;
            }
        };
        let notifier: IAudioSessionNotification = SessionNotifier { event: self.notify.clone() }.into();
        let handles = [self.notify.handle(), self.shared.stopEvent.handle()];
        loop {
            if !self.specs.is_empty() {
                self.syncManagers(&en, &notifier);
                self.rescan(&en);
            }
            self.checkDefaults(&en);
            self.reap();
            let woke = waitAny(&handles, rescanMs);
            if woke == Some(1) || self.shared.stop.load(Ordering::SeqCst) {
                break;
            }
        }
        for (_, m) in self.managers.drain(..) {
            unsafe { _ = m.UnregisterSessionNotification(&notifier) };
        }
        for (_, c) in self.clients.drain() {
            c.handle.requestStop();
        }
        for t in self.threads.drain(..) {
            _ = t.join();
        }
    }

    fn syncManagers(&mut self, en: &IMMDeviceEnumerator, notifier: &IAudioSessionNotification) {
        let devices = renderDevices(en);
        let ids: Vec<String> = devices.iter().map(com::deviceId).collect();
        let mut i = 0;
        while i < self.managers.len() {
            if ids.contains(&self.managers[i].0) {
                i += 1;
            } else {
                let (_, m) = self.managers.remove(i);
                unsafe { _ = m.UnregisterSessionNotification(notifier) };
            }
        }
        for (d, id) in devices.iter().zip(ids) {
            if self.managers.iter().any(|(m, _)| *m == id) {
                continue;
            }
            let Some(m) = sessionManager(d) else { continue };
            unsafe {
                _ = m.GetSessionEnumerator();
                if let Err(e) = m.RegisterSessionNotification(notifier) {
                    log::warn!("RegisterSessionNotification: {e}");
                }
            }
            self.managers.push((id, m));
        }
    }

    fn rescan(&mut self, en: &IMMDeviceEnumerator) {
        let defaultId = com::defaultDeviceId(en, eRender);
        let mut sessions = Vec::new();
        let mut onDefault = HashSet::new();
        for (id, m) in &self.managers {
            let before = sessions.len();
            collectSessions(m, &mut sessions, false);
            if *id == defaultId {
                onDefault.extend(sessions[before..].iter().map(|s| s.pid));
            }
        }
        let mut pids: Vec<u32> = sessions.iter().map(|s| s.pid).filter(|&p| p != self.ownPid).collect();
        pids.sort_unstable();
        pids.dedup();
        let procs: Vec<SessionProc> = pids.iter().filter_map(|&pid| procInfo(pid).map(|info| SessionProc { pid, info })).collect();
        if pids != self.lastPids {
            self.parents = parentMap();
            self.lastPids = pids;
        }
        let now = nowHns();
        let finished: Vec<(usize, u32)> = self.clients.iter().filter(|(_, c)| c.handle.finished.load(Ordering::SeqCst)).map(|(k, _)| *k).collect();
        for key in finished {
            self.clients.remove(&key);
            self.failed.insert(key, now);
        }
        self.failed.retain(|_, t| now - *t < retryHns);
        for si in 0..self.specs.len() {
            let desired = selectPids(&self.specs[si].kind, &procs, &self.assigned, &self.parents, &onDefault);
            let stale: Vec<(usize, u32)> = self
                .clients
                .iter()
                .filter(|((s, pid), c)| *s == si && (!desired.contains(pid) || procs.iter().any(|p| p.pid == *pid && p.info.created != c.created)))
                .map(|(k, _)| *k)
                .collect();
            for key in stale {
                if let Some(c) = self.clients.remove(&key) {
                    log::info!("audio: detaching {}", c.handle.label.lock());
                    c.handle.requestStop();
                }
            }
            for pid in desired {
                let key = (si, pid);
                if self.clients.contains_key(&key) || self.failed.contains_key(&key) {
                    continue;
                }
                let Some(p) = procs.iter().find(|p| p.pid == pid) else { continue };
                self.attach(si, p);
            }
        }
    }

    fn attach(&mut self, si: usize, p: &SessionProc) {
        let spec = &self.specs[si];
        let name = if spec.display.trim().is_empty() { p.info.exeName.clone() } else { spec.display.clone() };
        let label = format!("{name} (pid {})", p.pid);
        let handle = match SourceHandle::new(SourceKind::Process { pid: p.pid }, spec.gain, label) {
            Ok(h) => Arc::new(h),
            Err(e) => {
                log::warn!("audio: {e:#}");
                return;
            }
        };
        log::info!("audio: attaching {} to track {}", handle.label.lock(), spec.track);
        self.shared.tracks[spec.track].sources.lock().push(handle.clone());
        let h = handle.clone();
        match std::thread::Builder::new().name(format!("lance-audio-pid{}", p.pid)).spawn(move || runProcessSource(h)) {
            Ok(t) => self.threads.push(t),
            Err(e) => {
                log::warn!("audio: spawn failed: {e}");
                handle.markFinished();
            }
        }
        self.clients.insert((si, p.pid), Client { handle, created: p.info.created });
    }

    fn checkDefaults(&self, en: &IMMDeviceEnumerator) {
        let mut render: Option<String> = None;
        let mut capture: Option<String> = None;
        for s in &self.statics {
            let flow = match &s.kind {
                SourceKind::SystemOutput { deviceId: None } => eRender,
                SourceKind::Microphone { deviceId: None } => eCapture,
                _ => continue,
            };
            let slot = if flow == eRender { &mut render } else { &mut capture };
            let current = slot.get_or_insert_with(|| com::defaultDeviceId(en, flow)).clone();
            let opened = s.openedDevice.lock().clone();
            if !current.is_empty() && !opened.is_empty() && current != opened {
                log::info!("audio: default device changed, reopening {:?}", s.kind);
                s.openedDevice.lock().clear();
                s.requestReopen();
            }
        }
    }

    fn reap(&mut self) {
        let mut i = 0;
        while i < self.threads.len() {
            if self.threads[i].is_finished() {
                _ = self.threads.swap_remove(i).join();
            } else {
                i += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, exe: &str, created: u64) -> SessionProc {
        SessionProc { pid, info: ProcInfo { exePath: String::new(), exeName: exe.into(), exeLower: exe.to_lowercase(), created } }
    }

    #[test]
    fn appDedupesProcessTree() {
        let procs = vec![proc(10, "Discord.exe", 1), proc(11, "Discord.exe", 2), proc(20, "Discord.exe", 3)];
        let parents: HashMap<u32, u32> = [(11, 10), (10, 5), (20, 7)].into_iter().collect();
        let all: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
        let mut got = selectPids(&DynKind::App { exe: "discord.exe".into() }, &procs, &HashSet::new(), &parents, &all);
        got.sort();
        assert_eq!(got, vec![10, 20]);
    }

    #[test]
    fn otherAppsSkipsAssignedAndUnsafeTrees() {
        let procs = vec![proc(100, "steam.exe", 1), proc(101, "cs2.exe", 5), proc(102, "steamwebhelper.exe", 3), proc(200, "chrome.exe", 1), proc(201, "chrome.exe", 2), proc(300, "audiodg.exe", 1)];
        let parents: HashMap<u32, u32> = [(101, 100), (102, 100), (201, 200)].into_iter().collect();
        let assigned: HashSet<String> = ["cs2.exe".to_string()].into_iter().collect();
        let all: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
        let mut got = selectPids(&DynKind::OtherApps, &procs, &assigned, &parents, &all);
        got.sort();
        assert_eq!(got, vec![102, 200]);
        let onlySome: HashSet<u32> = [101, 102].into_iter().collect();
        assert_eq!(selectPids(&DynKind::OtherApps, &procs, &assigned, &parents, &onlySome), vec![102]);
    }

    #[test]
    fn reusedParentPidIsNotAnAncestor() {
        let procs = vec![proc(10, "a.exe", 50), proc(11, "a.exe", 20)];
        let parents: HashMap<u32, u32> = [(11, 10)].into_iter().collect();
        let all: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
        let mut got = selectPids(&DynKind::App { exe: "a.exe".into() }, &procs, &HashSet::new(), &parents, &all);
        got.sort();
        assert_eq!(got, vec![10, 11]);
    }

    #[test]
    fn normalizesExeNames() {
        assert_eq!(normalizeExe("Discord"), "discord.exe");
        assert_eq!(normalizeExe("C:\\X\\Game.EXE"), "game.exe");
    }
}
