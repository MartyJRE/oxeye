//! Port of `KeyPresser`: types commands into Minecraft for the calibrator by pressing keys through the OS.
//!
//! Permissions per OS:
//! - macOS: the app (or the terminal it was started from) must be allowed under System Settings > Privacy & Security >
//!   Accessibility, otherwise the key events are silently dropped.
//! - Windows: works as long as Minecraft is not running as administrator; if it is, oxeye has to run as
//!   administrator too.
//! - Linux: X11 only (XTest). There is no equivalent on Wayland.

use std::thread::sleep;
use std::time::Duration;

use rdev::{EventType, Key as RKey};

pub struct KeyPresser {
    clipboard: arboard::Clipboard,
    control: RKey,
}

fn press_error(error: rdev::SimulateError) -> String {
    format!("Could not press a key ({error:?}). Check the permissions for simulating input.")
}

impl KeyPresser {
    pub fn new() -> Result<Self, String> {
        let clipboard = arboard::Clipboard::new().map_err(|e| format!("The clipboard is unavailable: {e}"))?;
        // Paste is Cmd+V on macOS and Ctrl+V elsewhere.
        let control = if cfg!(target_os = "macos") { RKey::MetaLeft } else { RKey::ControlLeft };
        Ok(Self { clipboard, control })
    }

    fn event(event_type: EventType) -> Result<(), String> {
        rdev::simulate(&event_type).map_err(press_error)
    }

    fn down(key: RKey) -> Result<(), String> {
        Self::event(EventType::KeyPress(key))
    }

    fn up(key: RKey) -> Result<(), String> {
        Self::event(EventType::KeyRelease(key))
    }

    fn tap(key: RKey) -> Result<(), String> {
        Self::down(key)?;
        Self::up(key)
    }

    /// Puts `text` on the clipboard and pastes it.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        self.clipboard.set_text(text).map_err(|e| format!("Could not set the clipboard: {e}"))?;
        Self::down(self.control)?;
        sleep(Duration::from_millis(50));
        Self::down(RKey::KeyV)?;
        sleep(Duration::from_millis(60));
        Self::up(self.control)?;
        sleep(Duration::from_millis(50));
        Self::up(RKey::KeyV)
    }

    pub fn release_c(&mut self) -> Result<(), String> {
        Self::up(RKey::KeyC)
    }

    /// Minecraft's "open command" key, which the calibrator asks the user to bind to K.
    pub fn open_command(&mut self) -> Result<(), String> {
        Self::tap(RKey::KeyK)
    }

    pub fn enter(&mut self) -> Result<(), String> {
        Self::tap(RKey::Return)
    }
}
