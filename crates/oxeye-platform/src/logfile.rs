//! A log file next to the preferences: release builds on Windows have no console to print to.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::prefs::PrefsStore;

const MAX_BYTES: u64 = 1024 * 1024;

/// Lines kept in memory for the debug report, the end of the previous run's log included.
const RECENT_LINES: usize = 600;
const LINES_FROM_LAST_RUN: usize = 150;

static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

struct FileLogger {
    file: Option<Mutex<File>>,
    console: SyncSender<String>,
    repeats: Mutex<Repeats>,
}

/// Writes to `out` on its own thread. A console can block for as long as the user selects text in it, and lines are
/// logged while locks are held, so what doesn't fit in the queue is dropped.
fn spawn_console(mut out: impl Write + Send + 'static) -> SyncSender<String> {
    let (sender, receiver) = mpsc::sync_channel::<String>(256);
    let _ = std::thread::Builder::new().name("log-console".into()).spawn(move || {
        for line in receiver {
            let _ = out.write_all(line.as_bytes());
        }
    });
    sender
}

/// Thins out a message that comes again and again, such as an error in something that runs 40 times a second.
#[derive(Default)]
struct Repeats {
    last: String,
    count: u32,
}

impl Repeats {
    /// The text to write for `message`, if any: the first one, then only the 2nd, 4th, 8th...
    fn filter(&mut self, message: String) -> Option<String> {
        if message != self.last {
            self.last.clone_from(&message);
            self.count = 1;
            return Some(message);
        }
        self.count += 1;
        self.count.is_power_of_two().then(|| format!("{message} (x{})", self.count))
    }
}

fn remember(line: &str) {
    let mut recent = RECENT.lock().unwrap_or_else(PoisonError::into_inner);
    if recent.len() >= RECENT_LINES {
        recent.pop_front();
    }
    recent.push_back(line.to_owned());
}

/// The newest log lines, oldest first.
pub fn recent_lines() -> Vec<String> {
    RECENT.lock().unwrap_or_else(PoisonError::into_inner).iter().cloned().collect()
}

/// Debug mode logs every input as well, not only what went wrong.
pub fn set_debug(debug: bool) {
    log::set_max_level(if debug { LevelFilter::Debug } else { LevelFilter::Info });
}

fn last_lines(path: &Path, count: usize) -> Vec<String> {
    let bytes = fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].iter().map(|line| (*line).to_owned()).collect()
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
    let path = log_path();
    path.iter().flat_map(|path| last_lines(path, LINES_FROM_LAST_RUN)).for_each(|line| remember(&line));
    let file = path.and_then(|path| open(&path).ok()).map(Mutex::new);
    let logger = FileLogger { file, console: spawn_console(io::stderr()), repeats: Mutex::default() };
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return;
    }
    set_debug(false);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("{info}");
        default_hook(info);
    }));
    log::info!("oxeye {version} on {} {}", std::env::consts::OS, std::env::consts::ARCH);
}

/// `YYYY-MM-DD HH:MM:SS.mmm` in UTC.
fn clock(now: SystemTime) -> String {
    let since_epoch = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since_epoch.as_secs();
    let (year, month, day) = civil_date((secs / 86_400) as i64);
    let (hour, minute, second) = (secs / 3600 % 24, secs / 60 % 60, secs % 60);
    let millis = since_epoch.subsec_millis();
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// The Gregorian date of a day counted from 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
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
        let thread = std::thread::current();
        let message = format!("{:5} [{}] {}", record.level(), thread.name().unwrap_or("?"), record.args());
        let message = self.repeats.lock().unwrap_or_else(PoisonError::into_inner).filter(message);
        let Some(message) = message else { return };
        let line = format!("{} {message}\n", clock(SystemTime::now()));
        remember(line.trim_end());
        let _ = self.console.try_send(line.clone());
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
        assert_eq!(clock(UNIX_EPOCH + std::time::Duration::from_secs(86_400 + 3_661)), "1970-01-02 01:01:01.000Z");
        let leap_day = UNIX_EPOCH + std::time::Duration::from_millis(1_709_210_096_789);
        assert_eq!(clock(leap_day), "2024-02-29 12:34:56.789Z");
        let new_year = UNIX_EPOCH + std::time::Duration::from_secs(1_798_761_600);
        assert_eq!(clock(new_year), "2027-01-01 00:00:00.000Z");
    }

    #[test]
    fn a_blocked_console_does_not_block_logging() {
        struct Blocked(mpsc::Receiver<()>);
        impl Write for Blocked {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                let _ = self.0.recv();
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (_unblock, blocked) = mpsc::channel();
        let logger = FileLogger { file: None, console: spawn_console(Blocked(blocked)), repeats: Mutex::default() };
        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            for i in 0..2000 {
                let target = "oxeye";
                logger.log(&Record::builder().target(target).level(Level::Info).args(format_args!("{i}")).build());
            }
            done.send(()).unwrap();
        });
        assert!(finished.recv_timeout(std::time::Duration::from_secs(5)).is_ok());
    }

    #[test]
    fn a_repeated_message_is_thinned_out() {
        let mut repeats = Repeats::default();
        let written = (0..100).filter(|_| repeats.filter("the same".into()).is_some()).count();
        assert_eq!(written, 7);
        assert_eq!(repeats.filter("another".into()).as_deref(), Some("another"));
        assert_eq!(repeats.filter("the same".into()).as_deref(), Some("the same"));
    }

    #[test]
    fn the_end_of_the_last_run_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("oxeye.log");
        assert!(last_lines(&path, 2).is_empty());
        fs::write(&path, "a\nb\nc\n").unwrap();
        assert_eq!(last_lines(&path, 2), ["b", "c"]);
    }
}
