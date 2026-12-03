use std::path::{Path, PathBuf};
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

pub fn updatesDir() -> PathBuf {
    localDir().join("updates")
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

pub fn legacy(base: &Path, old: &str, new: &str) -> PathBuf {
    let o = base.join(old);
    if o.is_dir() { o } else { base.join(new) }
}

pub fn defaultRecordingsDir() -> PathBuf {
    legacy(&defaultClipsDir(), "Gravacoes", "Recordings")
}

pub fn exeDir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

pub fn pipePath(value: Option<&str>) -> String {
    let name = value.map(str::trim).filter(|p| !p.is_empty()).unwrap_or(lance_ipc::pipeName);
    if name.to_ascii_lowercase().starts_with(r"\\.\pipe\") { name.to_string() } else { format!(r"\\.\pipe\{name}") }
}

pub fn activePipe() -> String {
    pipePath(std::env::var("LANCE_PIPE").ok().as_deref())
}

pub fn pipeTag(pipe: &str) -> String {
    pipe.rsplit('\\').next().unwrap_or(pipe).chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

pub fn perPipe(base: &str, pipe: &str) -> String {
    if pipe.eq_ignore_ascii_case(lance_ipc::pipeName) { base.to_string() } else { format!("{base}-{}", pipeTag(pipe)) }
}
