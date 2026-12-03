use lance_core::tray::windowClass;
use lance_core::util::wide;
use std::time::Instant;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, SendMessageW, WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION};

#[test]
#[ignore]
fn endSessionOnRunningCore() {
    let class = wide(windowClass);
    let hwnd = unsafe { FindWindowW(class.pcwstr(), None) }.expect("lance-core não está rodando");
    let q = unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
    assert_eq!(q.0, 1);
    let t = Instant::now();
    unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(0))) };
    eprintln!("WM_ENDSESSION tratado em {} ms", t.elapsed().as_millis());
    unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
}
