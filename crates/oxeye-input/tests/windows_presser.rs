//! Pressed keys must carry a scan code: Minecraft versions with an older GLFW ignore keys without one.
#![cfg(windows)]

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use oxeye_input::presser::tap;
use oxeye_input::GameKey;

#[link(name = "user32")]
unsafe extern "system" {
    fn SetWindowsHookExW(
        id: i32,
        callback: unsafe extern "system" fn(i32, usize, isize) -> isize,
        module: *mut c_void,
        thread: u32,
    ) -> *mut c_void;
    fn CallNextHookEx(hook: *mut c_void, code: i32, wparam: usize, lparam: isize) -> isize;
    fn PeekMessageW(message: *mut [u64; 8], hwnd: *mut c_void, min: u32, max: u32, remove: u32) -> i32;
}

static SEEN: Mutex<Vec<(u32, bool)>> = Mutex::new(Vec::new());

unsafe extern "system" fn on_key(code: i32, wparam: usize, lparam: isize) -> isize {
    if code == 0 {
        // SAFETY: a KBDLLHOOKSTRUCT, whose second field is the scan code.
        let scan = unsafe { *(lparam as *const u32).add(1) };
        SEEN.lock().unwrap().push((scan, wparam == 0x100));
    }
    // SAFETY: passes the event on.
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

#[test]
fn pressed_keys_carry_their_scan_code() {
    // SAFETY: the callback is static.
    assert!(!unsafe { SetWindowsHookExW(13, on_key, std::ptr::null_mut(), 0) }.is_null());
    let sender = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(500));
        tap(GameKey::from_minecraft("key.keyboard.slash").unwrap())
    });
    let start = Instant::now();
    let expected = [(0x35, true), (0x35, false)];
    while !SEEN.lock().unwrap().ends_with(&expected) {
        assert!(start.elapsed() < Duration::from_secs(10), "seen: {:?}", SEEN.lock().unwrap());
        let mut message = [0u64; 8];
        // SAFETY: the buffer is larger than a MSG; the hook runs while this thread looks for messages.
        unsafe { PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, 1) };
        std::thread::sleep(Duration::from_millis(5));
    }
    sender.join().unwrap().unwrap();
}
