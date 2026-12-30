//! Passive keyboard hook for Windows. `rdev` looks up a name for every key by attaching to the focused window's input
//! thread, which resets that thread's key state and disturbs dead keys, and it hooks the mouse as well. This hook reads
//! just the virtual-key code.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::hotkey::mask;
use crate::keys::Key;
use crate::listener::KeyEvent;

/// Longest time the keyboard is held, in case nobody lets go of it. Typing the teleport commands takes about 2 s.
const MAX_HOLD: Duration = Duration::from_secs(5);

static HELD_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

/// While the calibration types commands, keys the player presses would end up in the chat and break the command, so the
/// Windows hook keeps them from the game. oxeye's own hotkeys still work. Without effect on other systems.
pub fn hold_keyboard(hold: bool) {
    *HELD_UNTIL.lock().unwrap_or_else(PoisonError::into_inner) = hold.then(|| Instant::now() + MAX_HOLD);
}

/// Releases always pass, so that no key gets stuck, and so do the keys oxeye itself presses.
#[cfg_attr(not(windows), allow(dead_code))]
fn swallows(pressed: bool, injected: bool) -> bool {
    let held_until = *HELD_UNTIL.lock().unwrap_or_else(PoisonError::into_inner);
    pressed && !injected && held_until.is_some_and(|until| Instant::now() < until)
}

/// Modifier virtual-key codes with the held-modifier bit they set.
const MODIFIER_KEYS: [(u32, i32, Key); 8] = [
    (0xA0, mask::SHIFT_L, Key::Shift),
    (0xA1, mask::SHIFT_R, Key::Shift),
    (0xA2, mask::CTRL_L, Key::Control),
    (0xA3, mask::CTRL_R, Key::Control),
    (0xA4, mask::ALT_L, Key::Alt),
    (0xA5, mask::ALT_R, Key::Alt),
    (0x5B, mask::META_L, Key::Meta),
    (0x5C, mask::META_R, Key::Meta),
];

/// Turns virtual-key codes into [`KeyEvent`]s, tracking held modifiers.
#[derive(Debug, Default)]
pub struct WindowsKeyTranslator {
    held: i32,
}

impl WindowsKeyTranslator {
    pub fn translate(&mut self, vk: u32, pressed: bool) -> KeyEvent {
        let modifier = MODIFIER_KEYS.iter().find(|(code, ..)| *code == vk);
        if let Some((_, bit, _)) = modifier {
            if pressed {
                self.held |= bit;
            } else {
                self.held &= !bit;
            }
        }
        let key = modifier.map_or_else(|| Key::from_windows_vk(vk as i32), |(.., key)| *key);
        KeyEvent { pressed, key, modifiers: self.held }
    }
}

#[cfg(windows)]
pub use hook::spawn_windows_hook;

#[cfg(windows)]
mod hook {
    use std::ffi::c_void;
    use std::sync::mpsc::Sender;
    use std::sync::{Arc, Mutex, OnceLock, PoisonError};
    use std::thread::{self, JoinHandle};

    use oxeye_core::health;

    use super::{swallows, WindowsKeyTranslator};
    use crate::hotkey::HotkeyAction;
    use crate::listener::{handle_key, spawn_dispatch, KeyboardListener, KEYBOARD_HOOK};

    #[repr(C)]
    struct KeyboardHookEvent {
        vk_code: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct Message {
        hwnd: usize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        x: i32,
        y: i32,
        private: u32,
    }

    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowsHookExW(id: i32, callback: HookProc, module: *mut c_void, thread: u32) -> *mut c_void;
        fn CallNextHookEx(hook: *mut c_void, code: i32, wparam: usize, lparam: isize) -> isize;
        fn UnhookWindowsHookEx(hook: *mut c_void) -> i32;
        fn SetTimer(hwnd: *mut c_void, id: usize, milliseconds: u32, callback: *const c_void) -> usize;
        fn GetMessageW(message: *mut Message, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn SetThreadPriority(thread: *mut c_void, priority: i32) -> i32;
    }

    const REINSTALL_INTERVAL_MS: u32 = 10_000;
    const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;
    const WM_TIMER: u32 = 0x113;
    const WH_KEYBOARD_LL: i32 = 13;
    const LLKHF_INJECTED: u32 = 0x10;
    const WM_KEYDOWN: usize = 0x100;
    const WM_KEYUP: usize = 0x101;
    const WM_SYSKEYDOWN: usize = 0x104;
    const WM_SYSKEYUP: usize = 0x105;

    struct HookState {
        listener: Arc<Mutex<KeyboardListener>>,
        translator: Mutex<WindowsKeyTranslator>,
        triggered: Sender<HotkeyAction>,
    }

    static STATE: OnceLock<HookState> = OnceLock::new();

    impl HookState {
        fn on_key(&self, vk: u32, pressed: bool) {
            let event = self.translator.lock().unwrap_or_else(PoisonError::into_inner).translate(vk, pressed);
            for action in handle_key(&self.listener, event) {
                let _ = self.triggered.send(action);
            }
        }
    }

    unsafe extern "system" fn on_hook(code: i32, wparam: usize, lparam: isize) -> isize {
        let pressed = match wparam {
            WM_KEYDOWN | WM_SYSKEYDOWN => Some(true),
            WM_KEYUP | WM_SYSKEYUP => Some(false),
            _ => None,
        };
        if let (0, Some(pressed), Some(state)) = (code, pressed, STATE.get()) {
            // SAFETY: for these messages Windows passes a valid KBDLLHOOKSTRUCT.
            let (vk, flags) = unsafe {
                let event = &*(lparam as *const KeyboardHookEvent);
                (event.vk_code, event.flags)
            };
            // A panic must not unwind into Windows.
            health::guarded(|| state.on_key(vk, pressed));
            if swallows(pressed, flags & LLKHF_INJECTED != 0) {
                return 1;
            }
        }
        // SAFETY: passes the event on; the hook handle is ignored since Windows NT.
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    }

    fn install() -> std::io::Result<*mut c_void> {
        // SAFETY: the callback lives as long as the process; low-level hooks need no module handle.
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, on_hook, std::ptr::null_mut(), 0) };
        if hook.is_null() {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(hook)
        }
    }

    /// Same contract as [`spawn_rdev_hook`](crate::listener::spawn_rdev_hook); call it once per process.
    pub fn spawn_windows_hook(
        listener: Arc<Mutex<KeyboardListener>>,
        on_hotkey: impl Fn(HotkeyAction) + Send + 'static,
        on_error: impl FnOnce(String) + Send + 'static,
    ) -> JoinHandle<()> {
        let triggered = spawn_dispatch(on_hotkey);
        thread::Builder::new()
            .name("keyboard-hook".into())
            .spawn(move || {
                let state = HookState { listener, translator: Mutex::default(), triggered };
                if STATE.set(state).is_err() {
                    on_error("the keyboard hook is already installed".into());
                    return;
                }
                // Windows drops a hook that does not answer in time, which happens while the game uses every core.
                // SAFETY: the pseudo handle of the current thread is always valid.
                unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
                let mut hook = match install() {
                    Ok(hook) => hook,
                    Err(e) => {
                        health::note(KEYBOARD_HOOK, format!("failed: {e}"));
                        on_error(e.to_string());
                        return;
                    }
                };
                health::note(KEYBOARD_HOOK, "installed");
                log::info!("Keyboard hook installed");
                // SAFETY: a thread timer without a callback; it posts WM_TIMER to this thread.
                unsafe { SetTimer(std::ptr::null_mut(), 0, REINSTALL_INTERVAL_MS, std::ptr::null()) };
                let mut message = Message::default();
                // SAFETY: `message` outlives the call. The hook is called while this thread waits for messages.
                while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
                    if message.message != WM_TIMER {
                        continue;
                    }
                    // Windows does not tell when it dropped the hook. No key can arrive between these two calls, since
                    // the hooks only run while this thread waits for messages.
                    match install() {
                        Ok(new) => {
                            // SAFETY: `hook` came from SetWindowsHookExW and is not used again.
                            unsafe { UnhookWindowsHookEx(hook) };
                            hook = new;
                        }
                        Err(e) => log::warn!("The keyboard hook could not be renewed: {e}"),
                    }
                }
                health::note(KEYBOARD_HOOK, "ended");
                log::error!("The keyboard hook ended, hotkeys will not work");
            })
            .expect("failed to spawn the keyboard hook thread")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_players_key_presses_are_held_back_while_typing() {
        assert!(!swallows(true, false));
        hold_keyboard(true);
        assert!(swallows(true, false));
        assert!(!swallows(true, true), "oxeye's own keys");
        assert!(!swallows(false, false), "releases");
        hold_keyboard(false);
        assert!(!swallows(true, false));
    }

    #[test]
    fn keys_and_modifiers_translate_per_side() {
        let mut t = WindowsKeyTranslator::default();
        assert_eq!(t.translate(0xA2, true), KeyEvent { pressed: true, key: Key::Control, modifiers: mask::CTRL_L });
        assert_eq!(t.translate(0x72, true), KeyEvent { pressed: true, key: Key::F3, modifiers: mask::CTRL_L });
        assert_eq!(t.translate(0xA2, false), KeyEvent { pressed: false, key: Key::Control, modifiers: 0 });
        assert_eq!(t.translate(0x43, true).key, Key::KeyC);
        assert_eq!(t.translate(0x6B, true).key, Key::Raw(0x6B), "numpad + keeps the code Java stores");
    }
}
