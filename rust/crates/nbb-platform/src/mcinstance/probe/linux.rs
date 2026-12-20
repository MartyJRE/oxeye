//! Best-effort X11 probe using `xprop`/`xwininfo` (x11-utils) and `/proc`. Needs no extra crates; Wayland-only
//! sessions are not supported. The parsers are platform-independent so they are tested everywhere.

use std::path::Path;

use super::super::resolve::{minecraft_dir_from_args, version_from_args};
use super::super::tracker::IdentifiedInstance;

pub(super) fn parse_active_window_id(xprop_root: &str) -> Option<String> {
    let id = xprop_root.rsplit_once('#')?.1.trim();
    (id.starts_with("0x") && id != "0x0").then(|| id.to_owned())
}

pub(super) fn parse_xprop_pid(xprop: &str) -> Option<u32> {
    xprop.lines().find(|l| l.starts_with("_NET_WM_PID"))?.rsplit('=').next()?.trim().parse().ok()
}

pub(super) fn parse_xprop_title(xprop: &str) -> Option<String> {
    let line = xprop
        .lines()
        .find(|l| l.starts_with("_NET_WM_NAME"))
        .or_else(|| xprop.lines().find(|l| l.starts_with("WM_NAME")))?;
    let value = line.split_once('=')?.1.trim();
    Some(value.strip_prefix('"')?.strip_suffix('"')?.to_owned())
}

/// `xwininfo -id` prints the window size in physical pixels (X11 has no scaling layer).
pub(super) fn parse_xwininfo_size(xwininfo: &str) -> Option<(u32, u32)> {
    let field = |name: &str| -> Option<u32> {
        xwininfo.lines().find_map(|l| l.trim().strip_prefix(name)).and_then(|v| v.trim().parse().ok())
    };
    Some((field("Width:")?, field("Height:")?))
}

pub(super) fn parse_cmdline(raw: &[u8]) -> Vec<String> {
    raw.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
}

pub(super) fn identify_from_args(args: &[String]) -> Option<IdentifiedInstance> {
    let minecraft_dir = minecraft_dir_from_args(args, Path::is_dir)?;
    Some(IdentifiedInstance { minecraft_dir, version: version_from_args(args) })
}

#[cfg(target_os = "linux")]
pub(super) use imp::LinuxProbe;

#[cfg(target_os = "linux")]
mod imp {
    use std::collections::HashMap;
    use std::process::Command;

    use super::*;
    use crate::mcinstance::provider::{ClientArea, PixelSize};
    use crate::mcinstance::tracker::{ForegroundWindow, PlatformProbe};

    #[derive(Default)]
    pub struct LinuxProbe {
        window_ids: HashMap<u32, String>,
    }

    fn run(program: &str, args: &[&str]) -> Option<String> {
        let output = Command::new(program).args(args).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    impl PlatformProbe for LinuxProbe {
        fn foreground(&mut self) -> Option<ForegroundWindow> {
            let id = parse_active_window_id(&run("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?)?;
            let props = run("xprop", &["-id", &id, "_NET_WM_PID", "_NET_WM_NAME", "WM_NAME"])?;
            let pid = parse_xprop_pid(&props)?;
            self.window_ids.insert(pid, id);
            Some(ForegroundWindow { pid, title: parse_xprop_title(&props) })
        }

        fn identify(&mut self, window: &ForegroundWindow) -> Option<IdentifiedInstance> {
            let exe = std::fs::read_link(format!("/proc/{}/exe", window.pid)).ok()?;
            if !exe.to_string_lossy().ends_with("/java") {
                return None;
            }
            identify_from_args(&parse_cmdline(&std::fs::read(format!("/proc/{}/cmdline", window.pid)).ok()?))
        }

        fn client_area_px(&mut self, pid: u32) -> Option<ClientArea> {
            let id = self.window_ids.get(&pid)?;
            let (width, height) = parse_xwininfo_size(&run("xwininfo", &["-id", id])?)?;
            Some(ClientArea { size: PixelSize { width, height }, exact: true })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xprop_parsing() {
        assert_eq!(
            parse_active_window_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x4800003\n").as_deref(),
            Some("0x4800003")
        );
        assert_eq!(parse_active_window_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x0"), None);
        let props = "_NET_WM_PID(CARDINAL) = 4242\n_NET_WM_NAME(UTF8_STRING) = \"Minecraft* 1.16.1\"\nWM_NAME(STRING) = \"old\"\n";
        assert_eq!(parse_xprop_pid(props), Some(4242));
        assert_eq!(parse_xprop_title(props).as_deref(), Some("Minecraft* 1.16.1"));
        assert_eq!(parse_xprop_title("WM_NAME(STRING) = \"x\"").as_deref(), Some("x"));
        assert_eq!(parse_xprop_pid("_NET_WM_PID:  not found.\n"), None);
    }

    #[test]
    fn xwininfo_and_cmdline() {
        let info = "xwininfo: Window id: 0x4800003 \"Minecraft\"\n\n  Absolute upper-left X:  0\n  Width: 1920\n  Height: 1080\n  Depth: 24\n";
        assert_eq!(parse_xwininfo_size(info), Some((1920, 1080)));
        assert_eq!(parse_xwininfo_size("nothing"), None);
        assert_eq!(parse_cmdline(b"java\0--gameDir\0/g/.minecraft\0"), ["java", "--gameDir", "/g/.minecraft"]);
    }
}
