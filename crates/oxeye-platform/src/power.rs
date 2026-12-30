//! Keeps the system from slowing oxeye down in the background, which is where it is while Minecraft is played.

/// Turns App Nap off for the rest of the process: macOS stretches the timers of apps whose windows are covered or
/// minimized, so the clipboard would be read late or hardly at all. The computer may still go to sleep.
#[cfg(target_os = "macos")]
pub fn stay_responsive_in_background() {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    let reason = NSString::from_str("Reading F3+C and hotkeys while Minecraft is in front");
    let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
    let activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason);
    // The activity ends when its token is released.
    std::mem::forget(activity);
}

/// Other systems don't throttle background apps by default.
#[cfg(not(target_os = "macos"))]
pub fn stay_responsive_in_background() {}

#[cfg(test)]
mod tests {
    #[test]
    fn the_activity_can_be_started() {
        super::stay_responsive_in_background();
    }
}
