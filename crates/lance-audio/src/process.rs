use crate::com::OwnedHandle;
use std::collections::HashMap;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_core::{w, PCWSTR, PWSTR};

#[derive(Clone, Debug, Default)]
pub struct ProcInfo {
    pub exePath: String,
    pub exeName: String,
    pub exeLower: String,
    pub created: u64,
}

pub fn procInfo(pid: u32) -> Option<ProcInfo> {
    unsafe {
        let handle = OwnedHandle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let path = if QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut size).is_ok() {
            String::from_utf16_lossy(&buf[..size as usize])
        } else {
            String::new()
        };
        let mut c = FILETIME::default();
        let mut e = FILETIME::default();
        let mut k = FILETIME::default();
        let mut u = FILETIME::default();
        let created = if GetProcessTimes(handle.0, &mut c, &mut e, &mut k, &mut u).is_ok() { ((c.dwHighDateTime as u64) << 32) | c.dwLowDateTime as u64 } else { 0 };
        let exeName = path.rsplit(['\\', '/']).next().unwrap_or("").to_string();
        Some(ProcInfo { exeLower: exeName.to_lowercase(), exeName, exePath: path, created })
    }
}

pub fn parentMap() -> HashMap<u32, u32> {
    let mut map = HashMap::with_capacity(512);
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return map };
        let snap = OwnedHandle(snap);
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap.0, &mut entry).is_ok() {
            loop {
                map.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                if Process32NextW(snap.0, &mut entry).is_err() {
                    break;
                }
            }
        }
    }
    map
}

pub fn ancestors(pid: u32, parents: &HashMap<u32, u32>) -> impl Iterator<Item = u32> + '_ {
    let mut current = pid;
    let mut depth = 0;
    std::iter::from_fn(move || {
        if depth >= 64 {
            return None;
        }
        depth += 1;
        let parent = *parents.get(&current)?;
        if parent == 0 || parent == current || parent == pid {
            return None;
        }
        current = parent;
        Some(parent)
    })
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn queryString(block: &[u8], key: &str) -> Option<String> {
    unsafe {
        let k = wide(key);
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(block.as_ptr() as *const _, PCWSTR(k.as_ptr()), &mut ptr, &mut len).as_bool() || ptr.is_null() || len == 0 {
            return None;
        }
        let s = std::slice::from_raw_parts(ptr as *const u16, len as usize);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        let text = String::from_utf16_lossy(&s[..end]).trim().to_string();
        if text.is_empty() { None } else { Some(text) }
    }
}

pub fn fileDescription(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    unsafe {
        let p = wide(path);
        let size = GetFileVersionInfoSizeW(PCWSTR(p.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(p.as_ptr()), None, size, block.as_mut_ptr() as *mut _).ok()?;
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        let mut keys = Vec::new();
        if VerQueryValueW(block.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool() && !ptr.is_null() {
            let pairs = std::slice::from_raw_parts(ptr as *const u16, len as usize / 2);
            for pair in pairs.chunks_exact(2) {
                keys.push(format!("{:04x}{:04x}", pair[0], pair[1]));
            }
        }
        keys.extend(["041604b0", "040904b0", "040904e4", "000004b0"].iter().map(|s| s.to_string()));
        keys.iter().find_map(|k| queryString(&block, &format!("\\StringFileInfo\\{k}\\FileDescription")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ownProcessInfo() {
        let info = procInfo(std::process::id()).unwrap();
        assert!(info.exeLower.ends_with(".exe"));
        assert!(info.created > 0);
        let parents = parentMap();
        assert!(parents.contains_key(&std::process::id()));
        assert!(ancestors(std::process::id(), &parents).count() >= 1);
    }

    #[test]
    fn describesSystemExe() {
        let d = fileDescription(r"C:\Windows\explorer.exe");
        assert!(d.is_some());
    }
}
