//! The threads that feed the core: clipboard, global keys and the active Minecraft instance.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use nbb_core::preferences::Preferences;
use nbb_input::hotkey::HotkeyBinding;
#[cfg(not(target_os = "macos"))]
use nbb_input::listener::spawn_rdev_hook as spawn_hook;
#[cfg(target_os = "macos")]
use nbb_input::mac_hook::spawn_mac_hook as spawn_hook;
use nbb_input::{ClipboardReader, HotkeyAction, KeyboardListener, Platform};
use nbb_platform::mcinstance::{create_platform_provider, ActiveInstanceMonitor, POLL_INTERVAL};

use crate::core::{Core, WindowRequest};

pub type SharedCore = Arc<Mutex<Core>>;

/// Keeps the input sources alive; dropping it stops the clipboard and instance threads.
pub struct InputHandles {
    reader: ClipboardReader,
    listener: Arc<Mutex<KeyboardListener>>,
    alt_clipboard_reader: Arc<AtomicBool>,
    _monitor: ActiveInstanceMonitor,
}

pub fn hotkey_bindings(preferences: &Preferences) -> Vec<(HotkeyAction, HotkeyBinding)> {
    let p = preferences;
    let pairs = [
        (HotkeyAction::Increment, p.hotkey_increment_code, p.hotkey_increment_modifier),
        (HotkeyAction::Decrement, p.hotkey_decrement_code, p.hotkey_decrement_modifier),
        (HotkeyAction::Reset, p.hotkey_reset_code, p.hotkey_reset_modifier),
        (HotkeyAction::Undo, p.hotkey_undo_code, p.hotkey_undo_modifier),
        (HotkeyAction::Redo, p.hotkey_redo_code, p.hotkey_redo_modifier),
        (HotkeyAction::Minimize, p.hotkey_minimize_code, p.hotkey_minimize_modifier),
        (HotkeyAction::AltStd, p.hotkey_alt_std_code, p.hotkey_alt_std_modifier),
        (HotkeyAction::Lock, p.hotkey_lock_code, p.hotkey_lock_modifier),
        (HotkeyAction::Boat, p.hotkey_boat_code, p.hotkey_boat_modifier),
        (HotkeyAction::Mod360, p.hotkey_mod_360_code, p.hotkey_mod_360_modifier),
        (HotkeyAction::ToggleAllAdvancementsMode, p.hotkey_toggle_aa_mode_code, p.hotkey_toggle_aa_mode_modifier),
    ];
    pairs
        .into_iter()
        .map(|(action, code, modifier)| (action, HotkeyBinding { code, modifier }))
        .filter(|(_, binding)| binding.is_bound())
        .collect()
}

impl InputHandles {
    /// Applies the preferences the input sources depend on: hotkeys and the alternative clipboard reader.
    pub fn apply_preferences(&self, preferences: &Preferences) {
        self.alt_clipboard_reader.store(preferences.alt_clipboard_reader, Ordering::SeqCst);
        self.reader.set_alt_clipboard_reader(preferences.alt_clipboard_reader);
        if let Ok(mut listener) = self.listener.lock() {
            listener.set_passive_hotkeys(hotkey_bindings(preferences));
        }
    }
}

/// Requests from threads for the window, which only the UI thread can carry out.
#[derive(Default)]
pub struct WindowRequests {
    toggle_minimized: AtomicBool,
}

impl WindowRequests {
    pub fn take_toggle_minimized(&self) -> bool {
        self.toggle_minimized.swap(false, Ordering::SeqCst)
    }
}

/// Starts all input threads. `wake` repaints the window (it may be asleep when nothing is going on).
pub fn start(
    core: &SharedCore,
    preferences: &Preferences,
    requests: &Arc<WindowRequests>,
    wake: impl Fn() + Clone + Send + 'static,
) -> InputHandles {
    let (reader, clipboard_rx) = ClipboardReader::spawn_system(preferences.alt_clipboard_reader);
    {
        let (core, wake) = (core.clone(), wake.clone());
        spawn("clipboard-forwarder", move || {
            for input in clipboard_rx {
                lock(&core).on_clipboard(input);
                wake();
            }
        });
    }

    let (monitor, instance_rx) = ActiveInstanceMonitor::spawn(create_platform_provider(), POLL_INTERVAL);
    {
        let (core, wake) = (core.clone(), wake.clone());
        spawn("instance-forwarder", move || {
            for event in instance_rx {
                lock(&core).on_instance_event(event);
                wake();
            }
        });
    }

    let alt = Arc::new(AtomicBool::new(preferences.alt_clipboard_reader));
    let mut keyboard = KeyboardListener::new(Platform::current(), alt.clone(), reader.force_read_flag());
    keyboard.set_passive_hotkeys(hotkey_bindings(preferences));
    let listener = Arc::new(Mutex::new(keyboard));
    {
        let (core, requests, wake) = (core.clone(), requests.clone(), wake.clone());
        // The hook is passive (it observes keys and never swallows them), like JNativeHook. macOS cannot use rdev,
        // see `nbb_input::mac_hook`.
        spawn_hook(
            listener.clone(),
            move |action| {
                if lock(&core).on_hotkey(action) == Some(WindowRequest::ToggleMinimized) {
                    requests.toggle_minimized.store(true, Ordering::SeqCst);
                }
                wake();
            },
            |error| eprintln!("The global keyboard hook is unavailable, hotkeys will not work: {error}"),
        );
    }

    {
        let core = core.clone();
        spawn("core-ticker", move || loop {
            thread::sleep(Duration::from_millis(25));
            lock(&core).tick();
        });
    }

    InputHandles { reader, listener, alt_clipboard_reader: alt, _monitor: monitor }
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    thread::Builder::new().name(name.into()).spawn(f).expect("failed to spawn a thread");
}

pub fn lock(core: &SharedCore) -> std::sync::MutexGuard<'_, Core> {
    core.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}
