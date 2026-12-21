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

use crate::game_key::GameKey;

pub struct KeyPresser {
    clipboard: arboard::Clipboard,
    open_command: GameKey,
}

const PERMISSIONS: &str = "Check the permissions for simulating input.";

#[cfg(not(windows))]
fn send(key: GameKey, pressed: bool) -> Result<(), String> {
    let event = if pressed { rdev::EventType::KeyPress(key.key) } else { rdev::EventType::KeyRelease(key.key) };
    rdev::simulate(&event).map_err(|e| format!("Could not press a key ({e:?}). {PERMISSIONS}"))
}

/// Not through `rdev`: it sends no scan code, and Minecraft versions with an older GLFW ignore such keys.
#[cfg(windows)]
fn send(key: GameKey, pressed: bool) -> Result<(), String> {
    #[repr(C)]
    struct KeyboardInput {
        vk: u16,
        scan: u16,
        flags: u32,
        time: u32,
        extra_info: usize,
    }
    #[repr(C)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        data: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }
    #[repr(C)]
    union InputData {
        keyboard: std::mem::ManuallyDrop<KeyboardInput>,
        // The largest member, which gives the union the size Windows checks.
        _mouse: std::mem::ManuallyDrop<MouseInput>,
    }
    #[repr(C)]
    struct Input {
        kind: u32,
        data: InputData,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
    }
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_KEYUP: u32 = 2;
    const KEYEVENTF_SCANCODE: u32 = 8;

    let flags = KEYEVENTF_SCANCODE | if pressed { 0 } else { KEYEVENTF_KEYUP };
    let keyboard = KeyboardInput { vk: 0, scan: key.scan, flags, time: 0, extra_info: 0 };
    let input = Input { kind: INPUT_KEYBOARD, data: InputData { keyboard: std::mem::ManuallyDrop::new(keyboard) } };
    // SAFETY: one initialised INPUT with its size.
    if unsafe { SendInput(1, &input, std::mem::size_of::<Input>() as i32) } == 1 {
        Ok(())
    } else {
        Err(format!("Could not press a key ({}). {PERMISSIONS}", std::io::Error::last_os_error()))
    }
}

/// Another program may have the clipboard open at any moment, so this tries for up to a second.
pub fn set_clipboard_text(clipboard: &mut arboard::Clipboard, text: &str) -> Result<(), String> {
    let mut result = Ok(());
    for attempt in 0..20 {
        if attempt > 0 {
            sleep(Duration::from_millis(50));
        }
        result = clipboard.set_text(text);
        if result.is_ok() {
            break;
        }
    }
    result.map_err(|e| format!("Could not set the clipboard: {e}"))
}

/// Presses and releases a key.
pub fn tap(key: GameKey) -> Result<(), String> {
    send(key, true)?;
    send(key, false)
}

impl KeyPresser {
    /// `open_command` is the key bound to Minecraft's "Open Command".
    pub fn new(open_command: GameKey) -> Result<Self, String> {
        let clipboard = arboard::Clipboard::new().map_err(|e| format!("The clipboard is unavailable: {e}"))?;
        Ok(Self { clipboard, open_command })
    }

    /// Puts `text` on the clipboard and pastes it.
    pub fn paste(&mut self, text: &str) -> Result<(), String> {
        set_clipboard_text(&mut self.clipboard, text)?;
        send(GameKey::PASTE_MODIFIER, true)?;
        sleep(Duration::from_millis(50));
        send(GameKey::V, true)?;
        sleep(Duration::from_millis(60));
        send(GameKey::PASTE_MODIFIER, false)?;
        sleep(Duration::from_millis(50));
        send(GameKey::V, false)
    }

    pub fn release_c(&mut self) -> Result<(), String> {
        send(GameKey::C, false)
    }

    pub fn open_command(&mut self) -> Result<(), String> {
        tap(self.open_command)
    }

    pub fn enter(&mut self) -> Result<(), String> {
        tap(GameKey::ENTER)
    }
}
