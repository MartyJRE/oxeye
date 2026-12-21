//! Port of `io/mcinstance`: which Minecraft instance is focused, and which of its worlds is active.
//!
//! Pixel-adjustment support: [`ActiveInstanceProvider::client_area_px`] gives the game window's client size in
//! physical pixels and [`ActiveInstanceProvider::active_options`] exposes `options.txt` (`fov`, ...).
//!
//! Platform notes:
//! - Windows: the game directory comes from the process command line; `jcmd` (a JDK), which the Java version needed,
//!   is only a fallback.
//!   The client size is read with the thread set to per-monitor-v2 DPI awareness, so it is physical pixels.
//! - macOS: no permission is needed for the foreground PID, the process arguments, or the window bounds that
//!   are used here. Screen Recording permission would only matter for reading window *titles*, which this
//!   code does not do. The client size is `bounds * backing scale`, minus an estimated title bar unless the
//!   window is full screen, so `ClientArea::exact` is false there.
//! - Linux/X11: shells out to `xprop` and `xwininfo` (package `x11-utils`); Wayland-only sessions are unsupported.

mod instance;
mod monitor;
mod options;
mod probe;
mod provider;
mod resolve;
mod saves;
mod tracker;

pub use instance::{MinecraftInstance, WorldFile};
pub use monitor::{ActiveInstanceMonitor, POLL_INTERVAL};
pub use options::{read_options, Options};
pub use provider::{
    ActiveInstanceProvider, ClientArea, FakeActiveInstanceProvider, InstanceEvent, PixelSize,
    UnsupportedActiveInstanceProvider,
};
pub use resolve::{
    is_windows_minecraft_window, minecraft_dir_from_args, minecraft_dir_from_jcmd, minecraft_dir_from_windows_args,
    split_windows_command_line, version_from_args, version_from_window_title,
};
pub use saves::{notify_watcher_factory, SavesWatcher, WatcherFactory};
pub use tracker::{ForegroundWindow, IdentifiedInstance, InstanceTracker, PlatformProbe};

/// The provider for the current OS, or an inert one if the OS is unsupported.
pub fn create_platform_provider() -> Box<dyn ActiveInstanceProvider> {
    probe::create()
}
