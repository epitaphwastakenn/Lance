use crate::util::localTime;
use log::{Level, LevelFilter, Log, Metadata, Record};
use parking_lot::Mutex;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const maxLogBytes: u64 = 2 * 1024 * 1024;

struct FileState {
    file: Option<File>,
    size: u64,
}

pub struct FileLogger {
    path: PathBuf,
    rotated: PathBuf,
    maxBytes: u64,
    level: LevelFilter,
    echo: bool,
    state: Mutex<FileState>,
}

impl FileLogger {
    pub fn new(path: &Path, maxBytes: u64, level: LevelFilter, echo: bool) -> Self {
        let rotated = rotatedPath(path);
        let (file, size) = openAppend(path);
        Self { path: path.to_path_buf(), rotated, maxBytes, level, echo, state: Mutex::new(FileState { file, size }) }
    }

    pub fn writeLine(&self, line: &str) {
        let mut s = self.state.lock();
        if s.size + line.len() as u64 > self.maxBytes && s.size > 0 {
            s.file = None;
            let _ = std::fs::remove_file(&self.rotated);
            let _ = std::fs::rename(&self.path, &self.rotated);
            let (file, size) = openAppend(&self.path);
            s.file = file;
            s.size = size;
        }
        if let Some(f) = s.file.as_mut() {
            if f.write_all(line.as_bytes()).is_ok() {
                s.size += line.len() as u64;
            }
        }
        if self.echo {
            eprint!("{line}");
        }
    }
}

fn rotatedPath(path: &Path) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "log".into());
    let ext = path.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "log".into());
    path.with_file_name(format!("{stem}.1.{ext}"))
}

fn openAppend(path: &Path) -> (Option<File>, u64) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(f) => {
            let size = f.metadata().map(|m| m.len()).unwrap_or(0);
            (Some(f), size)
        }
        Err(_) => (None, 0),
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            Level::Error => "ERROR",
            Level::Warn => "WARN ",
            Level::Info => "INFO ",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
        let target = record.target().strip_prefix("lance_core::").unwrap_or(record.target());
        let line = format!("{} {} [{}] {}\n", localTime().logStamp(), level, target, record.args());
        self.writeLine(&line);
    }

    fn flush(&self) {
        if let Some(f) = self.state.lock().file.as_mut() {
            let _ = f.flush();
        }
    }
}

pub fn init(path: &Path) {
    let echo = cfg!(debug_assertions);
    let logger: &'static FileLogger = Box::leak(Box::new(FileLogger::new(path, maxLogBytes, LevelFilter::Info, echo)));
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    installPanicHook();
}

pub fn installPanicHook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("?");
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let message = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "?".into());
        log::error!("panic na thread '{name}' em {location}: {message}");
        log::logger().flush();
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotatesAtLimit() {
        let dir = crate::util::testDir("log");
        let path = dir.join("core.log");
        let logger = FileLogger::new(&path, 1000, LevelFilter::Info, false);
        let line = format!("{}\n", "x".repeat(99));
        for _ in 0..25 {
            logger.writeLine(&line);
        }
        let main = std::fs::metadata(&path).unwrap().len();
        let old = std::fs::metadata(dir.join("core.1.log")).unwrap().len();
        assert!(main <= 1000 && old <= 1000);
        assert_eq!(main % 100, 0);
        assert_eq!(old, 1000);
        let entries = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(entries, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
