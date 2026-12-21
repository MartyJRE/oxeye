//! Loading the preferences at startup, including the hotkey upgrades Java's `NinjabrainBotPreferences` applies to
//! settings written by older versions.

use oxeye_core::preferences::Preferences;
use oxeye_input::hotkey::upgrade_hotkey_settings;
use oxeye_input::{HotkeyAction, Platform};
use oxeye_platform::prefs::{apply_raw, read_java_prefs, PrefsStore};

use crate::input::hotkey_fields;

/// Settings written before `settings_version` existed carry no key, which Java reads as version 0.
const UNVERSIONED: i32 = 0;

/// Brings the hotkeys of old settings up to date. Returns whether anything changed.
pub fn upgrade_preferences(preferences: &mut Preferences, platform: Platform) -> bool {
    let from = preferences.settings_version;
    let mut bindings: Vec<_> =
        HotkeyAction::ALL.iter().map(|&a| crate::input::hotkey_binding(preferences, a)).collect();
    let version = upgrade_hotkey_settings(from, platform, &mut bindings);
    for (&action, binding) in HotkeyAction::ALL.iter().zip(&bindings) {
        let (code, modifier) = hotkey_fields(preferences, action);
        (*code, *modifier) = (binding.code, binding.modifier);
    }
    preferences.settings_version = version.max(from);
    preferences.settings_version != from
}

fn imported_from_java(platform: Platform) -> Option<Preferences> {
    let raw = read_java_prefs().filter(|raw| !raw.is_empty())?;
    let (mut preferences, _) = apply_raw::<Preferences>(&raw);
    if !raw.contains_key("settings_version") {
        preferences.settings_version = UNVERSIONED;
    }
    upgrade_preferences(&mut preferences, platform);
    preferences.adopt_sigma_for_zoomed_throws();
    Some(preferences)
}

/// Settings saved before `sigma_zoomed` existed; see [`Preferences::adopt_sigma_for_zoomed_throws`].
fn predates_sigma_zoomed(store: &PrefsStore) -> bool {
    std::fs::read_to_string(store.path()).is_ok_and(|text| !text.contains("\"sigma_zoomed\""))
}

/// Reads a file that does not parse as a whole key by key, so one bad value (a hand edit, a choice written by a
/// newer version) costs only itself. A file that is not a JSON object is set aside before defaults replace it.
fn salvage(store: &PrefsStore) -> Preferences {
    use serde_json::Value;
    let text = std::fs::read_to_string(store.path()).unwrap_or_default();
    let (Ok(Value::Object(file)), Ok(Value::Object(defaults))) =
        (serde_json::from_str::<Value>(&text), serde_json::to_value(Preferences::default()))
    else {
        let _ = std::fs::copy(store.path(), store.path().with_extension("json.invalid"));
        return Preferences::default();
    };
    let mut merged = defaults.clone();
    for (key, value) in file {
        let mut trial = defaults.clone();
        trial.insert(key.clone(), value.clone());
        if serde_json::from_value::<Preferences>(Value::Object(trial)).is_ok() {
            merged.insert(key, value);
        }
    }
    serde_json::from_value(Value::Object(merged)).unwrap_or_default()
}

pub fn load_preferences(store: Option<&PrefsStore>) -> Preferences {
    load_preferences_for(store, Platform::current(), imported_from_java)
}

fn load_preferences_for(
    store: Option<&PrefsStore>,
    platform: Platform,
    import: impl FnOnce(Platform) -> Option<Preferences>,
) -> Preferences {
    let Some(store) = store else { return Preferences::default() };
    let (mut preferences, changed) = if store.exists() {
        match store.load::<Preferences>() {
            Ok(mut preferences) => {
                let mut changed = upgrade_preferences(&mut preferences, platform);
                if predates_sigma_zoomed(store) {
                    changed |= preferences.adopt_sigma_for_zoomed_throws();
                }
                (preferences, changed)
            }
            Err(e) => {
                log::warn!("Could not load preferences, keeping the values that are valid: {e}");
                let mut preferences = salvage(store);
                upgrade_preferences(&mut preferences, platform);
                if predates_sigma_zoomed(store) {
                    preferences.adopt_sigma_for_zoomed_throws();
                }
                return preferences.clamped();
            }
        }
    } else {
        (import(platform).unwrap_or_default(), true)
    };
    preferences = preferences.clamped();
    if changed {
        if let Err(e) = store.save(&preferences) {
            log::warn!("Could not save preferences: {e}");
        }
    }
    preferences
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_windows_hotkeys_are_converted_and_the_version_is_bumped() {
        let mut preferences = Preferences {
            settings_version: 0,
            hotkey_reset_code: 0x70,
            hotkey_reset_modifier: 0,
            ..Default::default()
        };
        assert!(upgrade_preferences(&mut preferences, Platform::Windows));
        assert_eq!(preferences.settings_version, 3);
        assert_eq!(preferences.hotkey_reset_code, 0x70);
        assert_eq!(preferences.hotkey_undo_code, -1);
        assert!(!upgrade_preferences(&mut preferences, Platform::Windows));
    }

    #[test]
    fn linux_version_two_hotkeys_gain_the_key_location() {
        let mut preferences = Preferences { settings_version: 2, hotkey_lock_code: 59, ..Default::default() };
        upgrade_preferences(&mut preferences, Platform::Linux);
        assert_eq!(preferences.hotkey_lock_code, 59 | (1 << 16));
    }

    #[test]
    fn a_java_import_without_a_version_is_upgraded_and_saved() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::at(dir.path().join("preferences.json"));
        let import = |platform| {
            let raw = std::collections::BTreeMap::from([("hotkey_reset_code".to_owned(), "112".to_owned())]);
            let (mut preferences, _) = apply_raw::<Preferences>(&raw);
            preferences.settings_version = UNVERSIONED;
            upgrade_preferences(&mut preferences, platform);
            Some(preferences)
        };
        let loaded = load_preferences_for(Some(&store), Platform::Linux, import);
        assert_eq!(loaded.settings_version, 3);
        assert_eq!(loaded.hotkey_reset_code, 59 | (1 << 16));
        assert_eq!(store.load::<Preferences>().unwrap(), loaded);
    }

    #[test]
    fn one_invalid_value_does_not_discard_the_other_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        std::fs::write(&path, r#"{"settings_version":3,"sigma":0.5,"hotkey_reset_code":70,"size":7,"sigma_alt":"x"}"#)
            .unwrap();
        let store = PrefsStore::at(path);
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!((loaded.sigma, loaded.hotkey_reset_code), (0.5, 70));
        assert_eq!((loaded.size, loaded.sigma_alt), (Preferences::default().size, 0.1));
    }

    #[test]
    fn an_unreadable_file_is_kept_as_a_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        std::fs::write(&path, "{ not json").unwrap();
        let store = PrefsStore::at(path.clone());
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!(loaded, Preferences::default());
        assert_eq!(std::fs::read_to_string(path.with_extension("json.invalid")).unwrap(), "{ not json");
    }

    #[test]
    fn settings_from_before_the_zoomed_sigma_keep_a_zoomed_precise_sigma_for_zoomed_throws() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        std::fs::write(&path, r#"{"settings_version":3,"sigma":0.006}"#).unwrap();
        let store = PrefsStore::at(path.clone());
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!(loaded.sigma_zoomed, 0.006);
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"sigma_zoomed\""), "written back once");

        let later = Preferences { sigma: 0.004, sigma_zoomed: 0.01, ..Default::default() };
        store.save(&later).unwrap();
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!(loaded.sigma_zoomed, 0.01, "a stored zoomed σ is never replaced");
    }

    #[test]
    fn an_existing_current_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::at(dir.path().join("preferences.json"));
        let saved = Preferences { hotkey_reset_code: 59 | (1 << 16), ..Default::default() };
        store.save(&saved).unwrap();
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!(loaded, saved);
    }
}
