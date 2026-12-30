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

/// macOS switches a tap off when its callback is slow or secure input ends, and tells the callback so.
pub fn is_tap_disabled_event(raw_event_type: u32) -> bool {
    const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const TAP_DISABLED_BY_USER_INPUT: u32 = 0xFFFF_FFFF;
    matches!(raw_event_type, TAP_DISABLED_BY_TIMEOUT | TAP_DISABLED_BY_USER_INPUT)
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

// Device-independent bits, set while either key of the pair is held.
const FLAG_SHIFT: u64 = 0x2_0000;
const FLAG_CONTROL: u64 = 0x4_0000;
const FLAG_ALTERNATE: u64 = 0x8_0000;
const FLAG_COMMAND: u64 = 0x10_0000;

/// Held modifiers that `flags` still allows; a release missed while the tap was off would otherwise stick.
fn still_held(held: i32, flags: u64) -> i32 {
    let mut allowed = 0;
    for (flag, pair) in
        [(FLAG_SHIFT, mask::SHIFT), (FLAG_CONTROL, mask::CTRL), (FLAG_ALTERNATE, mask::ALT), (FLAG_COMMAND, mask::META)]
    {
        if flags & flag != 0 {
            allowed |= pair;
        }
    }
    held & allowed
}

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
            self.held = still_held(self.held, flags);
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
        self.held = still_held(self.held, flags);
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
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};

    use core_foundation::base::TCFType;
    use core_foundation::mach_port::CFMachPortRef;
    use core_foundation::runloop::{kCFRunLoopCommonModes, kCFRunLoopDefaultMode, CFRunLoop};
    use core_graphics::event::{
        CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType, CallbackResult, EventField,
    };

    use oxeye_core::health;

    use super::{is_tap_disabled_event, MacEventKind, MacKeyTranslator};
    use crate::hotkey::HotkeyAction;
    use crate::listener::{handle_key, spawn_dispatch, KeyboardListener, KEYBOARD_HOOK};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        fn CGEventTapIsEnabled(tap: CFMachPortRef) -> bool;
    }

    /// macOS announces that it switched the tap off to the tap itself, which can get lost.
    const TAP_CHECK_INTERVAL: Duration = Duration::from_secs(5);

    /// Same contract as [`spawn_rdev_hook`](crate::listener::spawn_rdev_hook). Needs the Input Monitoring permission;
    /// without it the tap cannot be created and `on_error` runs.
    pub fn spawn_mac_hook(
        listener: Arc<Mutex<KeyboardListener>>,
        on_hotkey: impl Fn(HotkeyAction) + Send + 'static,
        on_error: impl FnOnce(String) + Send + 'static,
    ) -> JoinHandle<()> {
        let dispatch = spawn_dispatch(on_hotkey);
        thread::Builder::new()
            .name("keyboard-hook".into())
            .spawn(move || {
                let translator = Mutex::new(MacKeyTranslator::default());
                let tap_port = Arc::new(AtomicUsize::new(0));
                let port_for_callback = tap_port.clone();
                let callback = move |_proxy, event_type: CGEventType, event: &core_graphics::event::CGEvent| {
                    if is_tap_disabled_event(event_type as u32) {
                        let port = port_for_callback.load(Ordering::SeqCst) as CFMachPortRef;
                        if !port.is_null() {
                            // SAFETY: the port belongs to the tap, which lives as long as this run loop.
                            unsafe { CGEventTapEnable(port, true) };
                        }
                        return CallbackResult::Keep;
                    }
                    let kind = match event_type {
                        CGEventType::KeyDown => MacEventKind::KeyDown,
                        CGEventType::KeyUp => MacEventKind::KeyUp,
                        CGEventType::FlagsChanged => MacEventKind::FlagsChanged,
                        _ => return CallbackResult::Keep,
                    };
                    let key_code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as i32;
                    let flags = event.get_flags().bits();
                    // A panic must not unwind into the system's code that called this.
                    health::guarded(|| {
                        let mut translator = translator.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(key_event) = translator.translate(kind, key_code, flags) {
                            for action in handle_key(&listener, key_event) {
                                let _ = dispatch.send(action);
                            }
                        }
                    });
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
                    health::note(KEYBOARD_HOOK, "failed: no Input Monitoring permission");
                    on_error("could not create the event tap, grant Input Monitoring permission".into());
                    return;
                };
                let Ok(source) = tap.mach_port().create_runloop_source(0) else {
                    on_error("could not create the run loop source of the event tap".into());
                    return;
                };
                CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
                tap_port.store(tap.mach_port().as_concrete_TypeRef() as usize, Ordering::SeqCst);
                tap.enable();
                health::note(KEYBOARD_HOOK, "installed");
                log::info!("Keyboard hook installed");
                loop {
                    let started = Instant::now();
                    CFRunLoop::run_in_mode(unsafe { kCFRunLoopDefaultMode }, TAP_CHECK_INTERVAL, false);
                    let port = tap.mach_port().as_concrete_TypeRef();
                    // SAFETY: the port belongs to `tap`, which is alive.
                    if !unsafe { CGEventTapIsEnabled(port) } {
                        log::warn!("macOS had switched the keyboard hook off, switching it on again");
                        health::note(KEYBOARD_HOOK, "installed, was switched off by macOS");
                        unsafe { CGEventTapEnable(port, true) };
                    }
                    if started.elapsed() < Duration::from_millis(100) {
                        // The run loop returned early because it has nothing to wait for.
                        thread::sleep(TAP_CHECK_INTERVAL);
                    }
                }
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
        let ctrl = FLAG_CONTROL | DEVICE_LCTRL;
        let shift = FLAG_SHIFT | DEVICE_RSHIFT;
        let e = t.translate(MacEventKind::FlagsChanged, 59, ctrl).unwrap();
        assert_eq!((e.pressed, e.key, e.modifiers), (true, Key::Control, mask::CTRL_L));
        let e = t.translate(MacEventKind::FlagsChanged, 60, ctrl | shift).unwrap();
        assert_eq!(e.modifiers, mask::CTRL_L | mask::SHIFT_R);
        let e = t.translate(MacEventKind::KeyDown, 0x0F, ctrl | shift).unwrap();
        assert_eq!((e.pressed, e.key), (true, Key::KeyR));
        assert_eq!(e.modifiers, mask::CTRL_L | mask::SHIFT_R);
        let e = t.translate(MacEventKind::FlagsChanged, 59, shift).unwrap();
        assert_eq!((e.pressed, e.modifiers), (false, mask::SHIFT_R));
    }

    #[test]
    fn a_modifier_release_missed_while_the_tap_was_off_does_not_stick() {
        let mut t = MacKeyTranslator::default();
        t.translate(MacEventKind::FlagsChanged, 59, FLAG_CONTROL | DEVICE_LCTRL).unwrap();
        let e = t.translate(MacEventKind::KeyDown, 0x0F, 0).unwrap();
        assert_eq!(e.modifiers, 0);
        t.translate(MacEventKind::FlagsChanged, 59, FLAG_CONTROL | DEVICE_LCTRL).unwrap();
        let e = t.translate(MacEventKind::FlagsChanged, 60, FLAG_SHIFT | DEVICE_RSHIFT).unwrap();
        assert_eq!(e.modifiers, mask::SHIFT_R);
    }

    #[test]
    fn tap_disabled_notifications_are_recognised() {
        assert!(is_tap_disabled_event(0xFFFF_FFFE));
        assert!(is_tap_disabled_event(0xFFFF_FFFF));
        for key_event in [10, 11, 12] {
            assert!(!is_tap_disabled_event(key_event));
        }
    }

    #[test]
    fn plain_and_numpad_keys_map_through_the_java_table() {
        assert_eq!(key_from_mac_code(0x00), Key::KeyA);
        assert_eq!(key_from_mac_code(0x7A), Key::F1);
        assert_eq!(key_from_mac_code(0x52), Key::Numpad0);
        assert_eq!(key_from_mac_code(0xF0), Key::Raw(0xF0));
    }
}
