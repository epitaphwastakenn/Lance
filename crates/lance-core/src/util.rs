use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, GetProcessHandleCount, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;
use windows::core::PCWSTR;

pub struct WideString(Vec<u16>);

impl WideString {
    pub fn new(text: &str) -> Self {
        Self(text.encode_utf16().chain(std::iter::once(0)).collect())
    }

    pub fn fromOs(text: &std::ffi::OsStr) -> Self {
        use std::os::windows::ffi::OsStrExt;
        Self(text.encode_wide().chain(std::iter::once(0)).collect())
    }

    pub fn pcwstr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }
}

pub fn wide(text: &str) -> WideString {
    WideString::new(text)
}

pub fn fromWide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn copyToWide(target: &mut [u16], text: &str) {
    let mut i = 0;
    for unit in text.encode_utf16() {
        if i + 1 >= target.len() {
            break;
        }
        target[i] = unit;
        i += 1;
    }
    if i < target.len() {
        target[i] = 0;
    }
}

pub fn setThreadBelowNormal() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

pub struct LocalTime { pub year: u16, pub month: u16, pub day: u16, pub hour: u16, pub minute: u16, pub second: u16, pub millis: u16 }

pub fn localTime() -> LocalTime {
    let t = unsafe { GetLocalTime() };
    LocalTime { year: t.wYear, month: t.wMonth, day: t.wDay, hour: t.wHour, minute: t.wMinute, second: t.wSecond, millis: t.wMilliseconds }
}

impl LocalTime {
    pub fn logStamp(&self) -> String {
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", self.year, self.month, self.day, self.hour, self.minute, self.second, self.millis)
    }

    pub fn fileStamp(&self) -> String {
        format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", self.year, self.month, self.day, self.hour, self.minute, self.second)
    }
}

fn daysFromCivil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn minutesOf(year: u16, month: u16, day: u16, hour: u16, minute: u16) -> i64 {
    daysFromCivil(year as i64, month as i64, day as i64) * 1440 + hour as i64 * 60 + minute as i64
}

pub fn isoNow() -> String {
    let (local, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let diff = minutesOf(local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute) - minutesOf(utc.wYear, utc.wMonth, utc.wDay, utc.wHour, utc.wMinute);
    let offset = ((diff as f64 / 15.0).round() as i64) * 15;
    let sign = if offset < 0 { '-' } else { '+' };
    let abs = offset.abs();
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{sign}{:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond, abs / 60, abs % 60)
}

pub fn processCycles() -> u64 {
    let mut cycles = 0u64;
    unsafe {
        let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut cycles);
    }
    cycles
}

pub fn tsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

pub fn handleCount() -> u32 {
    let mut n = 0u32;
    unsafe {
        let _ = GetProcessHandleCount(GetCurrentProcess(), &mut n);
    }
    n
}

pub fn testDir(name: &str) -> std::path::PathBuf {
    let base = std::env::var_os("LANCE_TEST_OUT").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}
