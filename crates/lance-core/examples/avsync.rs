use lance_ipc::time::nowHns;
use parking_lot::Mutex;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{CreateSolidBrush, EnumDisplayMonitors, FillRect, GetDC, GetMonitorInfoW, HBRUSH, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW, ReleaseDC};
use windows::Win32::Media::Audio::{AUDCLNT_SHAREMODE_SHARED, IAudioClient, IAudioClock, IAudioRenderClient, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GA_ROOT, GetAncestor, MSG, PM_REMOVE, PeekMessageW, RegisterClassExW, SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR};

struct Args {
    monitor: String,
    seconds: f64,
    period: f64,
    warmup: f64,
    flashMs: f64,
    beepMs: f64,
    amplitude: f32,
    out: String,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

fn parseArgs() -> Args {
    let mut a = Args { monitor: String::new(), seconds: 20.0, period: 2.0, warmup: 3.0, flashMs: 2000.0 / 60.0, beepMs: 100.0, amplitude: 0.2, out: "avsync.jsonl".into(), left: 40, top: 40, width: 320, height: 240 };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i + 1 < v.len() {
        let x = v[i + 1].clone();
        match v[i].as_str() {
            "--monitor" => a.monitor = x,
            "--seconds" => a.seconds = x.parse().unwrap(),
            "--period" => a.period = x.parse().unwrap(),
            "--warmup" => a.warmup = x.parse().unwrap(),
            "--flash-ms" => a.flashMs = x.parse().unwrap(),
            "--beep-ms" => a.beepMs = x.parse().unwrap(),
            "--amplitude" => a.amplitude = x.parse().unwrap(),
            "--out" => a.out = x,
            "--left" => a.left = x.parse().unwrap(),
            "--top" => a.top = x.parse().unwrap(),
            "--width" => a.width = x.parse().unwrap(),
            "--height" => a.height = x.parse().unwrap(),
            other => panic!("argumento desconhecido {other}"),
        }
        i += 2;
    }
    a
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn collect(h: HMONITOR, _dc: HDC, _r: *mut RECT, data: LPARAM) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<(String, RECT)>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(h, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) }.as_bool() {
        let n = info.szDevice.iter().position(|&c| c == 0).unwrap_or(32);
        list.push((String::from_utf16_lossy(&info.szDevice[..n]), info.monitorInfo.rcMonitor));
    }
    BOOL(1)
}

fn monitorRect(id: &str) -> RECT {
    let mut list: Vec<(String, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&mut list as *mut _ as isize));
    }
    list.iter().find(|(n, _)| n.eq_ignore_ascii_case(id)).map(|(_, r)| *r).unwrap_or_else(|| panic!("monitor {id} não encontrado em {:?}", list.iter().map(|l| &l.0).collect::<Vec<_>>()))
}

unsafe extern "system" fn windowProc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn pump() {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[derive(Default)]
struct Beep {
    startFrame: Option<i64>,
    late: bool,
    hns: Option<i64>,
}

fn audio(targets: Vec<i64>, beepMs: f64, amplitude: f32, stop: Arc<AtomicBool>, beeps: Arc<Mutex<Vec<Beep>>>, ready: Arc<AtomicBool>) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let fmt = client.GetMixFormat()?;
        let rate = (*fmt).nSamplesPerSec as i64;
        let channels = (*fmt).nChannels as usize;
        let bits = (*fmt).wBitsPerSample;
        if bits != 32 {
            panic!("formato de mixagem com {bits} bits; esperado float 32");
        }
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, fmt, None)?;
        let size = client.GetBufferSize()? as i64;
        let render: IAudioRenderClient = client.GetService()?;
        let clock: IAudioClock = client.GetService()?;
        let freq = clock.GetFrequency()? as f64;
        let beepFrames = (beepMs * rate as f64 / 1000.0) as i64;
        let lead = rate * 30 / 1000;
        let mut written = 0i64;
        eprintln!("áudio: {rate} Hz, {channels} canais, buffer {size} quadros");
        client.Start()?;
        ready.store(true, Ordering::Release);
        while !stop.load(Ordering::Acquire) {
            let mut pos = 0u64;
            let mut qpc = 0u64;
            clock.GetPosition(&mut pos, Some(&mut qpc))?;
            let played = pos as f64 * rate as f64 / freq;
            {
                let mut b = beeps.lock();
                for (k, t) in targets.iter().enumerate() {
                    if b[k].startFrame.is_none() && *t - nowHns() < 2_000_000 {
                        let f = (played + (*t - qpc as i64) as f64 * rate as f64 / 1e7).round() as i64;
                        b[k].late = f < written;
                        b[k].startFrame = Some(f.max(written));
                    }
                    if let Some(f) = b[k].startFrame {
                        if b[k].hns.is_none() && played >= f as f64 {
                            b[k].hns = Some(qpc as i64 + ((f as f64 - played) * 1e7 / rate as f64).round() as i64);
                        }
                    }
                }
            }
            let padding = client.GetCurrentPadding()? as i64;
            let want = (lead - padding).min(size - padding);
            if want > 0 {
                let p = render.GetBuffer(want as u32)? as *mut f32;
                let buf = std::slice::from_raw_parts_mut(p, want as usize * channels);
                let starts: Vec<i64> = beeps.lock().iter().filter_map(|b| b.startFrame).collect();
                for i in 0..want {
                    let f = written + i;
                    let on = starts.iter().find(|s| f >= **s && f < **s + beepFrames);
                    let v = on.map(|s| amplitude * ((f - s) as f32 * std::f32::consts::TAU * 1000.0 / rate as f32).sin()).unwrap_or(0.0);
                    for c in 0..channels {
                        buf[i as usize * channels + c] = v;
                    }
                }
                render.ReleaseBuffer(want as u32, 0)?;
                written += want;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        let _ = client.Stop();
    }
    Ok(())
}

fn main() {
    let a = parseArgs();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let rect = if a.monitor.is_empty() { RECT { left: 0, top: 0, right: 0, bottom: 0 } } else { monitorRect(&a.monitor) };
    let count = ((a.seconds - a.warmup) / a.period).floor().max(1.0) as usize;
    let periodHns = (a.period * 1e7) as i64;
    let flashHns = (a.flashMs * 1e4) as i64;
    let stop = Arc::new(AtomicBool::new(false));
    let ready = Arc::new(AtomicBool::new(false));
    let beeps = Arc::new(Mutex::new((0..count).map(|_| Beep::default()).collect::<Vec<_>>()));
    let class = wide("LanceAvSyncWindow");
    let hwnd = unsafe {
        let instance = GetModuleHandleW(None).unwrap();
        let black = CreateSolidBrush(COLORREF(0));
        let wc = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(windowProc), hInstance: instance.into(), lpszClassName: PCWSTR(class.as_ptr()), hbrBackground: black, ..Default::default() };
        RegisterClassExW(&wc);
        let title = wide("Lance A/V sync");
        let style = WINDOW_EX_STYLE(WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0);
        let h = CreateWindowExW(style, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), WS_POPUP, rect.left + a.left, rect.top + a.top, a.width, a.height, None, None, Some(instance.into()), None).unwrap();
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        h
    };
    let fill = |brush: HBRUSH| unsafe {
        let dc = GetDC(Some(hwnd));
        let r = RECT { left: 0, top: 0, right: a.width, bottom: a.height };
        FillRect(dc, &r, brush);
        ReleaseDC(Some(hwnd), dc);
    };
    let white = unsafe { CreateSolidBrush(COLORREF(0x00FF_FFFF)) };
    let black = unsafe { CreateSolidBrush(COLORREF(0)) };
    fill(black);
    let warmupHns = (a.warmup * 1e7) as i64;
    let start = nowHns() + warmupHns;
    let targets: Vec<i64> = (0..count).map(|k| start + k as i64 * periodHns).collect();
    let audioThread = {
        let (t, s, b, r) = (targets.clone(), stop.clone(), beeps.clone(), ready.clone());
        let (beepMs, amplitude) = (a.beepMs, a.amplitude);
        std::thread::spawn(move || {
            if let Err(e) = audio(t, beepMs, amplitude, s, b, r.clone()) {
                eprintln!("áudio falhou: {e}");
                r.store(true, Ordering::Release);
            }
        })
    };
    let mut flashes: Vec<Option<(i64, i64)>> = vec![None; count];
    let mut visible = vec![false; count];
    let center = POINT { x: rect.left + a.left + a.width / 2, y: rect.top + a.top + a.height / 2 };
    let onTop = || unsafe { GetAncestor(WindowFromPoint(center), GA_ROOT) == hwnd };
    let mut k = 0usize;
    let mut whiteUntil: Option<i64> = None;
    let end = targets[count - 1] + 10_000_000;
    while nowHns() < end {
        pump();
        let now = nowHns();
        if let Some(u) = whiteUntil {
            if now >= u {
                fill(black);
                let off = nowHns();
                if let Some(f) = flashes[k - 1].as_mut() {
                    f.1 = off;
                }
                visible[k - 1] &= onTop();
                whiteUntil = None;
            }
        } else if k < count && now >= targets[k] {
            visible[k] = onTop();
            let on = nowHns();
            fill(white);
            flashes[k] = Some((on, 0));
            whiteUntil = Some(on + flashHns);
            k += 1;
        }
        unsafe {
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
    stop.store(true, Ordering::Release);
    let _ = audioThread.join();
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    let b = beeps.lock();
    let mut out = std::fs::File::create(&a.out).unwrap();
    for i in 0..count {
        let (on, off) = flashes[i].unwrap_or((0, 0));
        let line = serde_json::json!({ "k": i, "targetHns": targets[i], "flashHns": on, "flashOffHns": off, "beepHns": b[i].hns, "beepLate": b[i].late, "visible": visible[i] });
        writeln!(out, "{line}").unwrap();
    }
    eprintln!("{count} flashes gravados em {}", a.out);
}
