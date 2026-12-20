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
    Some(preferences)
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
                let changed = upgrade_preferences(&mut preferences, platform);
                (preferences, changed)
            }
            Err(e) => {
                eprintln!("Could not load preferences, using defaults: {e}");
                return Preferences::default();
            }
        }
    } else {
        (import(platform).unwrap_or_default(), true)
    };
    preferences = preferences.clamped();
    if changed {
        if let Err(e) = store.save(&preferences) {
            eprintln!("Could not save preferences: {e}");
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
    fn an_existing_current_file_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::at(dir.path().join("preferences.json"));
        let saved = Preferences { hotkey_reset_code: 59 | (1 << 16), ..Default::default() };
        store.save(&saved).unwrap();
        let loaded = load_preferences_for(Some(&store), Platform::Linux, |_| panic!("must not import"));
        assert_eq!(loaded, saved);
    }
}
