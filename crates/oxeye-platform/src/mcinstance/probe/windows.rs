//! Windows probe. Uses hand-declared user32/kernel32 bindings instead of the `windows` crate so the module can be
//! type-checked from other hosts with `RUSTFLAGS="--cfg oxeye_check_windows" cargo check`.

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use super::super::provider::{ClientArea, PixelSize};
use super::super::resolve::{
    is_windows_minecraft_window, minecraft_dir_from_jcmd, minecraft_dir_from_windows_args, split_windows_command_line,
    version_from_window_title, windows_library_path,
};
use super::super::tracker::{ForegroundWindow, IdentifiedInstance, PlatformProbe};

type Hwnd = *mut c_void;

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
/// `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` is the pseudo-handle -4.
const PER_MONITOR_AWARE_V2: isize = -4;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetForegroundWindow() -> Hwnd;
    fn GetWindowThreadProcessId(hwnd: Hwnd, process_id: *mut u32) -> u32;
    fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, max_count: i32) -> i32;
    fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn SetThreadDpiAwarenessContext(context: isize) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
    fn QueryFullProcessImageNameW(process: *mut c_void, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQueryInformationProcess(
        process: *mut c_void,
        class: i32,
        info: *mut c_void,
        length: u32,
        return_length: *mut u32,
    ) -> i32;
}

/// `ProcessCommandLineInformation`: Windows 8.1+, needs no more than limited query access.
const PROCESS_COMMAND_LINE_INFORMATION: i32 = 60;

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

#[derive(Default)]
pub struct WindowsProbe {
    windows: HashMap<u32, usize>,
}

fn window_title(hwnd: Hwnd) -> String {
    let mut buf = [0u16; 1024];
    // SAFETY: the buffer is valid for 1024 UTF-16 units.
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn process_image_path(pid: u32) -> Option<String> {
    // SAFETY: plain Win32 calls; the handle is closed on every path.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        (ok != 0).then(|| String::from_utf16_lossy(&buf[..size as usize]))
    }
}

fn process_command_line(pid: u32) -> Option<String> {
    // SAFETY: the buffer is aligned for `UnicodeString`, whose `buffer` points into the same allocation; the handle is
    // closed on every path.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut needed = 0u32;
        NtQueryInformationProcess(handle, PROCESS_COMMAND_LINE_INFORMATION, std::ptr::null_mut(), 0, &mut needed);
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let size = (buf.len() * 8) as u32;
        let info = buf.as_mut_ptr().cast::<c_void>();
        let status = if (size as usize) < size_of::<UnicodeString>() {
            -1
        } else {
            NtQueryInformationProcess(handle, PROCESS_COMMAND_LINE_INFORMATION, info, size, &mut needed)
        };
        CloseHandle(handle);
        if status < 0 {
            return None;
        }
        let text = &*buf.as_ptr().cast::<UnicodeString>();
        if text.buffer.is_null() {
            return None;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(text.buffer, usize::from(text.length) / 2)))
    }
}

/// `jcmd` attaches to the game's JVM, which can take long while it loads.
const JCMD_TIMEOUT: Duration = Duration::from_secs(3);

fn jcmd_command_line(pid: u32) -> Option<String> {
    let mut command = Command::new("jcmd");
    command.arg(pid.to_string()).arg("VM.command_line");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stdout, &mut output);
        let _ = tx.send(output);
    });
    let output = rx.recv_timeout(JCMD_TIMEOUT).ok();
    let _ = child.kill();
    let _ = child.wait();
    Some(String::from_utf8_lossy(&output?).into_owned())
}

fn minecraft_dir(pid: u32) -> Option<PathBuf> {
    let args = split_windows_command_line(&process_command_line(pid).unwrap_or_default());
    if let Some(dir) = minecraft_dir_from_windows_args(&args, Path::is_dir) {
        return Some(dir);
    }
    // Never log the whole command line: it can hold the player's access token.
    log::warn!(
        "Minecraft (pid {pid}): no game directory among {} arguments, natives: {:?}; trying jcmd",
        args.len(),
        windows_library_path(&args)
    );
    minecraft_dir_from_jcmd(&jcmd_command_line(pid)?, Path::is_dir)
}

impl PlatformProbe for WindowsProbe {
    fn foreground(&mut self) -> Option<ForegroundWindow> {
        // SAFETY: plain Win32 calls with a handle we just obtained.
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            self.windows.insert(pid, hwnd as usize);
            Some(ForegroundWindow { pid, title: Some(window_title(hwnd)) })
        }
    }

    fn identify(&mut self, window: &ForegroundWindow) -> Option<IdentifiedInstance> {
        let title = window.title.as_deref()?;
        if !title.starts_with("Minecraft") {
            return None;
        }
        let Some(exe) = process_image_path(window.pid) else {
            log::warn!("{title:?} (pid {}) can't be opened; is Minecraft running as administrator?", window.pid);
            return None;
        };
        if !is_windows_minecraft_window(title, &exe) {
            log::info!("{title:?} is not Minecraft: it runs in {exe}");
            return None;
        }
        let Some(minecraft_dir) = minecraft_dir(window.pid) else {
            log::warn!("{title:?} (pid {}): the game directory was not found", window.pid);
            return None;
        };
        Some(IdentifiedInstance { minecraft_dir, version: version_from_window_title(title) })
    }

    fn client_area_px(&mut self, pid: u32) -> Option<ClientArea> {
        let hwnd = *self.windows.get(&pid)? as Hwnd;
        // SAFETY: GetClientRect only writes into `rect`. Coordinates of another process's window are scaled to the
        // calling thread's DPI awareness, so the thread is made per-monitor aware for the call and restored after.
        unsafe {
            if IsWindow(hwnd) == 0 {
                return None;
            }
            let previous = SetThreadDpiAwarenessContext(PER_MONITOR_AWARE_V2);
            let mut rect = Rect::default();
            let ok = GetClientRect(hwnd, &mut rect);
            if previous != 0 {
                SetThreadDpiAwarenessContext(previous);
            }
            (ok != 0).then(|| ClientArea {
                size: PixelSize {
                    width: (rect.right - rect.left).max(0) as u32,
                    height: (rect.bottom - rect.top).max(0) as u32,
                },
                exact: true,
            })
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reads_the_command_line_of_a_running_process() {
        let mut child =
            Command::new("ping").args(["-n", "30", "127.0.0.1", "-w", "1000"]).stdout(Stdio::null()).spawn().unwrap();
        let line = process_command_line(child.id());
        let _ = child.kill();
        let _ = child.wait();
        let args = split_windows_command_line(&line.expect("a command line"));
        assert_eq!(args[1..], ["-n", "30", "127.0.0.1", "-w", "1000"]);
    }
}
