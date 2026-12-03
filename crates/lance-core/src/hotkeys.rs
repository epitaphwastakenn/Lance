use crate::i18n::Msg;
use crate::util::{setThreadBelowNormal, wide};
use anyhow::{Result, anyhow};
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use lance_ipc::HotkeyBinding;
use std::thread::JoinHandle;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey};
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_HOTKEY};

pub const modAlt: u32 = 0x0001;
pub const modControl: u32 = 0x0002;
pub const modShift: u32 = 0x0004;
pub const modWin: u32 = 0x0008;
pub const modNoRepeat: u32 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
}

const namedKeys: &[(&str, u32)] = &[
    ("PrintScreen", 0x2C), ("Insert", 0x2D), ("Delete", 0x2E), ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22),
    ("Pause", 0x13), ("ScrollLock", 0x91), ("Up", 0x26), ("Down", 0x28), ("Left", 0x25), ("Right", 0x27), ("Space", 0x20),
    ("Tab", 0x09), ("Enter", 0x0D), ("Escape", 0x1B), ("Backspace", 0x08), ("NumpadMultiply", 0x6A), ("NumpadAdd", 0x6B),
    ("NumpadSubtract", 0x6D), ("NumpadDecimal", 0x6E), ("NumpadDivide", 0x6F), (";", 0xBA), ("=", 0xBB), (",", 0xBC), ("-", 0xBD),
    (".", 0xBE), ("/", 0xBF), ("`", 0xC0), ("[", 0xDB), ("\\", 0xDC), ("]", 0xDD), ("'", 0xDE), ("Oem102", 0xE2), ("AbntC1", 0xC1),
    ("AbntC2", 0xC2),
];

const keyAliases: &[(&str, &str)] = &[
    ("prtsc", "PrintScreen"), ("prtscr", "PrintScreen"), ("printscr", "PrintScreen"), ("print", "PrintScreen"), ("snapshot", "PrintScreen"),
    ("ins", "Insert"), ("del", "Delete"), ("pgup", "PageUp"), ("prior", "PageUp"), ("pgdn", "PageDown"), ("next", "PageDown"),
    ("break", "Pause"), ("scroll", "ScrollLock"), ("scrlk", "ScrollLock"), ("arrowup", "Up"), ("arrowdown", "Down"),
    ("arrowleft", "Left"), ("arrowright", "Right"), ("return", "Enter"), ("esc", "Escape"), ("back", "Backspace"),
    ("multiply", "NumpadMultiply"), ("add", "NumpadAdd"), ("subtract", "NumpadSubtract"), ("decimal", "NumpadDecimal"),
    ("divide", "NumpadDivide"), ("numpad*", "NumpadMultiply"), ("numpad+", "NumpadAdd"), ("numpad-", "NumpadSubtract"),
    ("numpad.", "NumpadDecimal"), ("numpad/", "NumpadDivide"), ("semicolon", ";"), ("oem1", ";"), ("oemsemicolon", ";"), ("plus", "="),
    ("+", "="), ("equals", "="), ("oemplus", "="), ("comma", ","), ("oemcomma", ","), ("minus", "-"), ("oemminus", "-"), ("period", "."),
    ("oemperiod", "."), ("slash", "/"), ("oem2", "/"), ("oemquestion", "/"), ("backquote", "`"), ("grave", "`"), ("oem3", "`"),
    ("oemtilde", "`"), ("bracketleft", "["), ("oem4", "["), ("oemopenbrackets", "["), ("backslash", "\\"), ("oem5", "\\"),
    ("oempipe", "\\"), ("bracketright", "]"), ("oem6", "]"), ("oemclosebrackets", "]"), ("quote", "'"), ("oem7", "'"),
    ("oemquotes", "'"), ("oembackslash", "Oem102"),
];

fn lookupNamed(name: &str) -> Option<(&'static str, u32)> {
    let lower = name.to_ascii_lowercase();
    let canonical = keyAliases.iter().find(|(a, _)| *a == lower).map(|(_, c)| *c);
    let target = canonical.map(|c| c.to_ascii_lowercase()).unwrap_or(lower);
    namedKeys.iter().find(|(n, _)| n.to_ascii_lowercase() == target).map(|(n, v)| (*n, *v))
}

fn parseKey(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    if bytes.len() == 1 {
        let c = bytes[0];
        if c.is_ascii_lowercase() {
            return Some(c.to_ascii_uppercase() as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    if bytes.len() == 2 && bytes[0] == b'd' && bytes[1].is_ascii_digit() {
        return Some(bytes[1] as u32);
    }
    if let Some(rest) = lower.strip_prefix('f') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) && !rest.starts_with('0') {
                return Some(0x70 + n - 1);
            }
        }
    }
    for prefix in ["numpad", "num"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
                return Some(0x60 + (rest.as_bytes()[0] - b'0') as u32);
            }
        }
    }
    lookupNamed(name).map(|(_, v)| v)
}

fn keyName(vk: u32) -> String {
    match vk {
        0x41..=0x5A | 0x30..=0x39 => char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        _ => namedKeys.iter().find(|(_, v)| *v == vk).map(|(n, _)| n.to_string()).unwrap_or_else(|| format!("0x{vk:02X}")),
    }
}

pub fn parseHotkey(text: &str) -> Result<Hotkey, Msg> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(Msg::new("hotkey.empty"));
    }
    let (modsPart, keyPart) = if trimmed == "+" {
        ("", "+")
    } else if let Some(rest) = trimmed.strip_suffix("++") {
        (rest, "+")
    } else {
        match trimmed.rfind('+') {
            Some(i) => (&trimmed[..i], &trimmed[i + 1..]),
            None => ("", trimmed),
        }
    };
    let mut modifiers = 0u32;
    for token in modsPart.split('+').map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let bit = match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => modControl,
            "shift" => modShift,
            "alt" | "menu" => modAlt,
            "win" | "windows" | "super" | "meta" | "lwin" | "rwin" => modWin,
            _ => return Err(Msg::new("hotkey.unknownModifier").arg(token).arg(text)),
        };
        if modifiers & bit != 0 {
            return Err(Msg::new("hotkey.repeatedModifier").arg(text));
        }
        modifiers |= bit;
    }
    let key = keyPart.trim();
    if key.is_empty() {
        return Err(Msg::new("hotkey.noKey").arg(text));
    }
    if matches!(key.to_ascii_lowercase().as_str(), "ctrl" | "control" | "shift" | "alt" | "win" | "windows") {
        return Err(Msg::new("hotkey.noKey").arg(text));
    }
    let vk = parseKey(key).ok_or_else(|| Msg::new("hotkey.unknownKey").arg(key).arg(text))?;
    Ok(Hotkey { modifiers, vk })
}

pub fn formatHotkey(hotkey: Hotkey) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(5);
    if hotkey.modifiers & modControl != 0 {
        parts.push("Ctrl".into());
    }
    if hotkey.modifiers & modShift != 0 {
        parts.push("Shift".into());
    }
    if hotkey.modifiers & modAlt != 0 {
        parts.push("Alt".into());
    }
    if hotkey.modifiers & modWin != 0 {
        parts.push("Win".into());
    }
    parts.push(keyName(hotkey.vk));
    parts.join("+")
}

pub fn normalizeKeys(text: &str) -> Result<String, Msg> {
    parseHotkey(text).map(formatHotkey)
}

pub type HotkeySink = Box<dyn Fn(&HotkeyBinding) + Send + Sync>;

enum Command {
    Set(Vec<HotkeyBinding>, Sender<Vec<Msg>>),
    Stop,
}

const wmCommand: u32 = WM_APP + 1;

pub struct HotkeyManager {
    hwnd: isize,
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl HotkeyManager {
    pub fn start(bindings: &[HotkeyBinding], onHotkey: HotkeySink) -> Result<(Self, Vec<Msg>)> {
        let (commands, receiver) = unbounded::<Command>();
        let (ready, readyRx) = bounded::<Result<isize, String>>(1);
        let thread = std::thread::Builder::new().name("lance-hotkeys".into()).spawn(move || hotkeyThread(receiver, ready, onHotkey))?;
        let hwnd = match readyRx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(h)) => h,
            Ok(Err(e)) => return Err(anyhow!(e)),
            Err(_) => return Err(anyhow!("hotkey thread did not respond")),
        };
        let manager = Self { hwnd, commands, thread: Some(thread) };
        let warnings = manager.setBindings(bindings);
        Ok((manager, warnings))
    }

    pub fn setBindings(&self, bindings: &[HotkeyBinding]) -> Vec<Msg> {
        let (reply, replyRx) = bounded(1);
        if self.commands.send(Command::Set(bindings.to_vec(), reply)).is_err() {
            return vec![Msg::new("hotkey.threadStopped")];
        }
        self.wake();
        replyRx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| vec![Msg::new("hotkey.threadNotResponding")])
    }

    fn wake(&self) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as _)), wmCommand, WPARAM(0), LPARAM(0));
        }
    }

    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(t) = self.thread.take() {
            let _ = self.commands.send(Command::Stop);
            self.wake();
            let _ = t.join();
        }
    }
}

impl Drop for HotkeyManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn hotkeyThread(commands: Receiver<Command>, ready: Sender<Result<isize, String>>, onHotkey: HotkeySink) {
    setThreadBelowNormal();
    let className = wide("STATIC");
    let title = wide("LanceCoreHotkeys");
    let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), className.pcwstr(), title.pcwstr(), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) };
    let hwnd = match hwnd {
        Ok(h) => h,
        Err(e) => {
            let _ = ready.send(Err(format!("CreateWindowExW failed: {e}")));
            return;
        }
    };
    let _ = ready.send(Ok(hwnd.0 as isize));
    let mut active: Vec<HotkeyBinding> = Vec::new();
    let mut msg = MSG::default();
    loop {
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if r.0 <= 0 {
            break;
        }
        if msg.message == WM_HOTKEY {
            if let Some(b) = active.get(msg.wParam.0) {
                log::info!("atalho {} ({})", b.keys, b.id);
                onHotkey(b);
            }
            continue;
        }
        if msg.message == wmCommand {
            let mut stop = false;
            while let Ok(c) = commands.try_recv() {
                match c {
                    Command::Set(bindings, reply) => {
                        unregisterAll(hwnd, active.len());
                        let (registered, warnings) = registerAll(hwnd, &bindings);
                        active = registered;
                        let _ = reply.send(warnings);
                    }
                    Command::Stop => stop = true,
                }
            }
            if stop {
                unregisterAll(hwnd, active.len());
                active.clear();
                unsafe {
                    let _ = DestroyWindow(hwnd);
                    PostQuitMessage(0);
                }
            }
            continue;
        }
        unsafe {
            DispatchMessageW(&msg);
        }
    }
}

fn unregisterAll(hwnd: HWND, count: usize) {
    for id in 0..count {
        unsafe {
            let _ = UnregisterHotKey(Some(hwnd), id as i32);
        }
    }
}

fn registerAll(hwnd: HWND, bindings: &[HotkeyBinding]) -> (Vec<HotkeyBinding>, Vec<Msg>) {
    let mut registered: Vec<HotkeyBinding> = Vec::with_capacity(bindings.len());
    let mut used: Vec<Hotkey> = Vec::with_capacity(bindings.len());
    let mut warnings = Vec::new();
    for b in bindings {
        let hk = match parseHotkey(&b.keys) {
            Ok(h) => h,
            Err(e) => {
                warnings.push(e);
                continue;
            }
        };
        if used.contains(&hk) {
            warnings.push(Msg::new("hotkey.duplicate").arg(formatHotkey(hk)));
            continue;
        }
        let id = registered.len() as i32;
        let r = unsafe { RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(hk.modifiers | modNoRepeat), hk.vk) };
        match r {
            Ok(()) => {
                used.push(hk);
                registered.push(b.clone());
            }
            Err(e) if e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() => {
                warnings.push(Msg::new("hotkey.inUse").arg(formatHotkey(hk)));
            }
            Err(e) => warnings.push(Msg::new("hotkey.registerFailed").arg(formatHotkey(hk)).arg(e.message())),
        }
    }
    for w in &warnings {
        log::warn!("{w}");
    }
    log::info!("{} atalho(s) registrado(s)", registered.len());
    (registered, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: &str) -> Hotkey {
        parseHotkey(t).unwrap()
    }

    #[test]
    fn parsesModifiersAndKeys() {
        assert_eq!(p("Alt+F10"), Hotkey { modifiers: modAlt, vk: 0x79 });
        assert_eq!(p("ctrl+shift+alt+win+F24"), Hotkey { modifiers: modControl | modShift | modAlt | modWin, vk: 0x87 });
        assert_eq!(p("Ctrl + Shift + a"), Hotkey { modifiers: modControl | modShift, vk: 0x41 });
        assert_eq!(p("Alt+7"), Hotkey { modifiers: modAlt, vk: 0x37 });
        assert_eq!(p("Alt+D7"), Hotkey { modifiers: modAlt, vk: 0x37 });
        assert_eq!(p("Ctrl+Numpad5"), Hotkey { modifiers: modControl, vk: 0x65 });
        assert_eq!(p("Ctrl+NumPad0"), Hotkey { modifiers: modControl, vk: 0x60 });
        assert_eq!(p("PrintScreen"), Hotkey { modifiers: 0, vk: 0x2C });
        assert_eq!(p("Shift+PrtSc"), Hotkey { modifiers: modShift, vk: 0x2C });
        assert_eq!(p("Alt+PageUp").vk, 0x21);
        assert_eq!(p("Alt+PgDn").vk, 0x22);
        assert_eq!(p("Alt+Home").vk, 0x24);
        assert_eq!(p("Alt+End").vk, 0x23);
        assert_eq!(p("Alt+Insert").vk, 0x2D);
        assert_eq!(p("Ctrl+Pause").vk, 0x13);
        assert_eq!(p("Ctrl+ScrollLock").vk, 0x91);
        assert_eq!(p("Ctrl+Up").vk, 0x26);
        assert_eq!(p("Ctrl+ArrowLeft").vk, 0x25);
        assert_eq!(p("Ctrl+Right").vk, 0x27);
        assert_eq!(p("Ctrl+Down").vk, 0x28);
        assert_eq!(p("Ctrl+;").vk, 0xBA);
        assert_eq!(p("Ctrl+,").vk, 0xBC);
        assert_eq!(p("Ctrl+-").vk, 0xBD);
        assert_eq!(p("Ctrl+.").vk, 0xBE);
        assert_eq!(p("Ctrl+/").vk, 0xBF);
        assert_eq!(p("Ctrl+`").vk, 0xC0);
        assert_eq!(p("Ctrl+[").vk, 0xDB);
        assert_eq!(p("Ctrl+\\").vk, 0xDC);
        assert_eq!(p("Ctrl+]").vk, 0xDD);
        assert_eq!(p("Ctrl+'").vk, 0xDE);
        assert_eq!(p("Ctrl+="), Hotkey { modifiers: modControl, vk: 0xBB });
        assert_eq!(p("Ctrl++"), Hotkey { modifiers: modControl, vk: 0xBB });
        assert_eq!(p("Ctrl+OemPlus").vk, 0xBB);
        assert_eq!(p("Alt+NumpadAdd").vk, 0x6B);
    }

    #[test]
    fn rejectsInvalid() {
        assert!(parseHotkey("").is_err());
        assert!(parseHotkey("Ctrl+").is_err());
        assert!(parseHotkey("Ctrl+Shift").is_err());
        assert!(parseHotkey("Hyper+F1").is_err());
        assert!(parseHotkey("Ctrl+Ctrl+F1").is_err());
        assert!(parseHotkey("Alt+F25").is_err());
        assert!(parseHotkey("Alt+F0").is_err());
        assert!(parseHotkey("Alt+Banana").is_err());
        assert_eq!(parseHotkey("").unwrap_err().code, "hotkey.empty");
        assert_eq!(parseHotkey("Hyper+F1").unwrap_err(), Msg::new("hotkey.unknownModifier").arg("Hyper").arg("Hyper+F1"));
        assert_eq!(parseHotkey("Ctrl+Ctrl+F1").unwrap_err().code, "hotkey.repeatedModifier");
        assert_eq!(parseHotkey("Ctrl+Shift").unwrap_err().code, "hotkey.noKey");
        assert_eq!(parseHotkey("Alt+Banana").unwrap_err(), Msg::new("hotkey.unknownKey").arg("Banana").arg("Alt+Banana"));
    }

    #[test]
    fn formatsCanonically() {
        assert_eq!(normalizeKeys("shift+ctrl+f9").unwrap(), "Ctrl+Shift+F9");
        assert_eq!(normalizeKeys("win+alt+prtsc").unwrap(), "Alt+Win+PrintScreen");
        assert_eq!(normalizeKeys("Ctrl++").unwrap(), "Ctrl+=");
        assert_eq!(normalizeKeys("alt+numpad3").unwrap(), "Alt+Numpad3");
        assert_eq!(normalizeKeys("alt+oem5").unwrap(), "Alt+\\");
        for t in ["Alt+F10", "Ctrl+Shift+Alt+Win+Z", "Ctrl+0", "Alt+Left", "Ctrl+Shift+PageDown", "Alt+NumpadDivide", "Ctrl+Oem102"] {
            let n = normalizeKeys(t).unwrap();
            assert_eq!(n, t);
            assert_eq!(normalizeKeys(&n).unwrap(), n);
        }
    }

    #[test]
    fn registersAndReportsConflicts() {
        let sink: HotkeySink = Box::new(|_| {});
        let bindings = vec![
            HotkeyBinding { id: "a".into(), keys: "Ctrl+Shift+Alt+F23".into(), action: lance_ipc::HotkeyAction::ToggleVoice },
            HotkeyBinding { id: "b".into(), keys: "Ctrl+Shift+Alt+F23".into(), action: lance_ipc::HotkeyAction::ToggleBuffer },
            HotkeyBinding { id: "c".into(), keys: "Nope+F1".into(), action: lance_ipc::HotkeyAction::ToggleBuffer },
        ];
        let (manager, warnings) = HotkeyManager::start(&bindings, sink).unwrap();
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        let sink2: HotkeySink = Box::new(|_| {});
        let (other, warnings2) = HotkeyManager::start(&bindings[..1], sink2).unwrap();
        assert_eq!(warnings2.len(), 1);
        assert_eq!(warnings2[0], Msg::new("hotkey.inUse").arg("Ctrl+Shift+Alt+F23"), "{warnings2:?}");
        other.stop();
        let w3 = manager.setBindings(&[HotkeyBinding { id: "x".into(), keys: "Ctrl+Shift+Alt+F22".into(), action: lance_ipc::HotkeyAction::ToggleVoice }]);
        assert!(w3.is_empty(), "{w3:?}");
        manager.stop();
    }
    #[test]
    #[ignore]
    fn injectedHotkeyFires() {
        use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY};
        let (tx, rx) = crossbeam_channel::unbounded::<String>();
        let sink: HotkeySink = Box::new(move |b| {
            let _ = tx.send(b.id.clone());
        });
        let bindings = vec![HotkeyBinding { id: "teste".into(), keys: "Ctrl+Shift+Alt+F22".into(), action: lance_ipc::HotkeyAction::ToggleVoice }];
        let (manager, warnings) = HotkeyManager::start(&bindings, sink).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        let key = |vk: u16, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } } };
        let inputs = [key(0x11, false), key(0x10, false), key(0x12, false), key(0x85, false), key(0x85, true), key(0x12, true), key(0x10, true), key(0x11, true)];
        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
        assert_eq!(sent as usize, inputs.len(), "SendInput bloqueado (tela bloqueada?)");
        let got = rx.recv_timeout(Duration::from_secs(2)).expect("WM_HOTKEY não chegou");
        assert_eq!(got, "teste");
        manager.stop();
    }
}
