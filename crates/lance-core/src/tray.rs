use crate::i18n::{Lang, Msg};
use crate::updater::Ver;
use crate::util::{copyToWide, wide};
use anyhow::{Result, anyhow};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA,
    GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HICON, ICONINFO, MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW,
    SM_CXSMICON, SetForegroundWindow, SetMenuDefaultItem, SetWindowLongPtrW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, TranslateMessage, WM_APP,
    WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_ENDSESSION, WM_LBUTTONDBLCLK, WM_NCDESTROY, WM_NULL, WM_QUERYENDSESSION, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

pub const windowClass: &str = "LanceCoreTrayWindow";
pub const wmTrayCallback: u32 = WM_APP + 10;
pub const wmOpenUi: u32 = WM_APP + 11;
pub const wmQuit: u32 = WM_APP + 12;
pub const wmRefresh: u32 = WM_APP + 13;
const trayId: u32 = 1;
pub const clipNowSeconds: u32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    OpenUi,
    ClipNow,
    ToggleRecording,
    ToggleVoice,
    ToggleBuffer,
    InstallUpdate,
    Exit,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrayMenuState {
    pub recording: bool,
    pub voiceEnabled: bool,
    pub bufferEnabled: bool,
    pub lang: Lang,
    pub update: Option<Ver>,
    pub updateBlocked: bool,
}

pub trait TrayHandler: Send + Sync {
    fn menuState(&self) -> TrayMenuState;
    fn command(&self, command: TrayCommand);
    fn endSession(&self);
}

pub struct MenuItem {
    pub id: usize,
    pub text: String,
    pub command: Option<TrayCommand>,
    pub enabled: bool,
}

pub fn menuItems(state: TrayMenuState) -> Vec<MenuItem> {
    let item = |id: usize, code: &'static str, c: TrayCommand| MenuItem { id, text: Msg::new(code).text(state.lang), command: Some(c), enabled: true };
    let separator = |id: usize| MenuItem { id, text: String::new(), command: None, enabled: true };
    let mut items = vec![
        item(1, "tray.open", TrayCommand::OpenUi),
        item(2, "tray.clipNow", TrayCommand::ClipNow),
        separator(100),
        item(3, if state.recording { "tray.stopRecording" } else { "tray.startRecording" }, TrayCommand::ToggleRecording),
        item(4, if state.voiceEnabled { "tray.voiceOn" } else { "tray.voiceOff" }, TrayCommand::ToggleVoice),
        item(5, if state.bufferEnabled { "tray.pauseBuffer" } else { "tray.resumeBuffer" }, TrayCommand::ToggleBuffer),
    ];
    if let Some(v) = state.update {
        items.push(MenuItem { id: 7, text: Msg::new("tray.update").arg(v).text(state.lang), command: Some(TrayCommand::InstallUpdate), enabled: !state.updateBlocked });
    }
    items.push(separator(101));
    items.push(item(6, "tray.exit", TrayCommand::Exit));
    items
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn roundedRectDistance(x: f32, y: f32, half: f32, radius: f32) -> f32 {
    let qx = (x - 0.5).abs() - (half - radius);
    let qy = (y - 0.5).abs() - (half - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

fn insideTriangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let s = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
    let d1 = s(p, a, b);
    let d2 = s(p, b, c);
    let d3 = s(p, c, a);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

fn glyph(x: f32, y: f32) -> bool {
    let radius = 0.265;
    let thickness = 0.085;
    let dx = x - 0.5;
    let dy = 0.5 - y;
    let r = (dx * dx + dy * dy).sqrt();
    let angle = dy.atan2(dx).to_degrees();
    let angle = if angle < 0.0 { angle + 360.0 } else { angle };
    let onRing = (r - radius).abs() <= thickness / 2.0;
    let inGap = angle > 90.0 && angle < 145.0;
    if onRing && !inGap {
        return true;
    }
    let tipY = 0.5 - radius;
    if insideTriangle((x, y), (0.5 - 0.15, tipY), (0.5 + 0.005, tipY - 0.125), (0.5 + 0.005, tipY + 0.125)) {
        return true;
    }
    insideTriangle((x, y), (0.445, 0.395), (0.445, 0.605), (0.625, 0.5))
}

pub fn iconPixels(size: u32) -> Vec<u32> {
    let n = size.max(8) as usize;
    let samples = 4;
    let mut out = vec![0u32; n * n];
    let pixel = 1.0 / n as f32;
    for py in 0..n {
        for px in 0..n {
            let mut cover = 0.0f32;
            let mut white = 0.0f32;
            for sy in 0..samples {
                for sx in 0..samples {
                    let x = (px as f32 + (sx as f32 + 0.5) / samples as f32) * pixel;
                    let y = (py as f32 + (sy as f32 + 0.5) / samples as f32) * pixel;
                    let d = roundedRectDistance(x, y, 0.47, 0.2);
                    let c = 1.0 - smoothstep(-pixel * 0.25, pixel * 0.25, d);
                    cover += c;
                    if c > 0.0 && glyph(x, y) {
                        white += c;
                    }
                }
            }
            let total = (samples * samples) as f32;
            let alpha = cover / total;
            if alpha <= 0.0 {
                continue;
            }
            let w = (white / cover.max(1e-6)).clamp(0.0, 1.0);
            let t = py as f32 / n as f32;
            let bg = [0x2C as f32 - 18.0 * t, 0x30 as f32 - 18.0 * t, 0x3A as f32 - 20.0 * t];
            let ch = |b: f32| (b + (255.0 - b) * w).round().clamp(0.0, 255.0) as u32;
            let (r, g, b) = (ch(bg[0]), ch(bg[1]), ch(bg[2]));
            let a = (alpha * 255.0).round() as u32;
            out[py * n + px] = (a << 24) | (r << 16) | (g << 8) | b;
        }
    }
    out
}

pub fn createIcon(size: u32) -> Result<HICON> {
    let pixels = iconPixels(size);
    let n = size.max(8) as i32;
    unsafe {
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u32, pixels.len());
        let maskBits = vec![0u8; ((n as usize + 15) / 16 * 2) * n as usize];
        let mask = CreateBitmap(n, n, 1, 1, Some(maskBits.as_ptr() as _));
        let info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(HGDIOBJ(color.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
        Ok(icon?)
    }
}

struct WindowState {
    handler: Arc<dyn TrayHandler>,
    icon: HICON,
    tooltip: Arc<Mutex<String>>,
    taskbarCreated: u32,
    added: bool,
}

#[derive(Clone)]
pub struct TrayHandle {
    hwnd: isize,
    tooltip: Arc<Mutex<String>>,
}

impl TrayHandle {
    pub fn setTooltip(&self, text: &str) {
        {
            let mut t = self.tooltip.lock();
            if *t == text {
                return;
            }
            *t = text.to_string();
        }
        self.post(wmRefresh);
    }

    pub fn post(&self, message: u32) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as _)), message, WPARAM(0), LPARAM(0));
        }
    }

    pub fn requestQuit(&self) {
        self.post(wmQuit);
    }

    pub fn requestOpenUi(&self) {
        self.post(wmOpenUi);
    }
}

pub struct Tray {
    hwnd: HWND,
    tooltip: Arc<Mutex<String>>,
}

fn iconData(hwnd: HWND, icon: HICON, tip: &str) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: trayId, uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP, uCallbackMessage: wmTrayCallback, hIcon: icon, ..Default::default() };
    copyToWide(&mut d.szTip, tip);
    d
}

fn addIcon(hwnd: HWND, state: &mut WindowState) -> bool {
    let tip = state.tooltip.lock().clone();
    let mut d = iconData(hwnd, state.icon, &tip);
    let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &d) }.as_bool();
    if ok {
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let v = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &d) }.as_bool();
        log::info!("Shell_NotifyIcon NIM_ADD ok (versão 4: {v})");
    } else {
        log::warn!("Shell_NotifyIcon NIM_ADD falhou");
    }
    state.added = ok;
    ok
}

fn removeIcon(hwnd: HWND, state: &mut WindowState) {
    if state.added {
        let d = iconData(hwnd, state.icon, "");
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &d);
        }
        state.added = false;
    }
}

fn showMenu(hwnd: HWND, state: &WindowState, x: i32, y: i32) {
    let items = menuItems(state.handler.menuState());
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for it in &items {
            if it.command.is_none() {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            } else {
                let t = wide(&it.text);
                let flags = if it.enabled { MF_STRING } else { MF_STRING | MF_GRAYED };
                let _ = AppendMenuW(menu, flags, it.id, t.pcwstr());
            }
        }
        let _ = SetMenuDefaultItem(menu, 1, 0);
        let _ = SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON).0, x, y, hwnd, None).0 as usize;
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        if let Some(cmd) = items.iter().find(|i| i.id == chosen && i.enabled).and_then(|i| i.command) {
            runCommand(hwnd, state, cmd);
        }
    }
}

fn runCommand(hwnd: HWND, state: &WindowState, cmd: TrayCommand) {
    if cmd == TrayCommand::Exit {
        log::info!("Sair pelo menu da bandeja");
        unsafe {
            let _ = PostMessageW(Some(hwnd), wmQuit, WPARAM(0), LPARAM(0));
        }
        return;
    }
    state.handler.command(cmd);
}

unsafe extern "system" fn windowProc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut WindowState;
    if ptr.is_null() {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    let state = unsafe { &mut *ptr };
    match msg {
        wmTrayCallback => {
            let event = (lparam.0 as u32) & 0xFFFF;
            match event {
                WM_CONTEXTMENU => {
                    let x = (wparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((wparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let mut p = POINT { x, y };
                    if x == 0 && y == 0 {
                        unsafe {
                            let _ = GetCursorPos(&mut p);
                        }
                    }
                    showMenu(hwnd, state, p.x, p.y);
                }
                WM_LBUTTONDBLCLK => runCommand(hwnd, state, TrayCommand::OpenUi),
                e if e == NIN_SELECT + 1 => runCommand(hwnd, state, TrayCommand::OpenUi),
                _ => {}
            }
            LRESULT(0)
        }
        wmOpenUi => {
            state.handler.command(TrayCommand::OpenUi);
            LRESULT(0)
        }
        wmRefresh => {
            if state.added {
                let tip = state.tooltip.lock().clone();
                let d = iconData(hwnd, state.icon, &tip);
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
                }
            }
            LRESULT(0)
        }
        wmQuit | WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wparam.0 != 0 {
                log::info!("Windows encerrando a sessão");
                removeIcon(hwnd, state);
                state.handler.endSession();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            removeIcon(hwnd, state);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        WM_NCDESTROY => {
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let owned = Box::from_raw(ptr);
                let _ = DestroyIcon(owned.icon);
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        m if m == state.taskbarCreated && m != 0 => {
            log::info!("Explorer reiniciado; recolocando o ícone");
            state.added = false;
            addIcon(hwnd, state);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

impl Tray {
    pub fn create(handler: Arc<dyn TrayHandler>, tooltip: &str) -> Result<Self> {
        let className = wide(windowClass);
        let title = wide("Lance");
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(windowProc), hInstance: instance.into(), lpszClassName: className.pcwstr(), ..Default::default() };
            if RegisterClassExW(&wc) == 0 {
                return Err(anyhow!("RegisterClassExW failed: {}", windows::core::Error::from_thread()));
            }
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, className.pcwstr(), title.pcwstr(), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(instance.into()), None)?;
            let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
            let icon = createIcon(size)?;
            let taskbarName = wide("TaskbarCreated");
            let taskbarCreated = RegisterWindowMessageW(taskbarName.pcwstr());
            let tip = Arc::new(Mutex::new(tooltip.to_string()));
            let state = Box::new(WindowState { handler, icon, tooltip: tip.clone(), taskbarCreated, added: false });
            let raw = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw as isize);
            if !addIcon(hwnd, &mut *raw) {
                log::warn!("ícone da bandeja não apareceu; será recolocado quando o Explorer avisar");
            }
            log::info!("bandeja criada (ícone {size}px)");
            Ok(Self { hwnd, tooltip: tip })
        }
    }

    pub fn handle(&self) -> TrayHandle {
        TrayHandle { hwnd: self.hwnd.0 as isize, tooltip: self.tooltip.clone() }
    }

    pub fn isVisible(&self) -> bool {
        let ptr = unsafe { GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) } as *mut WindowState;
        !ptr.is_null() && unsafe { (*ptr).added }
    }

    pub fn runMessageLoop(&self) {
        let mut msg = MSG::default();
        loop {
            let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if r.0 <= 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut WindowState;
            if !ptr.is_null() {
                removeIcon(self.hwnd, &mut *ptr);
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let state = Box::from_raw(ptr);
                let _ = DestroyIcon(state.icon);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

pub fn signalRunningInstance(openUi: bool) -> bool {
    let className = wide(windowClass);
    unsafe {
        match FindWindowW(className.pcwstr(), None) {
            Ok(h) if !h.is_invalid() => {
                if openUi {
                    let _ = PostMessageW(Some(h), wmOpenUi, WPARAM(0), LPARAM(0));
                }
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }

    fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..height {
            raw.push(0);
            raw.extend_from_slice(&rgba[y * width * 4..(y + 1) * width * 4]);
        }
        let mut z = vec![0x78, 0x01];
        for (i, block) in raw.chunks(65535).enumerate() {
            let last = (i + 1) * 65535 >= raw.len();
            z.push(last as u8);
            z.extend_from_slice(&(block.len() as u16).to_le_bytes());
            z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
            z.extend_from_slice(block);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        z.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut chunk = |kind: &[u8], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let mut c = kind.to_vec();
            c.extend_from_slice(data);
            out.extend_from_slice(&c);
            out.extend_from_slice(&crc32(&c).to_be_bytes());
        };
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&(width as u32).to_be_bytes());
        ihdr.extend_from_slice(&(height as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(b"IHDR", &ihdr);
        chunk(b"IDAT", &z);
        chunk(b"IEND", &[]);
        out
    }

    #[test]
    fn iconLooksRight() {
        let px = iconPixels(32);
        assert_eq!(px.len(), 32 * 32);
        assert_eq!(px[0] >> 24, 0);
        let center = px[16 * 32 + 17];
        assert!(center >> 24 == 255 && (center & 0xFF) > 200, "{center:08X}");
        let bg = px[3 * 32 + 3];
        assert!(bg >> 24 > 200 && (bg & 0xFF) < 0x50, "{bg:08X}");
        let dir = crate::util::testDir("tray-icon");
        for size in [16usize, 24, 32, 128] {
            let p = iconPixels(size as u32);
            let mut rgba = Vec::with_capacity(size * size * 4);
            for v in p {
                rgba.extend_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8]);
            }
            std::fs::write(dir.join(format!("icon{size}.png")), png(size, size, &rgba)).unwrap();
        }
        let h = createIcon(32).unwrap();
        unsafe { DestroyIcon(h).unwrap() };
    }

    fn texts(state: TrayMenuState) -> Vec<String> {
        menuItems(state).into_iter().filter(|i| i.command.is_some()).map(|i| i.text).collect()
    }

    #[test]
    fn menuTextFollowsState() {
        let idle = TrayMenuState { recording: false, voiceEnabled: true, bufferEnabled: true, lang: Lang::PtBr, update: None, updateBlocked: false };
        let busy = TrayMenuState { recording: true, voiceEnabled: false, bufferEnabled: false, lang: Lang::PtBr, update: None, updateBlocked: false };
        assert_eq!(texts(idle), vec!["Abrir Lance", "Clipar agora (2 min)", "Iniciar gravação", "Voz: ligada", "Pausar buffer", "Sair"]);
        assert_eq!(texts(busy), vec!["Abrir Lance", "Clipar agora (2 min)", "Parar gravação", "Voz: desligada", "Retomar buffer", "Sair"]);
        assert_eq!(texts(TrayMenuState { lang: Lang::En, ..idle }), vec!["Open Lance", "Clip now (2 min)", "Start recording", "Voice: on", "Pause buffer", "Exit"]);
        assert_eq!(texts(TrayMenuState { lang: Lang::En, ..busy }), vec!["Open Lance", "Clip now (2 min)", "Stop recording", "Voice: off", "Resume buffer", "Exit"]);
        assert_eq!(TrayMenuState::default().lang, Lang::En);
        let ids: Vec<usize> = menuItems(idle).iter().map(|i| i.id).collect();
        assert_eq!(ids, vec![1, 2, 100, 3, 4, 5, 101, 6]);
        let update = TrayMenuState { update: Some(Ver::new(1, 2, 0)), ..idle };
        assert_eq!(texts(update), vec!["Abrir Lance", "Clipar agora (2 min)", "Iniciar gravação", "Voz: ligada", "Pausar buffer", "Atualizar para 1.2.0", "Sair"]);
        assert_eq!(texts(TrayMenuState { lang: Lang::En, ..update }), vec!["Open Lance", "Clip now (2 min)", "Start recording", "Voice: on", "Pause buffer", "Update to 1.2.0", "Exit"]);
        let items = menuItems(update);
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![1, 2, 100, 3, 4, 5, 7, 101, 6]);
        let item = items.iter().find(|i| i.id == 7).unwrap();
        assert_eq!((item.command, item.enabled), (Some(TrayCommand::InstallUpdate), true));
        let blocked = menuItems(TrayMenuState { updateBlocked: true, ..update });
        assert!(!blocked.iter().find(|i| i.id == 7).unwrap().enabled);
        assert!(blocked.iter().filter(|i| i.id != 7).all(|i| i.enabled));
        assert!(menuItems(TrayMenuState { updateBlocked: true, ..idle }).iter().all(|i| i.id != 7));
    }
}
