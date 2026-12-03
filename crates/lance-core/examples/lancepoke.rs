use lance_core::tray::{windowClass, wmTrayCallback};
use lance_core::util::wide;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_DOWN, VK_F22, VK_MENU, VK_RETURN, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SendMessageW, WM_CLOSE, WM_CONTEXTMENU, WM_ENDSESSION, WM_KEYDOWN, WM_KEYUP, WM_QUERYENDSESSION};

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn hotkey() {
    let keys = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_F22];
    let mut inputs: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).collect();
    inputs.extend(keys.iter().rev().map(|k| key(*k, true)));
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    println!("SendInput: {sent}/{} eventos", inputs.len());
}

fn trayWindow() -> HWND {
    let class = wide(windowClass);
    unsafe { FindWindowW(class.pcwstr(), None) }.expect("janela da bandeja do lance-core não encontrada")
}

fn menuOf(thread: u32) -> Option<HWND> {
    let class = wide("#32768");
    let mut after: Option<HWND> = None;
    loop {
        let h = unsafe { FindWindowExW(None, after, class.pcwstr(), None) }.ok()?;
        if h.is_invalid() {
            return None;
        }
        let owner = unsafe { GetWindowThreadProcessId(h, None) };
        if owner == thread && unsafe { IsWindowVisible(h) }.as_bool() {
            return Some(h);
        }
        after = Some(h);
    }
}

fn tray(position: usize) {
    let hwnd = trayWindow();
    let thread = unsafe { GetWindowThreadProcessId(hwnd, None) };
    unsafe { PostMessageW(Some(hwnd), wmTrayCallback, WPARAM(0), LPARAM(WM_CONTEXTMENU as isize)) }.expect("PostMessage");
    let deadline = Instant::now() + Duration::from_secs(3);
    let menu = loop {
        if let Some(m) = menuOf(thread) {
            break m;
        }
        if Instant::now() > deadline {
            eprintln!("o menu da bandeja não abriu");
            std::process::exit(2);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    std::thread::sleep(Duration::from_millis(150));
    let press = |vk: VIRTUAL_KEY| unsafe {
        let _ = PostMessageW(Some(menu), WM_KEYDOWN, WPARAM(vk.0 as usize), LPARAM(0));
        let _ = PostMessageW(Some(menu), WM_KEYUP, WPARAM(vk.0 as usize), LPARAM(0xC000_0001u32 as isize));
        std::thread::sleep(Duration::from_millis(60));
    };
    for _ in 0..position {
        press(VK_DOWN);
    }
    press(VK_RETURN);
    let closed = Instant::now() + Duration::from_secs(2);
    while menuOf(thread).is_some() && Instant::now() < closed {
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("item {position} do menu da bandeja escolhido; menu aberto: {}", menuOf(thread).is_some());
}

fn endSession() {
    let hwnd = trayWindow();
    let q = unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
    let t = Instant::now();
    unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(0))) };
    println!("WM_QUERYENDSESSION -> {}; WM_ENDSESSION tratado em {} ms", q.0, t.elapsed().as_millis());
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("hotkey") => hotkey(),
        Some("tray") => tray(args.get(1).and_then(|s| s.parse().ok()).unwrap_or(2)),
        Some("endsession") => endSession(),
        _ => {
            eprintln!("uso: lancepoke hotkey | tray <posição no menu> | endsession");
            std::process::exit(1);
        }
    }
}
