//! Hotkey triggering and key capture.
//!
//! Hotkey triggering goes through [`GlobalHotkeyBackend`] (real implementation on `global-hotkey`, fake for tests).
//! `global-hotkey` can only watch for keys that were registered up front, so "press a key to bind" capture and the
//! alt-clipboard F3+C detection use a passive `rdev` hook, which sees every key like JNativeHook did.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use global_hotkey::hotkey::{HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use oxeye_core::health::{self, Beat};

use crate::hotkey::{mask, HotkeyAction, HotkeyBinding, KeyPress, ModifierFlags, Platform};
use crate::keys::Key;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyError {
    /// The key has no representation in the backend.
    UnsupportedKey,
    Backend(String),
}

impl std::fmt::Display for HotkeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HotkeyError::UnsupportedKey => write!(f, "key cannot be registered as a global hotkey"),
            HotkeyError::Backend(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for HotkeyError {}

pub trait GlobalHotkeyBackend {
    /// Replaces any earlier registration of `action`. Unbound bindings just unregister.
    fn register(&mut self, action: HotkeyAction, binding: HotkeyBinding) -> Result<(), HotkeyError>;
    fn unregister(&mut self, action: HotkeyAction);
    /// Actions triggered since the last call, without blocking.
    fn poll(&mut self) -> Vec<HotkeyAction>;
}

/// Real backend. On macOS and Windows it must be created on the thread that runs the UI event loop.
pub struct SystemHotkeyBackend {
    manager: GlobalHotKeyManager,
    platform: Platform,
    registered: HashMap<HotkeyAction, HotKey>,
}

impl SystemHotkeyBackend {
    pub fn new() -> Result<Self, HotkeyError> {
        let manager = GlobalHotKeyManager::new().map_err(|e| HotkeyError::Backend(e.to_string()))?;
        Ok(Self { manager, platform: Platform::current(), registered: HashMap::new() })
    }

    fn to_hot_key(&self, binding: HotkeyBinding) -> Result<HotKey, HotkeyError> {
        let code = binding.key(self.platform).and_then(Key::code).ok_or(HotkeyError::UnsupportedKey)?;
        let flags = ModifierFlags::from_mask(binding.modifier);
        let mut mods = Modifiers::empty();
        mods.set(Modifiers::SHIFT, flags.shift);
        mods.set(Modifiers::CONTROL, flags.ctrl);
        mods.set(Modifiers::ALT, flags.alt);
        mods.set(Modifiers::SUPER, flags.meta);
        Ok(HotKey::new(if mods.is_empty() { None } else { Some(mods) }, code))
    }
}

impl GlobalHotkeyBackend for SystemHotkeyBackend {
    fn register(&mut self, action: HotkeyAction, binding: HotkeyBinding) -> Result<(), HotkeyError> {
        self.unregister(action);
        if !binding.is_bound() {
            return Ok(());
        }
        let hot_key = self.to_hot_key(binding)?;
        self.manager.register(hot_key).map_err(|e| HotkeyError::Backend(e.to_string()))?;
        self.registered.insert(action, hot_key);
        Ok(())
    }

    fn unregister(&mut self, action: HotkeyAction) {
        if let Some(hot_key) = self.registered.remove(&action) {
            let _ = self.manager.unregister(hot_key);
        }
    }

    fn poll(&mut self) -> Vec<HotkeyAction> {
        let mut triggered = Vec::new();
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.state != HotKeyState::Pressed {
                continue;
            }
            // Two actions may share a binding, so every match fires.
            for (action, hot_key) in &self.registered {
                if hot_key.id() == event.id {
                    triggered.push(*action);
                }
            }
        }
        triggered
    }
}

/// In-memory backend for tests of code that consumes hotkeys.
#[derive(Debug, Default)]
pub struct FakeHotkeyBackend {
    registered: HashMap<HotkeyAction, HotkeyBinding>,
    pending: Vec<HotkeyAction>,
}

impl FakeHotkeyBackend {
    pub fn registered(&self) -> &HashMap<HotkeyAction, HotkeyBinding> {
        &self.registered
    }

    /// Simulates a key press; ignored if the action is not registered.
    pub fn trigger(&mut self, action: HotkeyAction) {
        if self.registered.contains_key(&action) {
            self.pending.push(action);
        }
    }
}

impl GlobalHotkeyBackend for FakeHotkeyBackend {
    fn register(&mut self, action: HotkeyAction, binding: HotkeyBinding) -> Result<(), HotkeyError> {
        if binding.is_bound() {
            self.registered.insert(action, binding);
        } else {
            self.registered.remove(&action);
        }
        Ok(())
    }

    fn unregister(&mut self, action: HotkeyAction) {
        self.registered.remove(&action);
    }

    fn poll(&mut self) -> Vec<HotkeyAction> {
        std::mem::take(&mut self.pending)
    }
}

/// Registers all bindings, returning the actions that could not be registered.
pub fn apply_bindings(
    backend: &mut dyn GlobalHotkeyBackend,
    bindings: &[(HotkeyAction, HotkeyBinding)],
) -> Vec<(HotkeyAction, HotkeyError)> {
    bindings
        .iter()
        .filter_map(|&(action, binding)| backend.register(action, binding).err().map(|e| (action, e)))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureResult {
    Captured(HotkeyBinding),
    /// Escape pressed: the hotkey becomes "not in use".
    Cleared,
    /// Capture replaced or cancelled before a key was pressed.
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub pressed: bool,
    pub key: Key,
    /// Mask of modifiers held when the event happened.
    pub modifiers: i32,
}

/// Port of `KeyboardListener`'s logic, independent of how key events arrive.
pub struct KeyboardListener {
    platform: Platform,
    capture: Option<Sender<CaptureResult>>,
    alt_clipboard_reader: Arc<AtomicBool>,
    force_read: Arc<AtomicBool>,
    f3_held: bool,
    passive_hotkeys: Vec<(HotkeyAction, HotkeyBinding)>,
}

impl KeyboardListener {
    pub fn new(platform: Platform, alt_clipboard_reader: Arc<AtomicBool>, force_read: Arc<AtomicBool>) -> Self {
        Self { platform, capture: None, alt_clipboard_reader, force_read, f3_held: false, passive_hotkeys: Vec::new() }
    }

    /// Bindings matched on the passive hook itself, like Java. Leave empty when a [`GlobalHotkeyBackend`] triggers hotkeys.
    pub fn set_passive_hotkeys(&mut self, hotkeys: Vec<(HotkeyAction, HotkeyBinding)>) {
        self.passive_hotkeys = hotkeys;
    }

    /// `setConsumer`: the next non-modifier key press is delivered on the returned receiver; any earlier capture is cancelled.
    pub fn begin_capture(&mut self) -> Receiver<CaptureResult> {
        self.cancel_capture();
        let (tx, rx) = mpsc::channel();
        self.capture = Some(tx);
        rx
    }

    pub fn cancel_capture(&mut self) {
        if let Some(tx) = self.capture.take() {
            let _ = tx.send(CaptureResult::Cancelled);
        }
    }

    pub fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// Returns passive hotkeys triggered by the event.
    pub fn on_key_event(&mut self, event: KeyEvent) -> Vec<HotkeyAction> {
        if event.pressed {
            self.on_key_pressed(KeyPress { key: event.key, modifiers: event.modifiers })
        } else {
            if self.alt_clipboard_reader.load(Ordering::SeqCst) && event.key == Key::F3 {
                self.f3_held = false;
            }
            Vec::new()
        }
    }

    fn on_key_pressed(&mut self, press: KeyPress) -> Vec<HotkeyAction> {
        if press.key.is_modifier() {
            return Vec::new();
        }
        if let Some(tx) = self.capture.take() {
            let result = if press.key == Key::Escape {
                CaptureResult::Cleared
            } else {
                // Lock-key and mouse-button bits would make the stored hotkey depend on incidental state.
                let modifiers = press.modifiers & mask::KEYBOARD_MODIFIERS;
                CaptureResult::Captured(HotkeyBinding::from_press(KeyPress { modifiers, ..press }, self.platform))
            };
            let _ = tx.send(result);
            return Vec::new();
        }
        let triggered =
            self.passive_hotkeys.iter().filter(|(_, b)| b.matches(press, self.platform)).map(|(a, _)| *a).collect();
        if self.alt_clipboard_reader.load(Ordering::SeqCst) {
            if press.key == Key::F3 {
                self.f3_held = true;
            } else if self.f3_held && press.key == Key::KeyC {
                self.force_read.store(true, Ordering::SeqCst);
            }
        }
        triggered
    }
}

/// Turns raw `rdev` events into [`KeyEvent`]s, tracking held modifiers.
#[derive(Debug, Default)]
pub struct RdevTranslator {
    held: i32,
}

impl RdevTranslator {
    pub fn translate(&mut self, event_type: &rdev::EventType) -> Option<KeyEvent> {
        let (pressed, rdev_key) = match event_type {
            rdev::EventType::KeyPress(k) => (true, *k),
            rdev::EventType::KeyRelease(k) => (false, *k),
            _ => return None,
        };
        let (modifier_bit, generic) = match rdev_key {
            rdev::Key::ShiftLeft => (mask::SHIFT_L, Some(Key::Shift)),
            rdev::Key::ShiftRight => (mask::SHIFT_R, Some(Key::Shift)),
            rdev::Key::ControlLeft => (mask::CTRL_L, Some(Key::Control)),
            rdev::Key::ControlRight => (mask::CTRL_R, Some(Key::Control)),
            rdev::Key::Alt => (mask::ALT_L, Some(Key::Alt)),
            rdev::Key::AltGr => (mask::ALT_R, Some(Key::Alt)),
            rdev::Key::MetaLeft => (mask::META_L, Some(Key::Meta)),
            rdev::Key::MetaRight => (mask::META_R, Some(Key::Meta)),
            _ => (0, None),
        };
        if pressed {
            self.held |= modifier_bit;
        } else {
            self.held &= !modifier_bit;
        }
        let key = generic
            .or_else(|| Key::from_rdev(rdev_key))
            .unwrap_or_else(|| Key::Raw(untabled_rdev_code(rdev_key, Platform::current())));
        Some(KeyEvent { pressed, key, modifiers: self.held })
    }
}

/// The platform's raw code of an `rdev` key the key table has no row for: the virtual-key code on Windows (what
/// Java stored there) and the X11 keycode on Linux, the same numbers `rdev` reports inside `Key::Unknown`.
pub fn untabled_rdev_code(key: rdev::Key, platform: Platform) -> i32 {
    let (windows, x11) = match key {
        rdev::Key::Unknown(code) => return code as i32,
        rdev::Key::KpPlus => (107, 86),
        rdev::Key::KpMultiply => (106, 63),
        rdev::Key::IntlBackslash => (226, 94),
        _ => return -2,
    };
    if platform == Platform::Windows {
        windows
    } else {
        x11
    }
}

/// The name of the hook's state in the health notes.
pub const KEYBOARD_HOOK: &str = "keyboard hook";

/// Feeds one event of a hook to the listener and returns the hotkeys it triggers.
pub fn handle_key(listener: &Mutex<KeyboardListener>, event: KeyEvent) -> Vec<HotkeyAction> {
    health::beat(Beat::KeyEvent);
    listener.lock().unwrap_or_else(PoisonError::into_inner).on_key_event(event)
}

/// Runs hotkeys on their own thread: the system drops keyboard hooks whose callback is slow.
pub fn spawn_dispatch(on_hotkey: impl Fn(HotkeyAction) + Send + 'static) -> Sender<HotkeyAction> {
    let (sender, receiver) = mpsc::channel::<HotkeyAction>();
    thread::Builder::new()
        .name("hotkey-dispatch".into())
        .spawn(move || {
            for action in receiver {
                health::beat(Beat::HotkeyFired);
                log::debug!("Hotkey {action:?}");
                health::guarded(|| on_hotkey(action));
            }
        })
        .expect("failed to spawn the hotkey dispatch thread");
    sender
}

/// Passive global keyboard hook on its own thread. `rdev::listen` cannot be stopped, so create this once per process.
/// On macOS it needs the Input Monitoring permission; without it the listen call fails and `on_error` runs.
pub fn spawn_rdev_hook(
    listener: Arc<Mutex<KeyboardListener>>,
    on_hotkey: impl Fn(HotkeyAction) + Send + 'static,
    on_error: impl FnOnce(String) + Send + 'static,
) -> JoinHandle<()> {
    thread::Builder::new()
        .name("keyboard-hook".into())
        .spawn(move || {
            let mut translator = RdevTranslator::default();
            let dispatch = spawn_dispatch(on_hotkey);
            health::note(KEYBOARD_HOOK, "installed");
            let result = rdev::listen(move |event| {
                health::guarded(|| {
                    if let Some(key_event) = translator.translate(&event.event_type) {
                        for action in handle_key(&listener, key_event) {
                            let _ = dispatch.send(action);
                        }
                    }
                });
            });
            if let Err(e) = result {
                health::note(KEYBOARD_HOOK, format!("failed: {e:?}"));
                on_error(format!("{e:?}"));
            }
        })
        .expect("failed to spawn keyboard hook thread")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listener(alt: bool) -> (KeyboardListener, Arc<AtomicBool>) {
        let force = Arc::new(AtomicBool::new(false));
        (KeyboardListener::new(Platform::Linux, Arc::new(AtomicBool::new(alt)), force.clone()), force)
    }

    fn press(key: Key, modifiers: i32) -> KeyEvent {
        KeyEvent { pressed: true, key, modifiers }
    }

    #[test]
    fn capture_returns_binding_and_is_one_shot() {
        let (mut l, _) = listener(false);
        let rx = l.begin_capture();
        // Modifier presses are skipped.
        l.on_key_event(press(Key::Control, mask::CTRL_L));
        assert!(rx.try_recv().is_err());
        l.on_key_event(press(Key::KeyR, mask::CTRL_L | 8192));
        let CaptureResult::Captured(b) = rx.try_recv().unwrap() else { panic!() };
        assert_eq!(b.key(Platform::Linux), Some(Key::KeyR));
        assert_eq!(b.modifier, mask::CTRL_L);
        assert!(!l.is_capturing());
    }

    #[test]
    fn escape_clears_and_new_capture_cancels_old() {
        let (mut l, _) = listener(false);
        let first = l.begin_capture();
        let second = l.begin_capture();
        assert_eq!(first.try_recv().unwrap(), CaptureResult::Cancelled);
        l.on_key_event(press(Key::Escape, 0));
        assert_eq!(second.try_recv().unwrap(), CaptureResult::Cleared);
        let third = l.begin_capture();
        l.cancel_capture();
        assert_eq!(third.try_recv().unwrap(), CaptureResult::Cancelled);
    }

    #[test]
    fn passive_hotkeys_fire_on_match_only() {
        let (mut l, _) = listener(false);
        let binding = HotkeyBinding::from_press(press(Key::F5, 0).into_press(), Platform::Linux);
        l.set_passive_hotkeys(vec![(HotkeyAction::Reset, binding)]);
        assert_eq!(l.on_key_event(press(Key::F5, 0)), vec![HotkeyAction::Reset]);
        assert!(l.on_key_event(press(Key::F6, 0)).is_empty());
    }

    #[test]
    fn alt_clipboard_reader_forces_read_on_f3_c() {
        let (mut l, force) = listener(true);
        l.on_key_event(press(Key::KeyC, 0));
        assert!(!force.load(Ordering::SeqCst));
        l.on_key_event(press(Key::F3, 0));
        l.on_key_event(press(Key::KeyC, 0));
        assert!(force.swap(false, Ordering::SeqCst));
        l.on_key_event(KeyEvent { pressed: false, key: Key::F3, modifiers: 0 });
        l.on_key_event(press(Key::KeyC, 0));
        assert!(!force.load(Ordering::SeqCst));
    }

    #[test]
    fn alt_reader_disabled_never_forces() {
        let (mut l, force) = listener(false);
        l.on_key_event(press(Key::F3, 0));
        l.on_key_event(press(Key::KeyC, 0));
        assert!(!force.load(Ordering::SeqCst));
    }

    #[test]
    fn rdev_translator_tracks_modifiers() {
        let mut t = RdevTranslator::default();
        t.translate(&rdev::EventType::KeyPress(rdev::Key::ControlLeft));
        t.translate(&rdev::EventType::KeyPress(rdev::Key::ShiftRight));
        let e = t.translate(&rdev::EventType::KeyPress(rdev::Key::KeyR)).unwrap();
        assert_eq!((e.key, e.modifiers), (Key::KeyR, mask::CTRL_L | mask::SHIFT_R));
        t.translate(&rdev::EventType::KeyRelease(rdev::Key::ControlLeft));
        let e = t.translate(&rdev::EventType::KeyPress(rdev::Key::Num1)).unwrap();
        assert_eq!((e.key, e.modifiers), (Key::Digit1, mask::SHIFT_R));
        assert!(t.translate(&rdev::EventType::MouseMove { x: 0.0, y: 0.0 }).is_none());
    }

    #[test]
    fn keys_without_a_table_row_stay_distinct() {
        let mut t = RdevTranslator::default();
        let mut key = |k| t.translate(&rdev::EventType::KeyPress(k)).unwrap().key;
        let (plus, times, intl) = (key(rdev::Key::KpPlus), key(rdev::Key::KpMultiply), key(rdev::Key::IntlBackslash));
        assert!(plus != times && plus != intl && times != intl);
        let (mut l, _) = listener(false);
        let binding = HotkeyBinding::from_press(KeyPress { key: plus, modifiers: 0 }, Platform::Linux);
        l.set_passive_hotkeys(vec![(HotkeyAction::Reset, binding)]);
        assert!(l.on_key_event(press(times, 0)).is_empty());
        assert_eq!(l.on_key_event(press(plus, 0)), vec![HotkeyAction::Reset]);
    }

    #[test]
    fn numpad_plus_and_multiply_keep_the_codes_java_stored_on_windows() {
        assert_eq!(untabled_rdev_code(rdev::Key::KpPlus, Platform::Windows), 0x6B);
        assert_eq!(untabled_rdev_code(rdev::Key::KpMultiply, Platform::Windows), 0x6A);
        assert_eq!(untabled_rdev_code(rdev::Key::IntlBackslash, Platform::Windows), 0xE2);
        assert_eq!(untabled_rdev_code(rdev::Key::Unknown(124), Platform::Windows), 124);
    }

    #[test]
    fn a_failing_hotkey_does_not_stop_later_ones() {
        let (tx, rx) = mpsc::channel();
        let dispatch = spawn_dispatch(move |action| {
            assert_ne!(action, HotkeyAction::Undo, "expected by the test");
            tx.send(action).unwrap();
        });
        for action in [HotkeyAction::Undo, HotkeyAction::Reset] {
            let _ = dispatch.send(action);
        }
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(3)), Ok(HotkeyAction::Reset));
    }

    #[test]
    fn fake_backend_triggers_registered_actions() {
        let mut backend = FakeHotkeyBackend::default();
        let binding = HotkeyBinding { code: 1, modifier: 0 };
        let failures = apply_bindings(
            &mut backend,
            &[(HotkeyAction::Reset, binding), (HotkeyAction::Undo, HotkeyBinding::UNBOUND)],
        );
        assert!(failures.is_empty());
        backend.trigger(HotkeyAction::Reset);
        backend.trigger(HotkeyAction::Undo);
        assert_eq!(backend.poll(), vec![HotkeyAction::Reset]);
        assert!(backend.poll().is_empty());
    }

    impl KeyEvent {
        fn into_press(self) -> KeyPress {
            KeyPress { key: self.key, modifiers: self.modifiers }
        }
    }
}
