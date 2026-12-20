//! Passive keyboard hook for macOS. `rdev` turns every key into a string through the Text Services Manager, which
//! aborts the process when it runs off the main queue, so macOS uses a listen-only `CGEventTap` that reads just the
//! virtual key code and the modifier flags instead.

use crate::hotkey::{mask, KEY_LOCATION_NUMPAD};
use crate::keys::Key;
use crate::listener::KeyEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacEventKind {
    KeyDown,
    KeyUp,
    FlagsChanged,
}

// Device-dependent bits of `CGEventFlags`, which tell the left and right modifier keys apart.
const DEVICE_LCTRL: u64 = 0x1;
const DEVICE_LSHIFT: u64 = 0x2;
const DEVICE_RSHIFT: u64 = 0x4;
const DEVICE_LCMD: u64 = 0x8;
const DEVICE_RCMD: u64 = 0x10;
const DEVICE_LALT: u64 = 0x20;
const DEVICE_RALT: u64 = 0x40;
const DEVICE_RCTRL: u64 = 0x2000;

/// Modifier virtual key codes: the key, the held-modifier bit it sets and its device flag.
const MODIFIER_KEYS: [(i32, i32, u64, Key); 8] = [
    (56, mask::SHIFT_L, DEVICE_LSHIFT, Key::Shift),
    (60, mask::SHIFT_R, DEVICE_RSHIFT, Key::Shift),
    (59, mask::CTRL_L, DEVICE_LCTRL, Key::Control),
    (62, mask::CTRL_R, DEVICE_RCTRL, Key::Control),
    (58, mask::ALT_L, DEVICE_LALT, Key::Alt),
    (61, mask::ALT_R, DEVICE_RALT, Key::Alt),
    (55, mask::META_L, DEVICE_LCMD, Key::Meta),
    (54, mask::META_R, DEVICE_RCMD, Key::Meta),
];

/// Turns raw event-tap data into [`KeyEvent`]s, tracking held modifiers.
#[derive(Debug, Default)]
pub struct MacKeyTranslator {
    held: i32,
}

impl MacKeyTranslator {
    pub fn translate(&mut self, kind: MacEventKind, key_code: i32, flags: u64) -> Option<KeyEvent> {
        if let Some(&(_, bit, device_flag, key)) = MODIFIER_KEYS.iter().find(|(code, ..)| *code == key_code) {
            if kind != MacEventKind::FlagsChanged {
                return None;
            }
            let pressed = flags & device_flag != 0;
            if pressed {
                self.held |= bit;
            } else {
                self.held &= !bit;
            }
            return Some(KeyEvent { pressed, key, modifiers: self.held });
        }
        let pressed = match kind {
            MacEventKind::KeyDown => true,
            MacEventKind::KeyUp => false,
            MacEventKind::FlagsChanged => return None,
        };
        Some(KeyEvent { pressed, key: key_from_mac_code(key_code), modifiers: self.held })
    }
}

/// `KeyConverter.convertRawMacKeyCode` followed by the lookup of the JNativeHook code.
pub fn key_from_mac_code(key_code: i32) -> Key {
    let native = crate::hotkey::convert_raw_mac_key_code(key_code);
    if native == key_code {
        return Key::Raw(key_code);
    }
    Key::from_native(native & 0xFFFF, (native >> 16) == KEY_LOCATION_NUMPAD)
}

#[cfg(target_os = "macos")]
pub use tap::spawn_mac_hook;

#[cfg(target_os = "macos")]
mod tap {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};

    use core_foundation::runloop::{kCFRunLoopCommonModes, CFRunLoop};
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType, CallbackResult, EventField,
    };

    use super::{MacEventKind, MacKeyTranslator};
    use crate::hotkey::HotkeyAction;
    use crate::listener::KeyboardListener;

    /// Same contract as [`spawn_rdev_hook`](crate::listener::spawn_rdev_hook). Needs the Input Monitoring permission;
    /// without it the tap cannot be created and `on_error` runs.
    pub fn spawn_mac_hook(
        listener: Arc<Mutex<KeyboardListener>>,
        on_hotkey: impl Fn(HotkeyAction) + Send + 'static,
        on_error: impl FnOnce(String) + Send + 'static,
    ) -> JoinHandle<()> {
        // The tap thread must stay fast or macOS disables the tap, so hotkeys are handled on another thread.
        let (tx, rx) = mpsc::channel::<HotkeyAction>();
        thread::Builder::new()
            .name("hotkey-dispatch".into())
            .spawn(move || {
                for action in rx {
                    on_hotkey(action);
                }
            })
            .expect("failed to spawn the hotkey dispatch thread");
        thread::Builder::new()
            .name("keyboard-hook".into())
            .spawn(move || {
                let translator = Mutex::new(MacKeyTranslator::default());
                let callback = move |_proxy, event_type: CGEventType, event: &core_graphics::event::CGEvent| {
                    let kind = match event_type {
                        CGEventType::KeyDown => MacEventKind::KeyDown,
                        CGEventType::KeyUp => MacEventKind::KeyUp,
                        CGEventType::FlagsChanged => MacEventKind::FlagsChanged,
                        _ => return CallbackResult::Keep,
                    };
                    let key_code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as i32;
                    let translated =
                        translator.lock().ok().and_then(|mut t| t.translate(kind, key_code, event.get_flags().bits()));
                    if let Some(key_event) = translated {
                        let triggered = listener.lock().map(|mut l| l.on_key_event(key_event)).unwrap_or_default();
                        for action in triggered {
                            let _ = tx.send(action);
                        }
                    }
                    CallbackResult::Keep
                };
                let tap = CGEventTap::new(
                    CGEventTapLocation::Session,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::ListenOnly,
                    vec![CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged],
                    callback,
                );
                let Ok(tap) = tap else {
                    on_error("could not create the event tap, grant Input Monitoring permission".into());
                    return;
                };
                let Ok(source) = tap.mach_port().create_runloop_source(0) else {
                    on_error("could not create the run loop source of the event tap".into());
                    return;
                };
                CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
                tap.enable();
                CFRunLoop::run_current();
            })
            .expect("failed to spawn the keyboard hook thread")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_are_tracked_per_side() {
        let mut t = MacKeyTranslator::default();
        let e = t.translate(MacEventKind::FlagsChanged, 59, DEVICE_LCTRL).unwrap();
        assert_eq!((e.pressed, e.key, e.modifiers), (true, Key::Control, mask::CTRL_L));
        let e = t.translate(MacEventKind::FlagsChanged, 60, DEVICE_LCTRL | DEVICE_RSHIFT).unwrap();
        assert_eq!(e.modifiers, mask::CTRL_L | mask::SHIFT_R);
        let e = t.translate(MacEventKind::KeyDown, 0x0F, 0).unwrap();
        assert_eq!((e.pressed, e.key), (true, Key::KeyR));
        assert_eq!(e.modifiers, mask::CTRL_L | mask::SHIFT_R);
        let e = t.translate(MacEventKind::FlagsChanged, 59, DEVICE_RSHIFT).unwrap();
        assert_eq!((e.pressed, e.modifiers), (false, mask::SHIFT_R));
    }

    #[test]
    fn plain_and_numpad_keys_map_through_the_java_table() {
        assert_eq!(key_from_mac_code(0x00), Key::KeyA);
        assert_eq!(key_from_mac_code(0x7A), Key::F1);
        assert_eq!(key_from_mac_code(0x52), Key::Numpad0);
        assert_eq!(key_from_mac_code(0xF0), Key::Raw(0xF0));
    }
}
