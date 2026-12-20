use super::provider::{ActiveInstanceProvider, UnsupportedActiveInstanceProvider};

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod mac;
#[cfg(any(windows, oxeye_check_windows))]
mod windows;

pub(super) fn create() -> Box<dyn ActiveInstanceProvider> {
    #[cfg(target_os = "macos")]
    return Box::new(super::tracker::InstanceTracker::new(
        mac::MacProbe::new(),
        super::saves::notify_watcher_factory(),
    ));
    #[cfg(target_os = "linux")]
    return Box::new(super::tracker::InstanceTracker::new(
        linux::LinuxProbe::default(),
        super::saves::notify_watcher_factory(),
    ));
    #[cfg(windows)]
    return Box::new(super::tracker::InstanceTracker::new(
        windows::WindowsProbe::default(),
        super::saves::notify_watcher_factory(),
    ));
    #[allow(unreachable_code)]
    Box::new(UnsupportedActiveInstanceProvider)
}
