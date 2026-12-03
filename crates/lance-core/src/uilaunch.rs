use crate::paths;
use anyhow::{Result, anyhow};
use std::path::{Path, PathBuf};

pub const uiExeName: &str = "Lance.exe";

pub fn installedCandidates(exeDir: &Path) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(p) = std::env::var_os("LANCE_UI_EXE").filter(|v| !v.is_empty()) {
        list.push(PathBuf::from(p));
    }
    list.push(exeDir.join(uiExeName));
    list.push(exeDir.join("ui").join(uiExeName));
    if let Some(parent) = exeDir.parent() {
        list.push(parent.join("Lance").join(uiExeName));
    }
    list
}

#[cfg(debug_assertions)]
fn scratchFromProps(repo: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(repo.join("ui").join("Directory.Build.props")).ok()?;
    let start = text.find("<LanceScratch>")? + "<LanceScratch>".len();
    let end = text[start..].find("</LanceScratch>")? + start;
    let value = text[start..end].trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

#[cfg(debug_assertions)]
fn findRepoRoot(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|d| d.join("ui").join("Lance").is_dir() && d.join("crates").is_dir()).map(|d| d.to_path_buf())
}

#[cfg(debug_assertions)]
pub fn devCandidates(exeDir: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for start in [exeDir.to_path_buf(), std::env::current_dir().unwrap_or_default(), manifest] {
        if let Some(r) = findRepoRoot(&start) {
            if !roots.contains(&r) {
                roots.push(r);
            }
        }
    }
    let mut list = Vec::new();
    for repo in &roots {
        list.push(repo.join("dist").join("Lance").join(uiExeName));
        let mut bases = vec![repo.join("ui").join("Lance").join("bin")];
        if let Some(s) = scratchFromProps(repo) {
            bases.insert(0, s.join("bin").join("Lance"));
        }
        for base in bases {
            for config in ["Release", "Debug"] {
                let d = base.join(config).join("net10.0-windows");
                list.push(d.join(uiExeName));
                list.push(d.join("win-x64").join(uiExeName));
                list.push(d.join("win-x64").join("publish").join(uiExeName));
            }
        }
    }
    list
}

pub fn findFirst(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

pub fn findNewest(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().filter_map(|p| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.modified().ok(), p))).max_by_key(|(t, _)| *t).map(|(_, p)| p.clone())
}

pub fn findUi() -> Option<PathBuf> {
    let exeDir = paths::exeDir();
    let found = findFirst(&installedCandidates(&exeDir));
    #[cfg(debug_assertions)]
    let found = found.or_else(|| findNewest(&devCandidates(&exeDir)));
    found
}

pub fn launchUi() -> Result<PathBuf> {
    let exe = findUi().ok_or_else(|| anyhow!("Não encontrei o {uiExeName}"))?;
    let dir = exe.parent().map(|d| d.to_path_buf()).unwrap_or_else(paths::exeDir);
    std::process::Command::new(&exe).current_dir(dir).spawn().map_err(|e| anyhow!("Não foi possível abrir {}: {e}", exe.display()))?;
    log::info!("interface aberta: {}", exe.display());
    Ok(exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searchesListInOrder() {
        let dir = crate::util::testDir("uilaunch");
        let a = dir.join("a").join(uiExeName);
        let b = dir.join("b").join(uiExeName);
        std::fs::create_dir_all(b.parent().unwrap()).unwrap();
        std::fs::write(&b, b"x").unwrap();
        assert_eq!(findFirst(&[a.clone(), b.clone()]), Some(b.clone()));
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&a, b"x").unwrap();
        assert_eq!(findFirst(&[a.clone(), b.clone()]), Some(a.clone()));
        assert_eq!(findNewest(&[b.clone(), a.clone()]), Some(a.clone()));
        assert_eq!(findFirst(&[dir.join("nada.exe")]), None);
        let installed = installedCandidates(&dir);
        assert!(installed.contains(&dir.join(uiExeName)));
        #[cfg(debug_assertions)]
        {
            let dev = devCandidates(&dir);
            assert!(dev.iter().any(|p| p.to_string_lossy().contains("net10.0-windows")), "{dev:?}");
        }
    }
}
