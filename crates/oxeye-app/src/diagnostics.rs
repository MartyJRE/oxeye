//! The debug report a user copies into a bug report, and the watchdog that logs when an input goes silent.

use std::fmt::Write;
use std::time::{Duration, Instant};

use oxeye_core::health::{self, Beat, Reading};
use oxeye_core::preferences::Preferences;
use oxeye_platform::logfile;

use crate::core::Core;
use crate::view::VERSION;

/// Left out of the report: long, or of no use.
const OMITTED_SETTINGS: [&str; 5] =
    ["custom_themes", "custom_themes_names", "window_x", "window_y", "settings_version"];

const CHECK_INTERVAL: Duration = Duration::from_secs(5);
const SUMMARY_INTERVAL: Duration = Duration::from_secs(60);

/// Everything needed to find out why something doesn't work, as text.
pub fn report(core: &Core) -> String {
    let model = core.model();
    let preferences = model.preferences();
    let mut out = String::new();
    let mut line = |text: String| {
        let _ = writeln!(out, "{text}");
    };
    line("```".into());
    line(format!("oxeye {VERSION} ({})", env!("OXEYE_BUILD_COMMIT")));
    line(format!("System: {} {} {}", std::env::consts::OS, std::env::consts::ARCH, session_type()));
    line(format!("Verified-run mode: {}", if preferences.verified_run_mode { "on" } else { "off" }));

    line("\nInputs".into());
    for (what, state) in health::notes() {
        line(format!("  {what}: {state}"));
    }
    line(format!("  hotkeys available: {}", core.hotkeys_available()));
    let status = core.input_status();
    line(match &status.last_clipboard {
        Some((when, outcome)) => format!("  last position: {} ago, {outcome:?}", age_text(when.elapsed())),
        None => "  last position: none".into(),
    });
    line(format!(
        "  F3+C adds throws: {}",
        core.what_takes_positions().map_or("yes".into(), |why| format!("no, {why}"))
    ));
    line(match &status.instance {
        Some(dir) => format!("  Minecraft instance: {}", dir.display()),
        None => "  Minecraft instance: none found".into(),
    });
    let view = core.game_view().view;
    line(format!("  game view: height {:?}, FOV {:?}", view.height, view.fov));
    line(format!("  state: {} throws, result {:?}", model.throws().len(), model.result_type()));
    let boat = model.boat_data_state();
    line(format!("  boat: {:?}, angle {:?}", boat.boat_state(), boat.boat_angle()));

    line("\nSigns of life (count, last)".into());
    for reading in health::read_all() {
        line(format!("  {}", reading_text(&reading)));
    }
    for error in core.publisher_errors() {
        line(format!("  API: {error}"));
    }

    line("\nSettings that differ from the defaults".into());
    for (key, value) in changed_settings(preferences) {
        line(format!("  {key}: {value}"));
    }

    line("\nLog".into());
    for log_line in logfile::recent_lines() {
        line(log_line);
    }
    line("```".into());
    hide_home(&out)
}

/// X11 or Wayland, which decides what works on Linux.
fn session_type() -> String {
    std::env::var("XDG_SESSION_TYPE").unwrap_or_default()
}

fn age_text(age: Duration) -> String {
    match age.as_secs() {
        0 => format!("{} ms", age.as_millis()),
        secs @ 1..=119 => format!("{secs} s"),
        secs => format!("{} min", secs / 60),
    }
}

fn reading_text(reading: &Reading) -> String {
    let age = reading.age.map_or_else(|| "never".to_owned(), |age| format!("{} ago", age_text(age)));
    let stalled = if reading.is_stalled() { "  <-- STALLED" } else { "" };
    format!("{}: {}, {age}{stalled}", reading.beat.label(), reading.count)
}

fn changed_settings(preferences: &Preferences) -> Vec<(String, String)> {
    let as_map = |p: &Preferences| match serde_json::to_value(p) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    let defaults = as_map(&Preferences::default());
    as_map(preferences)
        .into_iter()
        .filter(|(key, value)| !OMITTED_SETTINGS.contains(&key.as_str()) && defaults.get(key) != Some(value))
        .map(|(key, value)| (key, value.to_string()))
        .collect()
}

/// The home directory usually contains the user's name.
fn hide_home(text: &str) -> String {
    let home = ["HOME", "USERPROFILE"].iter().find_map(|key| std::env::var(key).ok()).unwrap_or_default();
    replace_home(text, &home)
}

fn replace_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches(['/', '\\']);
    let mut text = text.to_owned();
    if home.len() >= 3 {
        // Debug output escapes backslashes, and some launchers write Windows paths with slashes or in another case.
        for spelling in [home.replace('\\', "\\\\"), home.to_owned(), home.replace('\\', "/")] {
            text = replace_ignoring_case(&text, &spelling, "~");
        }
    }
    ["\\Users\\", "\\\\Users\\\\", "/Users/", "/home/"]
        .iter()
        .fold(text, |text, parent| hide_user_directory(&text, parent))
}

fn replace_ignoring_case(text: &str, from: &str, to: &str) -> String {
    // ASCII lowercasing keeps every byte position.
    let (lower, from) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let (mut result, mut end) = (String::new(), 0);
    for (start, _) in lower.match_indices(&from) {
        // A longer name that starts the same is another directory.
        if text[start + from.len()..].starts_with(|c: char| !"/\\\"':,;)\r\n".contains(c)) {
            continue;
        }
        result.push_str(&text[end..start]);
        result.push_str(to);
        end = start + from.len();
    }
    result + &text[end..]
}

/// Hides the user in other spellings of the home directory, such as the short names Windows has for long ones.
fn hide_user_directory(text: &str, parent: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let (mut result, mut end) = (String::new(), 0);
    for (start, _) in lower.match_indices(&parent.to_ascii_lowercase()) {
        let name = start + parent.len();
        let Some(length) = text[name..].find(['/', '\\', '\n']) else { continue };
        if start < end || length == 0 || text[name + length..].starts_with('\n') {
            continue;
        }
        result.push_str(&text[end..name]);
        result.push_str("<user>");
        end = name + length;
    }
    result + &text[end..]
}

/// Notices sources that went silent. Fed with readings so that it can be tested.
#[derive(Default)]
struct Watchdog {
    stalled: Vec<Beat>,
}

impl Watchdog {
    /// What to log. `waited` is how long the last pause took: far longer than planned means the whole process stood
    /// still, so the readings say nothing.
    fn check(&mut self, readings: &[Reading], waited: Duration) -> Vec<String> {
        if waited > 3 * CHECK_INTERVAL {
            let waited = age_text(waited);
            return vec![format!("oxeye stood still for {waited}: the computer slept or the app was suspended")];
        }
        let mut messages = Vec::new();
        for reading in readings {
            let was_stalled = self.stalled.contains(&reading.beat);
            if reading.is_stalled() && !was_stalled {
                self.stalled.push(reading.beat);
                messages.push(format!("No {} for {}", reading.beat.label(), age_text(reading.age.unwrap_or_default())));
            } else if !reading.is_stalled() && was_stalled {
                self.stalled.retain(|beat| *beat != reading.beat);
                messages.push(format!("There are {} again", reading.beat.label()));
            }
        }
        messages
    }
}

/// Watches the input threads for the rest of the process.
pub fn spawn_watchdog() {
    let watch = || {
        let mut watchdog = Watchdog::default();
        let mut last_summary = Instant::now();
        loop {
            let started = Instant::now();
            std::thread::sleep(CHECK_INTERVAL);
            let readings = health::read_all();
            for message in watchdog.check(&readings, started.elapsed()) {
                log::warn!("{message}");
            }
            if last_summary.elapsed() >= SUMMARY_INTERVAL {
                last_summary = Instant::now();
                let summary: Vec<_> = readings.iter().map(reading_text).collect();
                log::debug!("{}", summary.join("; "));
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("watchdog".into()).spawn(watch) {
        log::warn!("The watchdog could not start: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(beat: Beat, secs: u64) -> Reading {
        Reading { beat, count: 5, age: Some(Duration::from_secs(secs)) }
    }

    #[test]
    fn a_stall_and_its_end_are_logged_once() {
        let mut watchdog = Watchdog::default();
        let check = |w: &mut Watchdog, secs| w.check(&[reading(Beat::ClipboardPoll, secs)], CHECK_INTERVAL);
        assert!(check(&mut watchdog, 1).is_empty());
        assert_eq!(check(&mut watchdog, 60), ["No clipboard polls for 60 s"]);
        assert!(check(&mut watchdog, 65).is_empty());
        assert_eq!(check(&mut watchdog, 0), ["There are clipboard polls again"]);
    }

    #[test]
    fn waking_from_sleep_is_not_a_stall() {
        let mut watchdog = Watchdog::default();
        let messages = watchdog.check(&[reading(Beat::Tick, 3600)], Duration::from_secs(3600));
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("stood still for 60 min"));
    }

    #[test]
    fn the_home_directory_is_hidden_in_every_spelling() {
        let home = r"C:\Users\Jan";
        let text = r#"C:\Users\Jan\mc "C:\\Users\\Jan\\mc" C:/Users/Jan/mc"#;
        assert_eq!(replace_home(text, home), r#"~\mc "~\\mc" ~/mc"#);
        assert_eq!(replace_home("/home/jan/mc", "/home/jan/"), "~/mc");
        assert_eq!(replace_home("/a/b", "/"), "/a/b");
        assert_eq!(replace_home(r"c:\users\jan\mc", home), r"~\mc");
        assert_eq!(replace_home(r"C:\Users\JANNOV~1\mc é", home), r"C:\Users\<user>\mc é");
        assert_eq!(replace_home(r#""C:\\Users\\JANNOV~1\\mc""#, home), r#""C:\\Users\\<user>\\mc""#);
    }

    #[test]
    fn only_changed_settings_are_listed() {
        let preferences = Preferences { sigma: 0.5, custom_themes_string: "x".into(), ..Preferences::default() };
        assert_eq!(changed_settings(&preferences), [("sigma".to_owned(), "0.5".to_owned())]);
    }
}
