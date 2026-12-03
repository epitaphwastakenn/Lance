use windows::Win32::System::Com::CoIncrementMTAUsage;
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

pub fn holdMta() -> bool {
    static held: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *held.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok())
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

fn localOffsetMinutes() -> i64 {
    let (local, utc) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let diff = minutesOf(local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute) - minutesOf(utc.wYear, utc.wMonth, utc.wDay, utc.wHour, utc.wMinute);
    ((diff as f64 / 15.0).round() as i64) * 15
}

fn offsetText(offset: i64) -> String {
    let sign = if offset < 0 { '-' } else { '+' };
    let abs = offset.abs();
    format!("{sign}{:02}:{:02}", abs / 60, abs % 60)
}

pub fn isoNow() -> String {
    let local = unsafe { GetLocalTime() };
    let offset = localOffsetMinutes();
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute, local.wSecond, offsetText(offset))
}

fn civilFromDays(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if month <= 2 { 1 } else { 0 }, month, day)
}

pub fn isoAt(unix: u64, offsetMinutes: i64) -> String {
    let t = unix as i64 + offsetMinutes * 60;
    let (y, m, d) = civilFromDays(t.div_euclid(86_400));
    let s = t.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}{}", s / 3600, (s / 60) % 60, s % 60, offsetText(offsetMinutes))
}

pub fn isoLocal(unix: u64) -> String {
    isoAt(unix, localOffsetMinutes())
}

pub fn nowUnix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isoTimesFromUnix() {
        assert_eq!(isoAt(0, 0), "1970-01-01T00:00:00+00:00");
        assert_eq!(isoAt(1_765_360_000, 0), "2025-12-10T09:46:40+00:00");
        assert_eq!(isoAt(1_765_360_000, -180), "2025-12-10T06:46:40-03:00");
        assert_eq!(isoAt(951_782_400, 330), "2000-02-29T05:30:00+05:30");
        assert_eq!(daysFromCivil(2000, 2, 29), 11_016);
        assert_eq!(civilFromDays(11_016), (2000, 2, 29));
        assert!(isoLocal(nowUnix()).len() == 25);
    }
}
