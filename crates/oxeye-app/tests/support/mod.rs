//! The real app without a window or a system: fake clipboard, keyboard and Minecraft instance feed the same threads
//! that `main` starts.
#![allow(dead_code)]

pub mod layout;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use oxeye_app::core::Core;
use oxeye_app::input::{self, hotkey_binding, hotkey_fields, lock, SharedCore, Sources, WindowRequests};
use oxeye_app::publish::StatePublisher;
use oxeye_core::model::ModelState;
use oxeye_core::preferences::Preferences;
use oxeye_input::listener::{handle_key, spawn_dispatch, KeyEvent};
use oxeye_input::watcher::ClipboardTextSource;
use oxeye_input::{ClipboardReader, HotkeyAction, HotkeyBinding, Key, KeyPress, KeyboardListener, Platform};
use oxeye_platform::mcinstance::{
    ActiveInstanceProvider, ClientArea, FakeActiveInstanceProvider, InstanceEvent, MinecraftInstance, WorldFile,
};
use oxeye_platform::savestate::SaveStateFile;

const PATIENCE: Duration = Duration::from_secs(5);

/// The hotkeys the fixture binds, one letter each.
pub const HOTKEYS: [(HotkeyAction, Key); 6] = [
    (HotkeyAction::Reset, Key::KeyR),
    (HotkeyAction::Undo, Key::KeyU),
    (HotkeyAction::Redo, Key::KeyY),
    (HotkeyAction::Increment, Key::KeyI),
    (HotkeyAction::Decrement, Key::KeyD),
    (HotkeyAction::Lock, Key::KeyL),
];

/// Things that can go wrong, each switched on by a test.
#[derive(Default)]
pub struct Failures {
    pub clipboard: AtomicBool,
    pub publisher: AtomicBool,
    pub window_size: AtomicBool,
    pub instance_poll: AtomicBool,
}

impl Failures {
    fn check(flag: &AtomicBool, what: &str) {
        if flag.load(Ordering::SeqCst) {
            panic!("{what} failed, as the test asked");
        }
    }

    pub fn set_all(&self, on: bool) {
        for flag in [&self.clipboard, &self.publisher, &self.window_size, &self.instance_poll] {
            flag.store(on, Ordering::SeqCst);
        }
    }
}

struct FakeClipboard(Arc<Mutex<String>>, Arc<Failures>);

impl ClipboardTextSource for FakeClipboard {
    fn get_text(&mut self) -> Option<String> {
        Failures::check(&self.1.clipboard, "the clipboard");
        Some(self.0.lock().unwrap().clone())
    }
}

struct SharedProvider(Arc<Mutex<FakeActiveInstanceProvider>>, Arc<Failures>, Option<MinecraftInstance>);

impl ActiveInstanceProvider for SharedProvider {
    fn poll(&mut self) -> Vec<InstanceEvent> {
        Failures::check(&self.1.instance_poll, "the instance detection");
        let mut fake = self.0.lock().unwrap();
        let events = fake.poll();
        self.2 = fake.instance.clone();
        events
    }
    fn active_instance(&self) -> Option<&MinecraftInstance> {
        self.2.as_ref()
    }
    fn active_world(&self) -> Option<&WorldFile> {
        None
    }
    fn supports_reading_active_world(&self) -> bool {
        true
    }
    fn client_area_px(&mut self) -> Option<ClientArea> {
        Failures::check(&self.1.window_size, "reading the window size");
        None
    }
}

struct FailingPublisher(Arc<Failures>);

impl StatePublisher for FailingPublisher {
    fn publish(&mut self, _model: &ModelState) {
        Failures::check(&self.0.publisher, "a publisher");
    }
}

pub struct TestApp {
    pub core: SharedCore,
    pub failures: Arc<Failures>,
    pub requests: Arc<WindowRequests>,
    clipboard: Arc<Mutex<String>>,
    provider: Arc<Mutex<FakeActiveInstanceProvider>>,
    listener: Arc<Mutex<KeyboardListener>>,
    hotkeys: Sender<HotkeyAction>,
    copies: u32,
    dir: tempfile::TempDir,
}

pub fn test_preferences() -> Preferences {
    let mut preferences = Preferences { check_for_updates: false, language: "en-US".into(), ..Preferences::default() };
    for (action, key) in HOTKEYS {
        let binding = HotkeyBinding::from_press(KeyPress { key, modifiers: 0 }, Platform::current());
        let (code, modifier) = hotkey_fields(&mut preferences, action);
        (*code, *modifier) = (binding.code, binding.modifier);
    }
    preferences
}

impl TestApp {
    pub fn start(preferences: Preferences) -> Self {
        Self::start_polling_every(oxeye_input::watcher::POLL_INTERVAL, preferences)
    }

    pub fn start_polling_every(interval: Duration, preferences: Preferences) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let state = SaveStateFile::at(dir.path().join("state.json"));
        let core = Arc::new(Mutex::new(Core::new(preferences.clone(), None, state, Box::new(|| {}))));
        let failures = Arc::new(Failures::default());
        let clipboard = Arc::new(Mutex::new(String::new()));
        let provider = Arc::new(Mutex::new(FakeActiveInstanceProvider::new()));
        let hook = Arc::new(Mutex::new(None));

        let sources = Sources {
            provider: Box::new(SharedProvider(provider.clone(), failures.clone(), None)),
            instance_poll_interval: Duration::from_millis(5),
            clipboard: {
                let (clipboard, failures) = (clipboard.clone(), failures.clone());
                Box::new(move |alt| {
                    let open = move || Some(FakeClipboard(clipboard.clone(), failures.clone()));
                    ClipboardReader::spawn_polling_every(interval, open, alt)
                })
            },
            hook: {
                let hook = hook.clone();
                Box::new(move |listener, on_hotkey, _on_error| {
                    *hook.lock().unwrap() = Some((listener, spawn_dispatch(on_hotkey)));
                })
            },
        };
        let requests = Arc::new(WindowRequests::default());
        let handles = input::start(sources, &core, &preferences, &requests, || {});
        lock(&core).set_input(handles);
        lock(&core).add_publisher(Box::new(FailingPublisher(failures.clone())));
        let (listener, hotkeys) = hook.lock().unwrap().take().unwrap();
        Self { core, failures, requests, clipboard, provider, listener, hotkeys, copies: 0, dir }
    }

    pub fn core(&self) -> MutexGuard<'_, Core> {
        lock(&self.core)
    }

    pub fn dir(&self) -> &Path {
        self.dir.path()
    }

    pub fn throws(&self) -> usize {
        self.core().model().throws().len()
    }

    pub fn copy(&self, text: &str) {
        *self.clipboard.lock().unwrap() = text.to_owned();
    }

    /// F3+C at a spot nobody measured from yet, looking at the stronghold in chunk (92, -13).
    pub fn f3c(&mut self) {
        self.copies += 1;
        let (x, z) = (f64::from(self.copies % 400), f64::from(self.copies % 370) - 100.0);
        let angle = -f64::atan2(92.0 * 16.0 + 8.0 - x, -13.0 * 16.0 + 8.0 - z).to_degrees();
        self.copy(&format!("/execute in minecraft:overworld run tp @s {x:.2} 70.00 {z:.2} {angle:.2} -31.31"));
        self.key(Key::F3, true);
        self.press(Key::KeyC);
        self.key(Key::F3, false);
    }

    /// Presses and releases a key the way the hooks report it.
    pub fn press(&self, key: Key) {
        self.key(key, true);
        self.key(key, false);
    }

    fn key(&self, key: Key, pressed: bool) {
        for action in handle_key(&self.listener, KeyEvent { pressed, key, modifiers: 0 }) {
            let _ = self.hotkeys.send(action);
        }
    }

    pub fn hotkey(&self, action: HotkeyAction) {
        let binding = hotkey_binding(self.core().model().preferences(), action);
        self.press(binding.key(Platform::current()).expect("the hotkey is bound"));
    }

    pub fn focus_instance(&self, name: &str, world: Option<&str>) {
        let instance = MinecraftInstance::new(self.dir().join(name));
        let file = WorldFile::new(instance.clone(), world.map(str::to_owned));
        let events = vec![InstanceEvent::ActiveInstanceChanged(instance), InstanceEvent::ActiveWorldChanged(file)];
        self.provider.lock().unwrap().queue_poll(events);
    }

    /// Makes the next lock of the keyboard listener find it poisoned.
    pub fn poison_listener(&self) {
        let listener = self.listener.clone();
        let _ = std::thread::spawn(move || {
            let _guard = listener.lock();
            panic!("poisoning the listener, as the test asked");
        })
        .join();
    }

    pub fn wait_until(&self, what: &str, condition: impl Fn(&Core) -> bool) {
        let start = Instant::now();
        while !condition(&self.core()) {
            assert!(start.elapsed() < PATIENCE, "timed out waiting: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Every input still has its effect.
    pub fn assert_inputs_work(&mut self, when: &str) {
        self.hotkey(HotkeyAction::Reset);
        self.wait_until(&format!("the reset hotkey {when}"), |c| c.model().throws().is_empty());
        self.f3c();
        self.wait_until(&format!("F3+C {when}"), |c| c.model().throws().len() == 1);
        self.hotkey(HotkeyAction::Increment);
        self.wait_until(&format!("the +0.01 hotkey {when}"), |c| {
            c.model().throws().first().is_some_and(|t| t.correction_increments == 1)
        });
        let name = format!("instance-{}", self.copies);
        self.focus_instance(&name, None);
        self.wait_until(&format!("an instance switch {when}"), |c| {
            c.input_status().instance.as_ref().is_some_and(|dir| dir.ends_with(&name))
        });
    }
}
