//! A log file next to the preferences: release builds on Windows have no console to print to.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::prefs::PrefsStore;

const MAX_BYTES: u64 = 1024 * 1024;

struct FileLogger {
    file: Option<Mutex<File>>,
}

pub fn log_path() -> Option<PathBuf> {
    PrefsStore::default_path().map(|path| path.with_file_name("oxeye.log"))
}

/// Opens the log for appending, first moving a large one to `oxeye.old.log`.
fn open(path: &Path) -> io::Result<File> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        fs::rename(path, path.with_extension("old.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

/// Sends `log` records and panics to stderr and the log file. Call once, at startup.
pub fn init(version: &str) {
    let file = log_path().and_then(|path| open(&path).ok()).map(Mutex::new);
    if log::set_boxed_logger(Box::new(FileLogger { file })).is_err() {
        return;
    }
    log::set_max_level(LevelFilter::Info);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        default_hook(info);
    }));
    log::info!("oxeye {version} on {} {}", std::env::consts::OS, std::env::consts::ARCH);
}

/// `HH:MM:SS` in UTC.
fn clock(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02}Z", secs / 3600 % 24, secs / 60 % 60, secs % 60)
}

impl Log for FileLogger {
    /// Dependencies (the GPU stack above all) only get through with errors.
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.target().starts_with("oxeye") || metadata.level() == Level::Error
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{} {:5} {}\n", clock(SystemTime::now()), record.level(), record.args());
        let _ = io::stderr().write_all(line.as_bytes());
        if let Some(file) = &self.file {
            let _ = file.lock().unwrap_or_else(PoisonError::into_inner).write_all(line.as_bytes());
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_log_is_rotated() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("oxeye.log");
        open(&path).unwrap().write_all(b"first\n").unwrap();
        open(&path).unwrap().write_all(b"second\n").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first\nsecond\n");
        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        open(&path).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().len(), 0);
        assert!(dir.path().join("sub").join("oxeye.old.log").exists());
    }

    #[test]
    fn the_clock_is_utc() {
        assert_eq!(clock(UNIX_EPOCH + std::time::Duration::from_secs(86_400 + 3_661)), "01:01:01Z");
    }
}
