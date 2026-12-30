//! Clipboard changes on Wayland through `wl-paste --watch`.
//!
//! A Wayland client can only read the clipboard while one of its windows has focus, which Minecraft always has
//! instead of oxeye. `wl-paste` uses the data-control protocol, which compositors allow without focus, and its
//! `--watch` mode runs a command with the new contents on every change. The command here prints the contents followed
//! by a NUL byte, so that this side can tell the entries apart. If `wl-paste` is missing or stops, the plain
//! clipboard source takes over.

use std::io::{self, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::watcher::ClipboardTextSource;

/// Whether the session is a Wayland one, from the environment.
pub fn is_wayland_session(wayland_display: Option<&str>, session_type: Option<&str>) -> bool {
    wayland_display.is_some_and(|d| !d.is_empty()) || session_type.is_some_and(|t| t.eq_ignore_ascii_case("wayland"))
}

/// The latest clipboard text reported by a child process that prints NUL-terminated entries.
pub struct WlPasteSource {
    latest: Arc<Mutex<Option<String>>>,
    alive: Arc<AtomicBool>,
    child: Child,
}

impl WlPasteSource {
    /// `wl-paste --type text --watch sh -c 'cat; printf "\0"'`.
    pub fn watch_clipboard() -> io::Result<Self> {
        let mut command = Command::new("wl-paste");
        command.args(["--type", "text", "--watch", "sh", "-c", "cat; printf '\\0'"]);
        Self::spawn(command)
    }

    /// Starts `command` and collects the NUL-terminated entries on its standard output.
    pub fn spawn(mut command: Command) -> io::Result<Self> {
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let latest = Arc::new(Mutex::new(None));
        let alive = Arc::new(AtomicBool::new(true));
        {
            let (latest, alive) = (latest.clone(), alive.clone());
            thread::Builder::new().name("wl-paste-reader".into()).spawn(move || {
                let mut pending = Vec::new();
                let mut buffer = [0u8; 4096];
                while let Ok(read) = stdout.read(&mut buffer) {
                    if read == 0 {
                        break;
                    }
                    pending.extend_from_slice(&buffer[..read]);
                    while let Some(end) = pending.iter().position(|b| *b == 0) {
                        let entry: Vec<u8> = pending.drain(..=end).take(end).collect();
                        *latest.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
                            Some(String::from_utf8_lossy(&entry).into_owned());
                    }
                }
                alive.store(false, Ordering::SeqCst);
            })?;
        }
        Ok(Self { latest, alive, child })
    }

    /// Whether the child still runs (or has output that was not read yet).
    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }
}

impl ClipboardTextSource for WlPasteSource {
    fn get_text(&mut self) -> Option<String> {
        self.latest.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }
}

impl Drop for WlPasteSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `wl-paste` on a Wayland session, falling back to `fallback` when it is not there or stops.
pub struct WaylandOrPlain<F> {
    wl_paste: Option<WlPasteSource>,
    fallback: F,
}

impl<F: ClipboardTextSource> WaylandOrPlain<F> {
    pub fn new(wl_paste: Option<WlPasteSource>, fallback: F) -> Self {
        Self { wl_paste, fallback }
    }
}

impl<F: ClipboardTextSource> ClipboardTextSource for WaylandOrPlain<F> {
    fn get_text(&mut self) -> Option<String> {
        if let Some(source) = &mut self.wl_paste {
            let text = source.get_text();
            if source.is_alive() || text.is_some() {
                return text;
            }
            self.wl_paste = None;
        }
        self.fallback.get_text()
    }

    fn text_version(&mut self) -> Option<u64> {
        if self.wl_paste.is_some() {
            return None;
        }
        self.fallback.text_version()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    fn wait_for_text(source: &mut impl ClipboardTextSource, expected: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if source.get_text().as_deref() == Some(expected) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("never saw {expected:?}, last {:?}", source.get_text());
    }

    #[test]
    fn nul_terminated_entries_become_the_latest_text() {
        let script = r"printf 'first\0/execute in minecraft:overworld run tp @s 1 2 3 4 5\0partial'";
        let mut source = WlPasteSource::spawn(shell(script)).unwrap();
        wait_for_text(&mut source, "/execute in minecraft:overworld run tp @s 1 2 3 4 5");
    }

    #[test]
    fn multi_line_entries_stay_whole() {
        let mut source = WlPasteSource::spawn(shell(r"printf 'a\nb\0'")).unwrap();
        wait_for_text(&mut source, "a\nb");
    }

    struct Plain(Option<String>);
    impl ClipboardTextSource for Plain {
        fn get_text(&mut self) -> Option<String> {
            self.0.clone()
        }
    }

    #[test]
    fn a_stopped_child_hands_over_to_the_plain_clipboard() {
        let source = WlPasteSource::spawn(shell("exit 0")).unwrap();
        let mut combined = WaylandOrPlain::new(Some(source), Plain(Some("plain".into())));
        wait_for_text(&mut combined, "plain");
    }

    #[test]
    fn a_missing_program_is_an_error_and_the_plain_clipboard_is_used() {
        assert!(WlPasteSource::spawn(Command::new("/nonexistent/wl-paste-oxeye")).is_err());
        let mut combined = WaylandOrPlain::new(None, Plain(Some("plain".into())));
        assert_eq!(combined.get_text().as_deref(), Some("plain"));
    }

    #[test]
    fn session_detection() {
        assert!(is_wayland_session(Some("wayland-0"), None));
        assert!(is_wayland_session(None, Some("Wayland")));
        assert!(!is_wayland_session(Some(""), Some("x11")));
        assert!(!is_wayland_session(None, None));
    }
}
