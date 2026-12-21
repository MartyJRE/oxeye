//! macOS probe: CoreGraphics window list for the frontmost window, `sysctl(KERN_PROCARGS2)` for the JVM arguments.

use std::path::Path;

use super::super::resolve::{minecraft_dir_from_args, version_from_args};
use super::super::tracker::IdentifiedInstance;

/// Parses a `KERN_PROCARGS2` buffer: `argc` (i32), the executable path, NUL padding, then `argc` NUL-terminated
/// arguments. `None` if the buffer is truncated.
pub(super) fn parse_procargs(buf: &[u8]) -> Option<Vec<String>> {
    let argc = i32::from_ne_bytes(buf.get(..4)?.try_into().ok()?);
    let mut pos = 4;
    while *buf.get(pos)? != 0 {
        pos += 1;
    }
    while pos < buf.len() && buf[pos] == 0 {
        pos += 1;
    }
    if pos >= buf.len() {
        return None;
    }
    let mut args = Vec::new();
    for _ in 0..argc.max(0) {
        let start = pos;
        while *buf.get(pos)? != 0 {
            pos += 1;
        }
        args.push(String::from_utf8_lossy(&buf[start..pos]).into_owned());
        pos += 1;
    }
    Some(args)
}

pub(super) fn is_java_executable(path: &str) -> bool {
    let path = path.trim().to_lowercase();
    path.ends_with("/java") || path == "java"
}

pub(super) fn identify_from_args(args: &[String]) -> Option<IdentifiedInstance> {
    let minecraft_dir = minecraft_dir_from_args(args, Path::is_dir).filter(|d| !d.as_os_str().is_empty())?;
    Some(IdentifiedInstance { minecraft_dir, version: version_from_args(args) })
}

/// Title bar height in points of a regular (non-full-screen) macOS window.
pub(super) const TITLE_BAR_POINTS: f64 = 28.0;

pub(super) fn client_area_from_window(
    window_points: (f64, f64),
    display_points: (f64, f64),
    backing_scale: f64,
) -> (u32, u32, bool) {
    // A titled window can't be as tall as its display, so a window that is must have no title bar: full screen,
    // or the borderless tall window of a resizing tool.
    let fullscreen = window_points.1 >= display_points.1 - 1.0;
    let height = if fullscreen { window_points.1 } else { window_points.1 - TITLE_BAR_POINTS };
    ((window_points.0 * backing_scale).round() as u32, (height.max(0.0) * backing_scale).round() as u32, fullscreen)
}

#[cfg(target_os = "macos")]
pub(super) use imp::MacProbe;

#[cfg(target_os = "macos")]
mod imp {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::display::CGDisplay;
    use core_graphics::geometry::CGRect;
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
        kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };

    use super::*;
    use crate::mcinstance::provider::{ClientArea, PixelSize};
    use crate::mcinstance::tracker::{ForegroundWindow, PlatformProbe};

    pub struct MacProbe;

    impl MacProbe {
        pub fn new() -> Self {
            MacProbe
        }
    }

    struct WindowInfo {
        pid: u32,
        layer: i64,
        bounds: Option<CGRect>,
    }

    /// Windows of all processes, front to back.
    fn on_screen_windows() -> Vec<WindowInfo> {
        let Some(list) =
            copy_window_info(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID)
        else {
            return Vec::new();
        };
        let (pid_key, layer_key, bounds_key) = unsafe {
            (
                CFString::wrap_under_get_rule(kCGWindowOwnerPID),
                CFString::wrap_under_get_rule(kCGWindowLayer),
                CFString::wrap_under_get_rule(kCGWindowBounds),
            )
        };
        let mut out = Vec::new();
        for item in list.iter() {
            let dict: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_get_rule(*item as CFDictionaryRef) };
            let number =
                |key: &CFString| dict.find(key).and_then(|v| v.downcast::<CFNumber>()).and_then(|n| n.to_i64());
            let (Some(pid), Some(layer)) = (number(&pid_key), number(&layer_key)) else { continue };
            let bounds = dict
                .find(&bounds_key)
                .and_then(|v| v.downcast::<CFDictionary>())
                .and_then(|d| CGRect::from_dict_representation(&d));
            out.push(WindowInfo { pid: pid as u32, layer, bounds });
        }
        out
    }

    fn process_args(pid: u32) -> Option<Vec<String>> {
        let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as libc::c_int];
        let mut size: libc::size_t = 0;
        let null = std::ptr::null_mut();
        // SAFETY: standard two-call sysctl pattern; the buffer is sized by the first call.
        unsafe {
            if libc::sysctl(mib.as_mut_ptr(), 3, null, &mut size, null, 0) != 0 || size == 0 || size > i32::MAX as usize
            {
                return None;
            }
            let mut buf = vec![0u8; size];
            if libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr().cast(), &mut size, null, 0) != 0 {
                return None;
            }
            buf.truncate(size);
            parse_procargs(&buf)
        }
    }

    fn executable_path(pid: u32) -> Option<String> {
        let mut buf = vec![0u8; 4096];
        // SAFETY: the buffer is valid for the stated length.
        let len = unsafe { libc::proc_pidpath(pid as libc::c_int, buf.as_mut_ptr().cast(), buf.len() as u32) };
        (len > 0).then(|| String::from_utf8_lossy(&buf[..len as usize]).into_owned())
    }

    /// (display size in points, backing scale) of the display holding the center of `window`.
    fn display_for(window: &CGRect) -> Option<((f64, f64), f64)> {
        let cx = window.origin.x + window.size.width / 2.0;
        let cy = window.origin.y + window.size.height / 2.0;
        let contains = |d: &CGDisplay, x: f64, y: f64| {
            let b = d.bounds();
            x >= b.origin.x && x < b.origin.x + b.size.width && y >= b.origin.y && y < b.origin.y + b.size.height
        };
        let displays: Vec<CGDisplay> = CGDisplay::active_displays().ok()?.into_iter().map(CGDisplay::new).collect();
        // A tall borderless window can have its center outside every display, so fall back to its top-left corner.
        let display = displays
            .iter()
            .find(|d| contains(d, cx, cy))
            .or_else(|| displays.iter().find(|d| contains(d, window.origin.x + 1.0, window.origin.y + 1.0)))
            .or_else(|| displays.first())?;
        let bounds = display.bounds();
        let scale = display
            .display_mode()
            .filter(|m| m.width() > 0)
            .map(|m| m.pixel_width() as f64 / m.width() as f64)
            .unwrap_or(1.0);
        Some(((bounds.size.width, bounds.size.height), scale))
    }

    impl PlatformProbe for MacProbe {
        fn foreground(&mut self) -> Option<ForegroundWindow> {
            let pid = on_screen_windows().into_iter().find(|w| w.layer == 0 && w.pid > 0)?.pid;
            Some(ForegroundWindow { pid, title: None })
        }

        fn identify(&mut self, window: &ForegroundWindow) -> Option<IdentifiedInstance> {
            if !is_java_executable(&executable_path(window.pid)?) {
                return None;
            }
            identify_from_args(&process_args(window.pid)?)
        }

        fn client_area_px(&mut self, pid: u32) -> Option<ClientArea> {
            let rect = on_screen_windows()
                .into_iter()
                .filter(|w| w.pid == pid && w.layer == 0)
                .filter_map(|w| w.bounds)
                .max_by(|a, b| (a.size.width * a.size.height).total_cmp(&(b.size.width * b.size.height)))?;
            let (display_points, scale) = display_for(&rect)?;
            let (width, height, fullscreen) =
                client_area_from_window((rect.size.width, rect.size.height), display_points, scale);
            Some(ClientArea { size: PixelSize { width, height }, exact: fullscreen })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn procargs(exec: &str, args: &[&str]) -> Vec<u8> {
        let mut buf = (args.len() as i32).to_ne_bytes().to_vec();
        buf.extend(exec.as_bytes());
        buf.extend([0, 0, 0]);
        for a in args {
            buf.extend(a.as_bytes());
            buf.push(0);
        }
        buf.extend(b"HOME=/Users/me\0");
        buf
    }

    #[test]
    fn parses_procargs() {
        let buf = procargs("/usr/bin/java", &["java", "--gameDir", "/g/.minecraft", "--version", "1.16.1"]);
        let args = parse_procargs(&buf).unwrap();
        assert_eq!(args, ["java", "--gameDir", "/g/.minecraft", "--version", "1.16.1"]);
        let identified = identify_from_args(&args).unwrap();
        assert_eq!(identified.minecraft_dir, Path::new("/g/.minecraft"));
        assert_eq!(identified.version, Some(oxeye_core::version::McVersion::Pre119));
    }

    #[test]
    fn truncated_procargs() {
        let buf = procargs("/usr/bin/java", &["java", "--gameDir", "/g"]);
        assert!(parse_procargs(&buf[..buf.len() - 40]).is_none());
        assert!(parse_procargs(&[1, 0]).is_none());
        assert_eq!(parse_procargs(&procargs("/x", &[])).unwrap().len(), 0);
    }

    #[test]
    fn java_executable_check() {
        assert!(is_java_executable("/Library/Java/bin/java\n"));
        assert!(is_java_executable("java"));
        assert!(!is_java_executable("/Applications/Safari.app/Contents/MacOS/Safari"));
    }

    #[test]
    fn client_area_math() {
        // 1280x748 pt window on a 2x display: title bar removed, then doubled.
        assert_eq!(client_area_from_window((1280.0, 748.0), (1512.0, 982.0), 2.0), (2560, 1440, false));
        assert_eq!(client_area_from_window((1512.0, 982.0), (1512.0, 982.0), 2.0), (3024, 1964, true));
        assert_eq!(client_area_from_window((854.0, 502.0), (1920.0, 1080.0), 1.0), (854, 474, false));
        // A borderless 384 pt x 16384 pt window taller than the display keeps its full height.
        assert_eq!(client_area_from_window((384.0, 16384.0), (1512.0, 982.0), 2.0), (768, 32768, true));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod live_tests {
    use super::imp::MacProbe;
    use crate::mcinstance::tracker::PlatformProbe;

    #[test]
    fn live_foreground_and_client_area_do_not_crash() {
        let mut probe = MacProbe::new();
        if let Some(fg) = probe.foreground() {
            eprintln!("foreground pid {} -> {:?}", fg.pid, probe.client_area_px(fg.pid));
            let _ = probe.identify(&fg);
        }
    }
}
