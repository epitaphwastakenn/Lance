use std::path::PathBuf;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_RoamingAppData, FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
use windows::core::GUID;

fn knownFolder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let text = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        text.filter(|t| !t.is_empty()).map(PathBuf::from)
    }
}

fn envPath(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn homeOverride() -> Option<PathBuf> {
    envPath("LANCE_HOME")
}

pub fn roamingDir() -> PathBuf {
    if let Some(h) = homeOverride() {
        return h.join("Roaming");
    }
    envPath("APPDATA").or_else(|| knownFolder(&FOLDERID_RoamingAppData)).unwrap_or_else(|| PathBuf::from(".")).join("Lance")
}

pub fn localDir() -> PathBuf {
    if let Some(h) = homeOverride() {
        return h.join("Local");
    }
    envPath("LOCALAPPDATA").or_else(|| knownFolder(&FOLDERID_LocalAppData)).unwrap_or_else(|| PathBuf::from(".")).join("Lance")
}

pub fn configPath() -> PathBuf {
    roamingDir().join("config.json")
}

pub fn logsDir() -> PathBuf {
    localDir().join("logs")
}

pub fn defaultBufferDir() -> PathBuf {
    localDir().join("buffer")
}

pub fn videosDir() -> PathBuf {
    if let Some(h) = homeOverride() {
        return h.join("Videos");
    }
    knownFolder(&FOLDERID_Videos).or_else(|| envPath("USERPROFILE").map(|p| p.join("Videos"))).unwrap_or_else(|| PathBuf::from("."))
}

pub fn defaultClipsDir() -> PathBuf {
    videosDir().join("Lance")
}

pub fn defaultRecordingsDir() -> PathBuf {
    defaultClipsDir().join("Gravacoes")
}

pub fn exeDir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}
