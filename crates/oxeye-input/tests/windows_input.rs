//! The real Windows clipboard and keyboard hook. Other systems skip this so a test run leaves the user's clipboard alone.
#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use oxeye_input::hotkey::HotkeyBinding;
use oxeye_input::presser::set_clipboard_text;
use oxeye_input::windows_hook::spawn_windows_hook;
use oxeye_input::{ClipboardInput, ClipboardReader, HotkeyAction, KeyboardListener, Platform};

#[test]
fn f3c_text_reaches_the_reader_through_the_system_clipboard() {
    let (_reader, inputs) = ClipboardReader::spawn_system(false);
    let mut clipboard = arboard::Clipboard::new().unwrap();
    for x in [1477.68, 1478.10] {
        let text = format!("/execute in minecraft:overworld run tp @s {x:.2} 70.00 -211.29 -103.76 -31.31");
        set_clipboard_text(&mut clipboard, &text).unwrap();
        match inputs.recv_timeout(Duration::from_secs(10)).expect("an input within 10 s") {
            ClipboardInput::Detailed(position) => assert_eq!(position.x_in_player_dimension, x),
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
}

#[test]
fn the_keyboard_hook_sees_hotkeys_and_f3c() {
    const F3: u8 = 0x72;
    const F13: u8 = 0x7C;
    const KEY_UP: u32 = 2;
    let force_read = Arc::new(AtomicBool::new(false));
    let mut listener = KeyboardListener::new(Platform::Windows, Arc::new(AtomicBool::new(true)), force_read.clone());
    listener.set_passive_hotkeys(vec![(HotkeyAction::Undo, HotkeyBinding { code: F13.into(), modifier: 0 })]);
    let (tx, rx) = mpsc::channel();
    let errors = tx.clone();
    spawn_windows_hook(
        Arc::new(Mutex::new(listener)),
        move |action| tx.send(Ok(action)).unwrap(),
        move |error| errors.send(Err(error)).unwrap(),
    );
    std::thread::sleep(Duration::from_secs(1));
    let key = |vk, flags| {
        // SAFETY: injects a key event; no pointers involved.
        unsafe { keybd_event(vk, 0, flags, 0) };
        std::thread::sleep(Duration::from_millis(50));
    };
    key(F13, 0);
    key(F13, KEY_UP);
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(Ok(HotkeyAction::Undo)));
    key(F3, 0);
    key(b'C', 0);
    key(b'C', KEY_UP);
    key(F3, KEY_UP);
    assert!(force_read.load(Ordering::SeqCst), "F3+C was not seen");
}
