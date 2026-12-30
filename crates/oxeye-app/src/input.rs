//! The threads that feed the core: clipboard, global keys and the active Minecraft instance.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use oxeye_core::endereye::DetectedGameView;
use oxeye_core::health::{beat, guarded, Beat};
use oxeye_core::preferences::Preferences;
use oxeye_input::hotkey::HotkeyBinding;
#[cfg(not(any(target_os = "macos", windows)))]
use oxeye_input::listener::spawn_rdev_hook as spawn_hook;
#[cfg(target_os = "macos")]
use oxeye_input::mac_hook::spawn_mac_hook as spawn_hook;
#[cfg(windows)]
use oxeye_input::windows_hook::spawn_windows_hook as spawn_hook;
use oxeye_input::{ClipboardInput, ClipboardReader, GameKey, HotkeyAction, KeyboardListener, Platform};
use oxeye_platform::mcinstance::{
    create_platform_provider, ActiveInstanceMonitor, ActiveInstanceProvider, Options, POLL_INTERVAL,
};

use crate::core::{Core, WindowRequest};

pub type SharedCore = Arc<Mutex<Core>>;

/// Keeps the input sources alive; dropping it stops the clipboard and instance threads.
pub struct InputHandles {
    reader: ClipboardReader,
    listener: Arc<Mutex<KeyboardListener>>,
    alt_clipboard_reader: Arc<AtomicBool>,
    hotkeys_available: Arc<AtomicBool>,
    supports_world_reading: bool,
    /// Off in verified-run mode: neither the window size nor `options.txt` is read.
    game_view_sampling: Arc<AtomicBool>,
    _monitor: Arc<ActiveInstanceMonitor>,
}

/// The game window height and FOV read at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameViewReading {
    pub view: DetectedGameView,
    /// `false` when the height is an estimate (macOS cannot report the content size).
    pub exact: bool,
    /// `mouseSensitivity` from `options.txt`, which boat measurements depend on.
    pub mouse_sensitivity: Option<f64>,
    /// The "Open Command" binding from `options.txt`, which the calibration presses to teleport the player.
    pub open_command: CommandBinding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CommandBinding {
    #[default]
    Unknown,
    /// Unbound, or bound to something oxeye can't press.
    Unusable,
    Key(GameKey),
}

impl CommandBinding {
    fn read(options: &Options) -> Self {
        match options.get("key_key.command") {
            None => Self::Unknown,
            Some(value) => GameKey::from_minecraft(value).map_or(Self::Unusable, Self::Key),
        }
    }

    pub fn key(self) -> GameKey {
        if let Self::Key(key) = self {
            key
        } else {
            GameKey::K
        }
    }
}

/// How long an F3+C may wait for the game view before it is handled with the previous one.
const GAME_VIEW_PATIENCE: Duration = Duration::from_millis(50);

/// Reads the client height of the active Minecraft window and the `fov` of its `options.txt`. `None` while the instance
/// detection is busy.
pub fn sample_game_view(monitor: &ActiveInstanceMonitor) -> Option<GameViewReading> {
    let (area, options) =
        monitor.try_with_provider(GAME_VIEW_PATIENCE, |p| (p.client_area_px(), p.active_options()))?;
    Some(GameViewReading {
        view: DetectedGameView {
            height: area.map(|a| f64::from(a.size.height)).filter(|h| *h >= 1.0),
            fov: options.as_ref().and_then(|o| o.fov_degrees()).filter(|fov| (1.0..180.0).contains(fov)),
        },
        exact: area.is_none_or(|a| a.exact),
        mouse_sensitivity: options.as_ref().and_then(|o| o.get_f64("mouseSensitivity")),
        open_command: options.as_ref().map(CommandBinding::read).unwrap_or_default(),
    })
}

/// Whether the game window and `options.txt` may be read: not in verified-run mode, where Ninjabrain Bot 1.5.2 reads
/// neither.
pub fn game_view_sampling_allowed(effective: &Preferences) -> bool {
    !effective.verified_run_mode
}

/// Samples only while `allowed` is set; `sample` does the reading.
pub fn sample_if_allowed(
    allowed: &AtomicBool,
    sample: impl FnOnce() -> Option<GameViewReading>,
) -> Option<GameViewReading> {
    allowed.load(Ordering::SeqCst).then(sample).flatten()
}

/// Records a new reading and returns whether it differed. The core is unlocked again before returning.
pub fn store_game_view(core: &SharedCore, reading: GameViewReading) -> bool {
    let mut core = lock(core);
    let changed = core.game_view() != reading;
    if changed {
        core.set_game_view(reading);
    }
    changed
}

/// The stored code and modifier of a hotkey.
pub fn hotkey_fields(preferences: &mut Preferences, action: HotkeyAction) -> (&mut i32, &mut i32) {
    let p = preferences;
    match action {
        HotkeyAction::Increment => (&mut p.hotkey_increment_code, &mut p.hotkey_increment_modifier),
        HotkeyAction::Decrement => (&mut p.hotkey_decrement_code, &mut p.hotkey_decrement_modifier),
        HotkeyAction::Reset => (&mut p.hotkey_reset_code, &mut p.hotkey_reset_modifier),
        HotkeyAction::Undo => (&mut p.hotkey_undo_code, &mut p.hotkey_undo_modifier),
        HotkeyAction::Redo => (&mut p.hotkey_redo_code, &mut p.hotkey_redo_modifier),
        HotkeyAction::Minimize => (&mut p.hotkey_minimize_code, &mut p.hotkey_minimize_modifier),
        HotkeyAction::AltStd => (&mut p.hotkey_alt_std_code, &mut p.hotkey_alt_std_modifier),
        HotkeyAction::Lock => (&mut p.hotkey_lock_code, &mut p.hotkey_lock_modifier),
        HotkeyAction::Boat => (&mut p.hotkey_boat_code, &mut p.hotkey_boat_modifier),
        HotkeyAction::Mod360 => (&mut p.hotkey_mod_360_code, &mut p.hotkey_mod_360_modifier),
        HotkeyAction::ToggleAllAdvancementsMode => {
            (&mut p.hotkey_toggle_aa_mode_code, &mut p.hotkey_toggle_aa_mode_modifier)
        }
        HotkeyAction::ToggleIgnoreLastThrow => (&mut p.hotkey_toggle_ignore_code, &mut p.hotkey_toggle_ignore_modifier),
        HotkeyAction::KeepOnlyMostRecentThrow => (&mut p.hotkey_keep_last_code, &mut p.hotkey_keep_last_modifier),
        HotkeyAction::IncrementByN => (&mut p.hotkey_increment_n_code, &mut p.hotkey_increment_n_modifier),
        HotkeyAction::DecrementByN => (&mut p.hotkey_decrement_n_code, &mut p.hotkey_decrement_n_modifier),
        HotkeyAction::HalfIncrement => (&mut p.hotkey_half_increment_code, &mut p.hotkey_half_increment_modifier),
        HotkeyAction::HalfDecrement => (&mut p.hotkey_half_decrement_code, &mut p.hotkey_half_decrement_modifier),
    }
}

pub fn hotkey_binding(preferences: &Preferences, action: HotkeyAction) -> HotkeyBinding {
    let mut copy = preferences.clone();
    let (code, modifier) = hotkey_fields(&mut copy, action);
    HotkeyBinding { code: *code, modifier: *modifier }
}

pub fn hotkey_bindings(preferences: &Preferences) -> Vec<(HotkeyAction, HotkeyBinding)> {
    HotkeyAction::ALL
        .into_iter()
        .map(|action| (action, hotkey_binding(preferences, action)))
        .filter(|(_, binding)| binding.is_bound())
        .collect()
}

impl InputHandles {
    pub fn listener(&self) -> Arc<Mutex<KeyboardListener>> {
        self.listener.clone()
    }

    /// False once the global keyboard hook failed to start.
    pub fn hotkeys_available(&self) -> bool {
        self.hotkeys_available.load(Ordering::SeqCst)
    }

    pub fn supports_world_reading(&self) -> bool {
        self.supports_world_reading
    }

    /// Applies the effective preferences the input sources depend on: hotkeys, the alternative clipboard reader, how
    /// world names are read and whether the game view is sampled.
    pub fn apply_preferences(&self, preferences: &Preferences) {
        // The alternative reader waits for the keyboard hook to see F3+C, so without a hook it would never read.
        let alt = preferences.alt_clipboard_reader && self.hotkeys_available();
        self.alt_clipboard_reader.store(alt, Ordering::SeqCst);
        self.reader.set_alt_clipboard_reader(alt);
        self.reader.set_world_names(crate::core::world_names(preferences));
        self.game_view_sampling.store(game_view_sampling_allowed(preferences), Ordering::SeqCst);
        let mut listener = self.listener.lock().unwrap_or_else(PoisonError::into_inner);
        listener.set_passive_hotkeys(hotkey_bindings(preferences));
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

type HotkeyHandler = Box<dyn Fn(HotkeyAction) + Send>;
type ErrorHandler = Box<dyn FnOnce(String) + Send>;
type HookStarter = Box<dyn FnOnce(Arc<Mutex<KeyboardListener>>, HotkeyHandler, ErrorHandler)>;

/// Where the inputs come from: the system, or fakes in tests.
pub struct Sources {
    pub provider: Box<dyn ActiveInstanceProvider>,
    pub instance_poll_interval: Duration,
    /// Starts the clipboard reader, given whether the alternative reader is on.
    pub clipboard: Box<dyn FnOnce(bool) -> (ClipboardReader, Receiver<ClipboardInput>)>,
    pub hook: HookStarter,
}

impl Sources {
    pub fn system() -> Self {
        Self {
            provider: create_platform_provider(),
            instance_poll_interval: POLL_INTERVAL,
            clipboard: Box::new(ClipboardReader::spawn_system),
            // The hook is passive (it observes keys and never swallows them), like JNativeHook. macOS cannot use rdev,
            // see `oxeye_input::mac_hook`.
            hook: Box::new(|listener, on_hotkey, on_error| {
                spawn_hook(listener, on_hotkey, on_error);
            }),
        }
    }
}

/// Starts all input threads. `wake` repaints the window (it may be asleep when nothing is going on).
pub fn start(
    sources: Sources,
    core: &SharedCore,
    preferences: &Preferences,
    requests: &Arc<WindowRequests>,
    wake: impl Fn() + Clone + Send + 'static,
) -> InputHandles {
    let Sources { provider, instance_poll_interval, clipboard, hook } = sources;
    let supports_world_reading = provider.supports_reading_active_world();
    let (monitor, instance_rx) = ActiveInstanceMonitor::spawn(provider, instance_poll_interval);
    let monitor = Arc::new(monitor);

    let (reader, clipboard_rx) = clipboard(preferences.alt_clipboard_reader);
    reader.set_world_names(crate::core::world_names(preferences));
    let game_view_sampling = Arc::new(AtomicBool::new(game_view_sampling_allowed(preferences)));
    {
        let (core, wake, monitor) = (core.clone(), wake.clone(), Arc::downgrade(&monitor));
        let sampling = game_view_sampling.clone();
        spawn("clipboard-forwarder", move || {
            for input in clipboard_rx {
                // Sampled before taking the lock because the window query can be slow.
                let sample = || monitor.upgrade().and_then(|m| sample_if_allowed(&sampling, || sample_game_view(&m)));
                let reading = guarded(sample).flatten();
                guarded(|| {
                    let mut core = lock(&core);
                    if let Some(reading) = reading {
                        core.set_game_view(reading);
                    }
                    core.on_clipboard(input);
                });
                wake();
            }
        });
    }
    {
        let (core, wake, monitor) = (core.clone(), wake.clone(), Arc::downgrade(&monitor));
        let sampling = game_view_sampling.clone();
        spawn("game-view-sampler", move || {
            while let Some(monitor) = monitor.upgrade() {
                let reading = guarded(|| sample_if_allowed(&sampling, || sample_game_view(&monitor))).flatten();
                drop(monitor);
                if reading.is_some_and(|reading| guarded(|| store_game_view(&core, reading)) == Some(true)) {
                    wake();
                }
                thread::sleep(POLL_INTERVAL);
            }
        });
    }

    {
        let (core, wake) = (core.clone(), wake.clone());
        spawn("instance-forwarder", move || {
            for event in instance_rx {
                guarded(|| lock(&core).on_instance_event(event));
                wake();
            }
        });
    }

    let alt = Arc::new(AtomicBool::new(preferences.alt_clipboard_reader));
    let mut keyboard = KeyboardListener::new(Platform::current(), alt.clone(), reader.force_read_flag());
    keyboard.set_passive_hotkeys(hotkey_bindings(preferences));
    let listener = Arc::new(Mutex::new(keyboard));
    let hotkeys_available = Arc::new(AtomicBool::new(true));
    {
        let (core, requests, wake) = (core.clone(), requests.clone(), wake.clone());
        let unavailable = hotkeys_available.clone();
        let alt_flags = [alt.clone(), reader.alt_clipboard_reader_flag()];
        hook(
            listener.clone(),
            Box::new(move |action| {
                if lock(&core).on_hotkey(action) == Some(WindowRequest::ToggleMinimized) {
                    requests.toggle_minimized.store(true, Ordering::SeqCst);
                }
                wake();
            }),
            Box::new(move |error| {
                unavailable.store(false, Ordering::SeqCst);
                alt_flags.iter().for_each(|alt| alt.store(false, Ordering::SeqCst));
                log::warn!("The global keyboard hook is unavailable, hotkeys will not work: {error}");
            }),
        );
    }

    {
        let core = core.clone();
        spawn("core-ticker", move || loop {
            thread::sleep(Duration::from_millis(25));
            beat(Beat::Tick);
            guarded(|| lock(&core).tick());
        });
    }

    InputHandles {
        reader,
        listener,
        alt_clipboard_reader: alt,
        hotkeys_available,
        supports_world_reading,
        game_view_sampling,
        _monitor: monitor,
    }
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    thread::Builder::new().name(name.into()).spawn(f).expect("failed to spawn a thread");
}

pub fn lock(core: &SharedCore) -> std::sync::MutexGuard<'_, Core> {
    core.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use oxeye_platform::savestate::SaveStateFile;

    use super::*;

    #[test]
    fn verified_run_mode_does_not_even_sample_the_game_view() {
        let verified = Preferences { verified_run_mode: true, ..Preferences::default() };
        let allowed = AtomicBool::new(game_view_sampling_allowed(&verified.effective()));
        let mut sampled = false;
        assert_eq!(
            sample_if_allowed(&allowed, || {
                sampled = true;
                Some(GameViewReading::default())
            }),
            None
        );
        assert!(!sampled, "neither the window nor options.txt is read");
        allowed.store(game_view_sampling_allowed(&Preferences::default()), Ordering::SeqCst);
        assert!(sample_if_allowed(&allowed, || Some(GameViewReading::default())).is_some());
    }

    #[test]
    fn an_unchanged_game_view_leaves_the_core_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let state = SaveStateFile::at(dir.path().join("state.json"));
        let core: SharedCore = Arc::new(Mutex::new(Core::new(Preferences::default(), None, state, Box::new(|| {}))));
        let reading = GameViewReading { exact: true, ..GameViewReading::default() };
        assert!(store_game_view(&core, reading));
        assert!(!store_game_view(&core, reading));
        assert!(core.try_lock().is_ok());
    }

    #[test]
    fn the_open_command_key_comes_from_options_txt() {
        let read = |text| CommandBinding::read(&Options::parse(text));
        assert_eq!(read("key_key.command:key.keyboard.k\n"), CommandBinding::Key(GameKey::K));
        assert_eq!(read("key_key.command:key.keyboard.slash\n").key().label(), "/");
        assert_eq!(read("key_key.command:key.keyboard.unknown\n"), CommandBinding::Unusable);
        assert_eq!(read("fov:0.0\n"), CommandBinding::Unknown);
    }
}
