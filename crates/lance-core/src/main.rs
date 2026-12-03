#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use lance_core::config::ConfigStore;
use lance_core::engine::{Action, Engine, endSessionClipWait, quitClipWait};
use lance_core::hotkeys::{HotkeyManager, HotkeySink};
use lance_core::ipcserver::{EventBus, IpcServer};
use lance_core::sounds::Sounds;
use lance_core::tray::{Tray, TrayCommand, TrayHandler, TrayMenuState, signalRunningInstance};
use lance_core::updater::{self, Updater, UpdaterOptions};
use lance_core::util::wide;
use lance_core::paths::activePipe;
use lance_core::{logging, paths};
use parking_lot::Mutex;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

pub const instanceMutex: &str = "Local\\LanceCore";

const ipcRetry: Duration = Duration::from_secs(5);

fn instanceMutexFor(pipe: &str) -> String {
    paths::perPipe(instanceMutex, pipe)
}

struct Services {
    engine: Arc<Engine>,
    hotkeys: Arc<Mutex<Option<HotkeyManager>>>,
    server: Mutex<Option<IpcServer>>,
    closing: AtomicBool,
}

impl Services {
    fn shutdown(&self, clipWait: Duration) {
        self.closing.store(true, Ordering::Release);
        if let Some(h) = self.hotkeys.lock().take() {
            h.stop();
        }
        self.engine.stopWithin(clipWait);
        let server = self.server.lock().take();
        if let Some(s) = server {
            s.stop();
        }
    }

    fn startIpc(self: &Arc<Self>, pipe: String, bus: EventBus) {
        match IpcServer::start(&pipe, self.engine.clone(), bus.clone()) {
            Ok(s) => {
                *self.server.lock() = Some(s);
                return;
            }
            Err(e) => {
                log::error!("IPC indisponível: {e:#}; tentando de novo a cada {} s", ipcRetry.as_secs());
                self.engine.setIpcError(Some(format!("{e:#}")));
            }
        }
        let weak = Arc::downgrade(self);
        let spawned = std::thread::Builder::new().name("lance-ipc-retry".into()).spawn(move || {
            loop {
                let until = Instant::now() + ipcRetry;
                while Instant::now() < until {
                    if weak.upgrade().is_none_or(|s| s.closing.load(Ordering::Acquire)) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                let Some(services) = weak.upgrade() else { return };
                let mut server = services.server.lock();
                if services.closing.load(Ordering::Acquire) {
                    return;
                }
                if let Ok(s) = IpcServer::start(&pipe, services.engine.clone(), bus.clone()) {
                    *server = Some(s);
                    drop(server);
                    log::info!("IPC disponível de novo em {pipe}");
                    services.engine.setIpcError(None);
                    return;
                }
            }
        });
        if let Err(e) = spawned {
            log::error!("não foi possível agendar nova tentativa do IPC: {e}");
        }
    }
}

struct App {
    services: Arc<Services>,
}

impl TrayHandler for App {
    fn menuState(&self) -> TrayMenuState {
        self.services.engine.menuState()
    }

    fn command(&self, command: TrayCommand) {
        self.services.engine.post(Action::Tray(command));
    }

    fn endSession(&self) {
        self.services.engine.announceShutdown();
        self.services.shutdown(endSessionClipWait);
        log::info!("lance-core encerrado pelo fim da sessão");
        log::logger().flush();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a.eq_ignore_ascii_case("--version")) {
        println!("lance-core {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let background = args.iter().any(|a| a.eq_ignore_ascii_case("--background"));
    let openUi = args.iter().any(|a| a.eq_ignore_ascii_case("--open-ui"));
    logging::init(&paths::logsDir().join("core.log"));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if !lance_core::util::holdMta() {
        log::warn!("CoIncrementMTAUsage falhou");
    }
    let name = wide(&instanceMutexFor(&activePipe()));
    let mutex: HANDLE = match unsafe { CreateMutexW(None, false, name.pcwstr()) } {
        Ok(h) => h,
        Err(e) => {
            log::error!("CreateMutexW falhou: {e}");
            return;
        }
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let found = signalRunningInstance(!background);
        log::info!("lance-core já está rodando (janela encontrada: {found}); saindo");
        unsafe {
            let _ = CloseHandle(mutex);
        }
        return;
    }
    if updater::startupApply(background) {
        unsafe {
            let _ = CloseHandle(mutex);
        }
        log::info!("lance-core encerrado para a atualização");
        log::logger().flush();
        return;
    }
    if let Err(e) = run(openUi) {
        log::error!("falha fatal: {e:#}");
    }
    unsafe {
        let _ = CloseHandle(mutex);
    }
    log::info!("lance-core encerrado");
    log::logger().flush();
}

fn run(openUi: bool) -> anyhow::Result<()> {
    log::info!("lance-core {} iniciando (pid {}, {})", env!("CARGO_PKG_VERSION"), std::process::id(), std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default());
    let store = ConfigStore::system();
    let config = store.loadOrDefault();
    let sounds = Arc::new(Sounds::new(config.general.soundVolume, config.general.playSounds));
    let bus = EventBus::new();
    let engine = Engine::new(store, config.clone(), bus.clone(), sounds);

    let services = Arc::new(Services { engine: engine.clone(), hotkeys: Arc::new(Mutex::new(None)), server: Mutex::new(None), closing: AtomicBool::new(false) });
    let tray = Tray::create(Arc::new(App { services: services.clone() }), &engine.tooltip())?;
    engine.setTray(tray.handle());
    let quitHandle = tray.handle();
    engine.setQuitListener(Box::new(move || quitHandle.requestQuit()));

    let hotkeyEngine = Arc::downgrade(&engine);
    let sink: HotkeySink = Box::new(move |b| {
        if let Some(e) = hotkeyEngine.upgrade() {
            e.post(Action::Hotkey(b.clone()));
        }
    });
    match HotkeyManager::start(&config.hotkeys, sink) {
        Ok((manager, warnings)) => {
            for w in warnings {
                bus.emitError(&w);
            }
            *services.hotkeys.lock() = Some(manager);
        }
        Err(e) => log::error!("atalhos indisponíveis: {e:#}"),
    }
    let hotkeysRef = services.hotkeys.clone();
    let lastBindings = Mutex::new(config.hotkeys.clone());
    engine.setConfigListener(Box::new(move |c| {
        let mut last = lastBindings.lock();
        if *last == c.hotkeys {
            return Vec::new();
        }
        *last = c.hotkeys.clone();
        match hotkeysRef.lock().as_ref() {
            Some(m) => m.setBindings(&c.hotkeys),
            None => Vec::new(),
        }
    }));

    services.startIpc(activePipe(), bus.clone());
    engine.start();
    let updater = Updater::start(UpdaterOptions::fromEnv(), engine.clone());
    engine.setUpdater(updater.clone());
    engine.startTicker();
    if openUi {
        engine.post(Action::Tray(TrayCommand::OpenUi));
    }
    log::info!("lance-core pronto (bandeja visível: {})", tray.isVisible());
    tray.runMessageLoop();
    log::info!("encerrando");
    updater.stop();
    services.shutdown(quitClipWait);
    drop(tray);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lance_core::paths::pipePath;

    #[test]
    fn testPipeGetsItsOwnInstanceMutex() {
        assert_eq!(instanceMutexFor(lance_ipc::pipeName), instanceMutex);
        let other = instanceMutexFor(r"\.\pipe\lance-int-av0");
        assert_eq!(other, r"Local\LanceCore-lance-int-av0");
        assert_ne!(instanceMutexFor(r"\.\pipe\lance-int-av1"), other);
    }

    #[test]
    fn barePipeNamesGetThePrefix() {
        assert_eq!(pipePath(None), lance_ipc::pipeName);
        assert_eq!(pipePath(Some(" ")), lance_ipc::pipeName);
        assert_eq!(pipePath(Some("lance-integ")), r"\\.\pipe\lance-integ");
        assert_eq!(pipePath(Some(r"\\.\pipe\lance-integ")), r"\\.\pipe\lance-integ");
        assert_eq!(instanceMutexFor(&pipePath(Some("lance-core"))), instanceMutex);
        assert_eq!(instanceMutexFor(&pipePath(Some("lance-integ"))), r"Local\LanceCore-lance-integ");
    }
}
