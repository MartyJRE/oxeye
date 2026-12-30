//! Port of `ClipboardReader`: polls the clipboard every 100 ms, forwards changed contents.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use oxeye_core::health::{self, Beat};

use crate::clipboard::{parse_clipboard_with, truncate_clipboard, ClipboardInput, WorldNames};
#[cfg(target_os = "linux")]
use crate::wayland::is_wayland_session;
use crate::wayland::{WaylandOrPlain, WlPasteSource};

pub const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// Time given to the game to update the clipboard after F3+C when the alt clipboard reader is used.
pub const FORCE_READ_SETTLE_TIME: Duration = Duration::from_millis(100);

pub trait ClipboardTextSource {
    /// `None` when the clipboard is unavailable or holds no text.
    fn get_text(&mut self) -> Option<String>;

    /// A number that changes whenever something is copied, for the text last returned, where the system has one.
    fn text_version(&mut self) -> Option<u64> {
        None
    }
}

pub struct ArboardClipboard {
    clipboard: arboard::Clipboard,
    failing: bool,
    last_read: ReadCache,
}

/// What the clipboard held at a change count, so that it is not opened again before the next change.
#[derive(Default)]
struct ReadCache {
    last: Option<(u32, Option<String>)>,
    reads_without_text: u32,
}

impl ReadCache {
    /// On macOS the text can arrive after its change was counted, so finding none is only believed after a few reads.
    const MAX_READS_WITHOUT_TEXT: u32 = 5;

    fn get(&self, count: u32) -> Option<&Option<String>> {
        self.last.as_ref().filter(|(last, _)| *last == count).map(|(_, text)| text)
    }

    fn store(&mut self, count: Option<u32>, text: &Option<String>, failing: bool) {
        self.reads_without_text = if text.is_some() || failing { 0 } else { self.reads_without_text + 1 };
        let believed = text.is_some() || self.reads_without_text >= Self::MAX_READS_WITHOUT_TEXT;
        self.last = count.filter(|_| !failing && believed).map(|count| (count, text.clone()));
        if self.last.is_some() {
            self.reads_without_text = 0;
        }
    }
}

/// Counts clipboard changes without opening the clipboard, which only one program can do at a time: polling that opened
/// it every time could make Minecraft's own F3+C fail.
#[cfg(windows)]
fn change_count() -> Option<u32> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetClipboardSequenceNumber() -> u32;
    }
    // SAFETY: takes no arguments; 0 means no access.
    Some(unsafe { GetClipboardSequenceNumber() }).filter(|n| *n != 0)
}

#[cfg(target_os = "macos")]
fn change_count() -> Option<u32> {
    u32::try_from(objc2_app_kit::NSPasteboard::generalPasteboard().changeCount()).ok()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn change_count() -> Option<u32> {
    None
}

impl ArboardClipboard {
    pub fn new() -> Result<Self, arboard::Error> {
        arboard::Clipboard::new().map(|clipboard| Self { clipboard, failing: false, last_read: ReadCache::default() })
    }
}

impl ClipboardTextSource for ArboardClipboard {
    fn get_text(&mut self) -> Option<String> {
        let count = change_count();
        if let Some(text) = count.and_then(|count| self.last_read.get(count)) {
            return text.clone();
        }
        let result = self.clipboard.get_text();
        let failing = matches!(&result, Err(e) if !matches!(e, arboard::Error::ContentNotAvailable));
        if failing != self.failing {
            match &result {
                Err(e) if failing => log::warn!("The clipboard can't be read: {e}"),
                _ => log::info!("The clipboard can be read again"),
            }
            self.failing = failing;
        }
        let text = result.ok();
        self.last_read.store(count, &text, failing);
        text
    }

    fn text_version(&mut self) -> Option<u64> {
        self.last_read.last.as_ref().map(|(count, _)| u64::from(*count))
    }
}

impl<S: ClipboardTextSource> ClipboardTextSource for Option<S> {
    fn get_text(&mut self) -> Option<String> {
        self.as_mut()?.get_text()
    }

    fn text_version(&mut self) -> Option<u64> {
        self.as_mut()?.text_version()
    }
}

#[cfg(target_os = "linux")]
fn wl_paste_source() -> Option<WlPasteSource> {
    let wayland = is_wayland_session(
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
    );
    if wayland {
        WlPasteSource::watch_clipboard().ok()
    } else {
        None
    }
}

#[cfg(not(target_os = "linux"))]
fn wl_paste_source() -> Option<WlPasteSource> {
    None
}

/// One iteration of the Java polling loop, minus the loop itself.
pub struct ClipboardPoller<S> {
    source: S,
    last_clipboard_string: String,
    last_version: Option<u64>,
    last_delivery: Option<Instant>,
    alt_clipboard_reader: Arc<AtomicBool>,
    force_read_later: Arc<AtomicBool>,
    settle_time: Duration,
    /// Reads left for the last F3+C the alternative reader was told about, in case the game still has the clipboard open.
    forced_reads_left: u32,
}

const FORCED_READS: u32 = 5;
/// The same text copied again counts as a new F3+C only this long after the last one. Clipboard managers rewrite a copy
/// right away, and games write it in several steps.
const REPEAT_GAP: Duration = Duration::from_millis(500);

impl<S: ClipboardTextSource> ClipboardPoller<S> {
    pub fn new(source: S, alt_clipboard_reader: Arc<AtomicBool>, force_read_later: Arc<AtomicBool>) -> Self {
        Self {
            source,
            last_clipboard_string: String::new(),
            last_version: None,
            last_delivery: None,
            alt_clipboard_reader,
            force_read_later,
            settle_time: FORCE_READ_SETTLE_TIME,
            forced_reads_left: 0,
        }
    }

    pub fn with_settle_time(mut self, settle_time: Duration) -> Self {
        self.settle_time = settle_time;
        self
    }

    /// Returns the clipboard text if it differs from the last returned text or was copied again.
    pub fn poll_once(&mut self) -> Option<String> {
        let alt = self.alt_clipboard_reader.load(Ordering::SeqCst);
        let mut read = !alt;
        // Java never clears this flag, which turns the alt reader into a normal poller after the first F3+C.
        if alt && self.force_read_later.swap(false, Ordering::SeqCst) {
            self.forced_reads_left = FORCED_READS;
        }
        if alt && self.forced_reads_left > 0 {
            self.forced_reads_left -= 1;
            read = true;
            thread::sleep(self.settle_time);
        }
        if !read {
            return None;
        }
        let text = self.source.get_text()?;
        self.forced_reads_left = 0;
        let text = truncate_clipboard(&text);
        let version = self.source.text_version();
        // Java ignores a text that equals the last one, so after a reset it misses an F3+C from the same spot.
        let copied_again = version.is_some()
            && version != self.last_version
            && self.last_delivery.is_none_or(|at| at.elapsed() >= REPEAT_GAP);
        self.last_version = version;
        if text == self.last_clipboard_string && (text.is_empty() || !copied_again) {
            return None;
        }
        self.last_delivery = Some(Instant::now());
        self.last_clipboard_string = text.to_owned();
        Some(self.last_clipboard_string.clone())
    }
}

/// How long to wait before opening an unavailable clipboard again.
const REOPEN_INTERVAL: Duration = Duration::from_secs(1);

fn note_clipboard(available: bool) {
    let state = if available { "open" } else { "unavailable" };
    if health::notes().get("clipboard").map(String::as_str) != Some(state) {
        if available {
            log::info!("The clipboard is open");
        } else {
            log::error!("The clipboard is unavailable, F3+C will not work until it can be opened");
        }
        health::note("clipboard", state);
    }
}

/// One poll, and what the new text means. Other programs' texts are never logged, only their length.
fn read_input<S: ClipboardTextSource>(poller: &mut ClipboardPoller<S>, names: WorldNames) -> Option<ClipboardInput> {
    health::beat(Beat::ClipboardPoll);
    let text = poller.poll_once()?;
    health::beat(Beat::ClipboardChange);
    let parsed = parse_clipboard_with(&text, names);
    if parsed.is_some() {
        health::beat(Beat::F3cUnderstood);
        log::debug!("Read from the clipboard: {:?}", text.lines().next());
    } else if text.starts_with("/execute in ") {
        health::beat(Beat::F3cNotUnderstood);
        log::warn!("An F3+C text was not understood: {:?}", text.lines().next());
    } else {
        log::debug!("The clipboard changed to {} characters that are not from F3+C", text.chars().count());
    }
    parsed
}

pub struct ClipboardReader {
    alt_clipboard_reader: Arc<AtomicBool>,
    /// Parse world names like Ninjabrain Bot 1.5.2 ([`WorldNames::Ninjabrain152`]).
    ninjabrain_world_names: Arc<AtomicBool>,
    force_read_later: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ClipboardReader {
    /// Starts the polling thread. `make_source` runs on that thread because some clipboard backends are thread-bound.
    pub fn spawn<S, F>(make_source: F, alt_clipboard_reader: bool) -> (Self, Receiver<ClipboardInput>)
    where
        S: ClipboardTextSource,
        F: FnMut() -> Option<S> + Send + 'static,
    {
        Self::spawn_polling_every(POLL_INTERVAL, make_source, alt_clipboard_reader)
    }

    /// [`spawn`](Self::spawn) with another pace, for tests.
    pub fn spawn_polling_every<S, F>(
        interval: Duration,
        mut make_source: F,
        alt_clipboard_reader: bool,
    ) -> (Self, Receiver<ClipboardInput>)
    where
        S: ClipboardTextSource,
        F: FnMut() -> Option<S> + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let alt = Arc::new(AtomicBool::new(alt_clipboard_reader));
        let force = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let ninjabrain_world_names = Arc::new(AtomicBool::new(false));
        let thread = {
            let (alt, force, stop) = (alt.clone(), force.clone(), stop.clone());
            let ninjabrain = ninjabrain_world_names.clone();
            thread::Builder::new()
                .name("clipboard-reader".into())
                .spawn(move || {
                    let mut poller = None;
                    while !stop.load(Ordering::SeqCst) {
                        if poller.is_none() {
                            let source = health::guarded(&mut make_source).flatten();
                            poller = source.map(|source| ClipboardPoller::new(source, alt.clone(), force.clone()));
                            note_clipboard(poller.is_some());
                        }
                        let Some(poller) = &mut poller else {
                            thread::sleep(REOPEN_INTERVAL);
                            continue;
                        };
                        let names = if ninjabrain.load(Ordering::SeqCst) {
                            WorldNames::Ninjabrain152
                        } else {
                            WorldNames::Custom
                        };
                        if let Some(input) = health::guarded(|| read_input(poller, names)).flatten() {
                            if tx.send(input).is_err() {
                                return;
                            }
                        }
                        thread::sleep(interval);
                    }
                })
                .expect("failed to spawn clipboard thread")
        };
        let reader = Self {
            alt_clipboard_reader: alt,
            ninjabrain_world_names,
            force_read_later: force,
            stop,
            thread: Some(thread),
        };
        (reader, rx)
    }

    /// Spawns a reader on the system clipboard.
    ///
    /// On a Linux Wayland session this follows the clipboard through `wl-paste --watch` (see [`crate::wayland`])
    /// when that is installed, and polls it like everywhere else otherwise.
    pub fn spawn_system(alt_clipboard_reader: bool) -> (Self, Receiver<ClipboardInput>) {
        Self::spawn(
            || {
                let wl_paste = wl_paste_source();
                let plain = ArboardClipboard::new().ok();
                (wl_paste.is_some() || plain.is_some()).then(|| WaylandOrPlain::new(wl_paste, plain))
            },
            alt_clipboard_reader,
        )
    }

    pub fn force_read(&self) {
        self.force_read_later.store(true, Ordering::SeqCst);
    }

    pub fn set_alt_clipboard_reader(&self, enabled: bool) {
        self.alt_clipboard_reader.store(enabled, Ordering::SeqCst);
    }

    /// Shared flag handle, for a keyboard hook that fails after the start.
    pub fn alt_clipboard_reader_flag(&self) -> Arc<AtomicBool> {
        self.alt_clipboard_reader.clone()
    }

    /// Verified-run mode parses world names like Ninjabrain Bot 1.5.2.
    pub fn set_world_names(&self, world_names: WorldNames) {
        self.ninjabrain_world_names.store(world_names == WorldNames::Ninjabrain152, Ordering::SeqCst);
    }

    /// Shared flag handle, for wiring `KeyboardListener` without a reference to the reader.
    pub fn force_read_flag(&self) -> Arc<AtomicBool> {
        self.force_read_later.clone()
    }
}

impl Drop for ClipboardReader {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_arrives_after_its_change_was_counted_is_still_read() {
        let mut cache = ReadCache::default();
        cache.store(Some(7), &None, false);
        assert!(cache.get(7).is_none(), "read again");
        cache.store(Some(7), &Some("late".into()), false);
        assert_eq!(cache.get(7), Some(&Some("late".into())));
        for _ in 0..ReadCache::MAX_READS_WITHOUT_TEXT {
            assert!(cache.get(8).is_none());
            cache.store(Some(8), &None, false);
        }
        assert_eq!(cache.get(8), Some(&None), "an image is not opened forever");
        cache.store(Some(9), &None, true);
        assert!(cache.get(9).is_none(), "a busy clipboard is read again");
    }
    use std::sync::Mutex;

    const F3C: &str = "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31";

    #[derive(Clone, Default)]
    pub struct FakeClipboard(Arc<Mutex<Option<String>>>);

    impl FakeClipboard {
        fn set(&self, s: &str) {
            *self.0.lock().unwrap() = Some(s.to_owned());
        }
    }

    impl ClipboardTextSource for FakeClipboard {
        fn get_text(&mut self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
    }

    fn poller(clip: &FakeClipboard, alt: bool) -> (ClipboardPoller<FakeClipboard>, Arc<AtomicBool>) {
        let force = Arc::new(AtomicBool::new(false));
        let p = ClipboardPoller::new(clip.clone(), Arc::new(AtomicBool::new(alt)), force.clone())
            .with_settle_time(Duration::ZERO);
        (p, force)
    }

    #[test]
    fn deduplicates_identical_contents() {
        let clip = FakeClipboard::default();
        let (mut p, _) = poller(&clip, false);
        assert_eq!(p.poll_once(), None);
        clip.set("a");
        assert_eq!(p.poll_once().as_deref(), Some("a"));
        assert_eq!(p.poll_once(), None);
        clip.set("b");
        assert_eq!(p.poll_once().as_deref(), Some("b"));
        clip.set("a");
        assert_eq!(p.poll_once().as_deref(), Some("a"));
    }

    /// A clipboard that counts copies, like Windows and macOS.
    struct Counting(FakeClipboard, Arc<Mutex<u64>>);

    impl ClipboardTextSource for Counting {
        fn get_text(&mut self) -> Option<String> {
            self.0.get_text()
        }
        fn text_version(&mut self) -> Option<u64> {
            Some(*self.1.lock().unwrap())
        }
    }

    #[test]
    fn the_same_text_copied_again_is_new_input() {
        let (clip, copies) = (FakeClipboard::default(), Arc::new(Mutex::new(1)));
        clip.set("a");
        let flag = || Arc::new(AtomicBool::new(false));
        let mut p = ClipboardPoller::new(Counting(clip, copies.clone()), flag(), flag());
        assert_eq!(p.poll_once().as_deref(), Some("a"));
        assert_eq!(p.poll_once(), None);
        *copies.lock().unwrap() += 1;
        assert_eq!(p.poll_once(), None, "programs that rewrite a fresh copy are not a second F3+C");
        thread::sleep(REPEAT_GAP);
        assert_eq!(p.poll_once(), None);
        *copies.lock().unwrap() += 1;
        assert_eq!(p.poll_once().as_deref(), Some("a"));
    }

    #[test]
    fn empty_clipboard_is_not_an_event() {
        let clip = FakeClipboard::default();
        clip.set("");
        let (mut p, _) = poller(&clip, false);
        assert_eq!(p.poll_once(), None);
    }

    #[test]
    fn existing_clipboard_is_emitted_on_first_poll() {
        let clip = FakeClipboard::default();
        clip.set("x");
        let (mut p, _) = poller(&clip, false);
        assert_eq!(p.poll_once().as_deref(), Some("x"));
    }

    #[test]
    fn long_contents_are_truncated() {
        let clip = FakeClipboard::default();
        clip.set(&"a".repeat(2000));
        let (mut p, _) = poller(&clip, false);
        assert_eq!(p.poll_once().unwrap().len(), 1000);
    }

    #[test]
    fn alt_reader_only_reads_when_forced() {
        let clip = FakeClipboard::default();
        clip.set("a");
        let (mut p, force) = poller(&clip, true);
        assert_eq!(p.poll_once(), None);
        force.store(true, Ordering::SeqCst);
        assert_eq!(p.poll_once().as_deref(), Some("a"));
        clip.set("b");
        assert_eq!(p.poll_once(), None);
    }

    #[test]
    fn alt_reader_reads_again_when_the_clipboard_is_busy() {
        let clip = FakeClipboard::default();
        let (mut p, force) = poller(&clip, true);
        force.store(true, Ordering::SeqCst);
        assert_eq!(p.poll_once(), None);
        clip.set("a");
        assert_eq!(p.poll_once().as_deref(), Some("a"));
        clip.set("b");
        assert_eq!(p.poll_once(), None, "one F3+C is one read");
    }

    #[test]
    fn thread_sends_parsed_inputs_only() {
        let clip = FakeClipboard::default();
        let c2 = clip.clone();
        let (reader, rx) = ClipboardReader::spawn(move || Some(c2.clone()), false);
        clip.set("garbage");
        clip.set("/setblock 1 2 3 minecraft:stone");
        let input = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(input, ClipboardInput::F3I(_)));
        drop(reader);
    }

    /// Panics on the given reads.
    struct Flaky {
        clip: FakeClipboard,
        reads: u32,
        fails_on: std::ops::Range<u32>,
    }

    impl ClipboardTextSource for Flaky {
        fn get_text(&mut self) -> Option<String> {
            self.reads += 1;
            assert!(!self.fails_on.contains(&self.reads), "expected by the test");
            self.clip.clone().get_text()
        }
    }

    #[test]
    fn a_panicking_clipboard_does_not_stop_the_reader() {
        let clip = FakeClipboard::default();
        let source = Flaky { clip: clip.clone(), reads: 0, fails_on: 1..3 };
        let mut source = Some(source);
        let (_reader, rx) = ClipboardReader::spawn(move || source.take(), false);
        clip.set(F3C);
        assert!(rx.recv_timeout(Duration::from_secs(3)).is_ok());
    }

    #[test]
    fn a_clipboard_that_is_unavailable_at_first_is_tried_again() {
        let clip = FakeClipboard::default();
        clip.set(F3C);
        let mut attempts = 0;
        let (_reader, rx) = ClipboardReader::spawn(
            move || {
                attempts += 1;
                (attempts > 1).then(|| clip.clone())
            },
            false,
        );
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
    }
}
