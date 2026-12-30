//! Signs of life of the input threads, for the debug report and the watchdog, and [`guarded`], which keeps one failing
//! handler from ending its thread.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    ClipboardPoll,
    ClipboardChange,
    F3cUnderstood,
    F3cNotUnderstood,
    KeyEvent,
    HotkeyFired,
    InstancePoll,
    UiFrame,
    Tick,
    CaughtPanic,
}

impl Beat {
    pub const ALL: [Beat; 10] = [
        Beat::ClipboardPoll,
        Beat::ClipboardChange,
        Beat::F3cUnderstood,
        Beat::F3cNotUnderstood,
        Beat::KeyEvent,
        Beat::HotkeyFired,
        Beat::InstancePoll,
        Beat::UiFrame,
        Beat::Tick,
        Beat::CaughtPanic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Beat::ClipboardPoll => "clipboard polls",
            Beat::ClipboardChange => "clipboard changes",
            Beat::F3cUnderstood => "F3+C understood",
            Beat::F3cNotUnderstood => "F3+C not understood",
            Beat::KeyEvent => "key events seen",
            Beat::HotkeyFired => "hotkeys fired",
            Beat::InstancePoll => "instance polls",
            Beat::UiFrame => "frames drawn",
            Beat::Tick => "core ticks",
            Beat::CaughtPanic => "errors caught",
        }
    }

    /// How long a source that runs all the time may be silent. `None` for what only happens when the user does something.
    pub fn stalls_after(self) -> Option<Duration> {
        match self {
            Beat::ClipboardPoll | Beat::Tick => Some(Duration::from_secs(10)),
            Beat::InstancePoll => Some(Duration::from_secs(20)),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Slot {
    count: AtomicU64,
    /// Milliseconds since [`START`], plus one; 0 means never.
    last: AtomicU64,
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);
static SLOTS: LazyLock<[Slot; Beat::ALL.len()]> = LazyLock::new(Default::default);
static NOTES: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());

pub fn beat(beat: Beat) {
    let slot = &SLOTS[beat as usize];
    slot.count.fetch_add(1, Ordering::Relaxed);
    slot.last.store(START.elapsed().as_millis() as u64 + 1, Ordering::Relaxed);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub beat: Beat,
    pub count: u64,
    /// Since the last one; `None` if there was none yet.
    pub age: Option<Duration>,
}

impl Reading {
    /// Whether a source that had started has gone silent.
    pub fn is_stalled(&self) -> bool {
        matches!((self.age, self.beat.stalls_after()), (Some(age), Some(limit)) if age > limit)
    }
}

pub fn read(beat: Beat) -> Reading {
    let slot = &SLOTS[beat as usize];
    let last = slot.last.load(Ordering::Relaxed);
    let now = START.elapsed().as_millis() as u64 + 1;
    let age = (last > 0).then(|| Duration::from_millis(now.saturating_sub(last)));
    Reading { beat, count: slot.count.load(Ordering::Relaxed), age }
}

pub fn read_all() -> Vec<Reading> {
    Beat::ALL.into_iter().map(read).collect()
}

/// Records the state of something, such as the keyboard hook, for the debug report.
pub fn note(what: &'static str, state: impl Into<String>) {
    NOTES.lock().unwrap_or_else(PoisonError::into_inner).insert(what, state.into());
}

pub fn notes() -> BTreeMap<&'static str, String> {
    NOTES.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Runs one step of a thread that must outlive a panic in it. The panic hook has already logged the panic.
pub fn guarded<R>(step: impl FnOnce() -> R) -> Option<R> {
    let result = catch_unwind(AssertUnwindSafe(step)).ok();
    if result.is_none() {
        beat(Beat::CaughtPanic);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_are_counted_and_age() {
        let before = read(Beat::UiFrame).count;
        beat(Beat::UiFrame);
        let reading = read(Beat::UiFrame);
        assert!(reading.count > before);
        assert!(reading.age.unwrap() < Duration::from_secs(5));
        assert!(Beat::ALL.iter().enumerate().all(|(i, b)| *b as usize == i));
    }

    #[test]
    fn only_sources_that_started_and_run_all_the_time_can_stall() {
        let reading = |beat, secs: Option<u64>| Reading { beat, count: 1, age: secs.map(Duration::from_secs) };
        assert!(reading(Beat::ClipboardPoll, Some(60)).is_stalled());
        assert!(!reading(Beat::ClipboardPoll, Some(1)).is_stalled());
        assert!(!reading(Beat::ClipboardPoll, None).is_stalled());
        assert!(!reading(Beat::HotkeyFired, Some(3600)).is_stalled());
    }

    #[test]
    fn a_panic_is_caught_and_counted() {
        let before = read(Beat::CaughtPanic).count;
        assert_eq!(guarded(|| 1), Some(1));
        assert_eq!(guarded(|| -> i32 { panic!("expected by the test") }), None);
        assert!(read(Beat::CaughtPanic).count > before);
    }
}
