//! Port of `HotkeyPreference` and `KeyConverter`: hotkeys are stored as (key code, modifier mask) integers in the
//! exact encoding the Java app persists, so existing preferences keep working.

use std::collections::HashMap;

use crate::key_tables::{NATIVE_TO_VK, RAW_MAC_TO_NATIVE, VK_TO_NATIVE};
use crate::keys::Key;

/// JNativeHook `NativeInputEvent` modifier masks.
pub mod mask {
    pub const SHIFT_L: i32 = 1;
    pub const CTRL_L: i32 = 2;
    pub const META_L: i32 = 4;
    pub const ALT_L: i32 = 8;
    pub const SHIFT_R: i32 = 16;
    pub const CTRL_R: i32 = 32;
    pub const META_R: i32 = 64;
    pub const ALT_R: i32 = 128;
    pub const SHIFT: i32 = SHIFT_L | SHIFT_R;
    pub const CTRL: i32 = CTRL_L | CTRL_R;
    pub const META: i32 = META_L | META_R;
    pub const ALT: i32 = ALT_L | ALT_R;
    pub const KEYBOARD_MODIFIERS: i32 = SHIFT | CTRL | META | ALT;
}

pub const KEY_LOCATION_STANDARD: i32 = 1;
pub const KEY_LOCATION_NUMPAD: i32 = 4;

/// Stored value of an unbound hotkey.
pub const UNSET: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Windows,
    Mac,
    Linux,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Mac
        } else {
            Platform::Linux
        }
    }
}

fn lookup(table: &[(i32, i32)], key: i32) -> Option<i32> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `KeyConverter.convertKeyCodeToNativeKeyCode`: Java `KeyEvent.VK_*` to JNativeHook `VC_*`.
pub fn convert_key_code_to_native_key_code(key_code: i32) -> i32 {
    lookup(VK_TO_NATIVE, key_code).unwrap_or(key_code)
}

/// `KeyConverter.convertNativeKeyCodeToKeyCode`: JNativeHook `VC_*` to Java `KeyEvent.VK_*` (0 if unmapped).
pub fn convert_native_key_code_to_key_code(native_key_code: i32) -> i32 {
    lookup(NATIVE_TO_VK, native_key_code).unwrap_or(0)
}

/// `KeyConverter.convertRawMacKeyCode`: macOS virtual key code to JNativeHook `VC_*` (numpad keys carry the numpad location).
pub fn convert_raw_mac_key_code(key_code: i32) -> i32 {
    lookup(RAW_MAC_TO_NATIVE, key_code).unwrap_or(key_code)
}

/// A key press in neutral form, as produced by any capture backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    /// JNativeHook modifier mask of the modifiers held during the press.
    pub modifiers: i32,
}

/// A stored hotkey: the two integers behind `<name>_code` and `<name>_modifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotkeyBinding {
    pub code: i32,
    pub modifier: i32,
}

impl Default for HotkeyBinding {
    fn default() -> Self {
        Self::UNBOUND
    }
}

impl HotkeyBinding {
    pub const UNBOUND: HotkeyBinding = HotkeyBinding { code: UNSET, modifier: UNSET };

    pub fn is_bound(&self) -> bool {
        self.code != UNSET
    }

    /// `HotkeyPreference.setHotkey`.
    pub fn from_press(press: KeyPress, platform: Platform) -> HotkeyBinding {
        HotkeyBinding { code: encode_key(press.key, platform), modifier: press.modifiers }
    }

    /// `HotkeyPreference.isKeyEventMatching`.
    pub fn matches(&self, press: KeyPress, platform: Platform) -> bool {
        self.is_bound()
            && self.code == encode_key(press.key, platform)
            && (self.modifier & press.modifiers) == self.modifier
    }

    pub fn key(&self, platform: Platform) -> Option<Key> {
        self.is_bound().then(|| decode_key(self.code, platform))
    }

    /// `HotkeyPanel.getKeyText` without the localised "not in use" case (`None`).
    pub fn display_text(&self, platform: Platform) -> Option<String> {
        let key = self.key(platform)?;
        let name = match key {
            Key::Raw(code) => match platform {
                Platform::Windows => format!("Unknown keyCode: 0x{:x}", code),
                _ => format!("Unknown keyCode: 0x{:x}", code & 0xFFFF),
            },
            k => k.display_name().unwrap_or("Unknown").to_owned(),
        };
        Some(if self.modifier == 0 { name } else { format!("{}+{}", modifiers_text(self.modifier), name) })
    }
}

/// `NativeInputEvent.getModifiersText`.
pub fn modifiers_text(modifiers: i32) -> String {
    let mut parts = Vec::new();
    for (m, name) in [(mask::SHIFT, "Shift"), (mask::CTRL, "Ctrl"), (mask::META, "Meta"), (mask::ALT, "Alt")] {
        if modifiers & m != 0 {
            parts.push(name);
        }
    }
    parts.join("+")
}

/// `HotkeyPreference.getPlatformSpecificKeyCode`.
pub fn encode_key(key: Key, platform: Platform) -> i32 {
    match key {
        Key::Raw(code) => code,
        k => match platform {
            Platform::Windows => k.windows_vk().unwrap_or(UNSET),
            _ => {
                let (vc, numpad) = k.native().expect("non-raw keys have a native code");
                vc | ((if numpad { KEY_LOCATION_NUMPAD } else { KEY_LOCATION_STANDARD }) << 16)
            }
        },
    }
}

pub fn decode_key(code: i32, platform: Platform) -> Key {
    match platform {
        Platform::Windows => Key::from_windows_vk(code),
        _ => {
            let location = (code >> 16) & 0xFFFF;
            // Table keys always carry a location, so a code without one is a raw platform code.
            if location == 0 {
                return Key::Raw(code);
            }
            match Key::from_native(code & 0xFFFF, location == KEY_LOCATION_NUMPAD) {
                Key::Raw(_) => Key::Raw(code),
                k => k,
            }
        }
    }
}

/// Neutral modifiers for the global hotkey backend; side (left/right) is not distinguished.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModifierFlags {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl ModifierFlags {
    pub fn from_mask(modifier: i32) -> ModifierFlags {
        let m = modifier.max(0);
        ModifierFlags {
            shift: m & mask::SHIFT != 0,
            ctrl: m & mask::CTRL != 0,
            alt: m & mask::ALT != 0,
            meta: m & mask::META != 0,
        }
    }

    /// Left-side masks, the form Java stores when the left key was held.
    pub fn to_mask(self) -> i32 {
        (if self.shift { mask::SHIFT_L } else { 0 })
            | (if self.ctrl { mask::CTRL_L } else { 0 })
            | (if self.meta { mask::META_L } else { 0 })
            | (if self.alt { mask::ALT_L } else { 0 })
    }
}

/// The hotkeys of `NinjabrainBotPreferences`, with their preference keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeyAction {
    Increment,
    Decrement,
    Reset,
    Undo,
    Redo,
    Minimize,
    AltStd,
    Lock,
    Boat,
    Mod360,
    ToggleAllAdvancementsMode,
    ToggleIgnoreLastThrow,
    KeepOnlyMostRecentThrow,
    IncrementByN,
    DecrementByN,
    HalfIncrement,
    HalfDecrement,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 17] = [
        HotkeyAction::Increment,
        HotkeyAction::Decrement,
        HotkeyAction::Reset,
        HotkeyAction::Undo,
        HotkeyAction::Redo,
        HotkeyAction::Minimize,
        HotkeyAction::AltStd,
        HotkeyAction::Lock,
        HotkeyAction::Boat,
        HotkeyAction::Mod360,
        HotkeyAction::ToggleAllAdvancementsMode,
        HotkeyAction::ToggleIgnoreLastThrow,
        HotkeyAction::KeepOnlyMostRecentThrow,
        HotkeyAction::IncrementByN,
        HotkeyAction::DecrementByN,
        HotkeyAction::HalfIncrement,
        HotkeyAction::HalfDecrement,
    ];

    pub fn preference_key(self) -> &'static str {
        match self {
            HotkeyAction::Increment => "hotkey_increment",
            HotkeyAction::Decrement => "hotkey_decrement",
            HotkeyAction::Reset => "hotkey_reset",
            HotkeyAction::Undo => "hotkey_undo",
            HotkeyAction::Redo => "hotkey_redo",
            HotkeyAction::Minimize => "hotkey_minimize",
            HotkeyAction::AltStd => "hotkey_alt_std",
            HotkeyAction::Lock => "hotkey_lock",
            HotkeyAction::Boat => "hotkey_boat",
            HotkeyAction::Mod360 => "hotkey_mod_360",
            HotkeyAction::ToggleAllAdvancementsMode => "hotkey_toggle_aa_mode",
            HotkeyAction::ToggleIgnoreLastThrow => "hotkey_toggle_ignore",
            HotkeyAction::KeepOnlyMostRecentThrow => "hotkey_keep_last",
            HotkeyAction::IncrementByN => "hotkey_increment_n",
            HotkeyAction::DecrementByN => "hotkey_decrement_n",
            HotkeyAction::HalfIncrement => "hotkey_half_increment",
            HotkeyAction::HalfDecrement => "hotkey_half_decrement",
        }
    }
}

/// Backing store for integer preferences (`IPreferenceSource.getInt/putInt`).
pub trait IntPreferenceSource {
    fn get_int(&self, key: &str, default: i32) -> i32;
    fn put_int(&mut self, key: &str, value: i32);
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryPreferences(pub HashMap<String, i32>);

impl IntPreferenceSource for InMemoryPreferences {
    fn get_int(&self, key: &str, default: i32) -> i32 {
        self.0.get(key).copied().unwrap_or(default)
    }
    fn put_int(&mut self, key: &str, value: i32) {
        self.0.insert(key.to_owned(), value);
    }
}

pub fn load_binding(source: &impl IntPreferenceSource, action: HotkeyAction) -> HotkeyBinding {
    let key = action.preference_key();
    HotkeyBinding {
        modifier: source.get_int(&format!("{key}_modifier"), UNSET),
        code: source.get_int(&format!("{key}_code"), UNSET),
    }
}

pub fn store_binding(source: &mut impl IntPreferenceSource, action: HotkeyAction, binding: HotkeyBinding) {
    let key = action.preference_key();
    source.put_int(&format!("{key}_modifier"), binding.modifier);
    source.put_int(&format!("{key}_code"), binding.code);
}

/// Latest `settings_version` that carries hotkey layout changes.
pub const HOTKEY_SETTINGS_VERSION: i32 = 3;

/// Port of `upgradeSettings_From_0_To_1` .. `From_2_To_3`; returns the new settings version.
pub fn upgrade_hotkey_settings(settings_version: i32, platform: Platform, bindings: &mut [HotkeyBinding]) -> i32 {
    let mut version = settings_version;
    if version == 0 {
        for b in bindings.iter_mut().filter(|b| b.code != UNSET) {
            b.code = convert_key_code_to_native_key_code(b.code);
        }
        version = 1;
    }
    if version == 1 {
        if platform != Platform::Linux {
            for b in bindings.iter_mut().filter(|b| b.code != UNSET) {
                b.code = convert_native_key_code_to_key_code(b.code);
            }
        }
        version = 2;
    }
    if version == 2 {
        for b in bindings.iter_mut().filter(|b| b.code != UNSET) {
            match platform {
                Platform::Mac => {
                    let mut native = convert_raw_mac_key_code(b.code);
                    if native >> 16 == 0 {
                        native |= KEY_LOCATION_STANDARD << 16;
                    }
                    b.code = native;
                }
                Platform::Linux => b.code |= KEY_LOCATION_STANDARD << 16,
                Platform::Windows => {}
            }
        }
        version = 3;
    }
    version
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUMPAD_LOC: i32 = KEY_LOCATION_NUMPAD << 16;

    #[test]
    fn key_converter_matches_java_samples() {
        assert_eq!(convert_key_code_to_native_key_code(27), 1);
        assert_eq!(convert_key_code_to_native_key_code(0x70), 59);
        assert_eq!(convert_key_code_to_native_key_code(123456), 123456);
        assert_eq!(convert_native_key_code_to_key_code(59), 112);
        assert_eq!(convert_native_key_code_to_key_code(54), 0);
        assert_eq!(convert_raw_mac_key_code(0x00), 30);
        assert_eq!(convert_raw_mac_key_code(0x52), NUMPAD_LOC | 11);
        assert_eq!(convert_raw_mac_key_code(0xFF), 0xFF);
    }

    #[test]
    fn mac_and_linux_codes_roundtrip() {
        for platform in [Platform::Mac, Platform::Linux] {
            for &key in Key::ALL {
                let press = KeyPress { key, modifiers: mask::CTRL_L };
                let binding = HotkeyBinding::from_press(press, platform);
                assert_eq!(binding.key(platform), Some(key), "{key:?}");
                assert!(binding.matches(press, platform));
            }
        }
    }

    #[test]
    fn windows_codes_roundtrip_for_keys_with_a_vk() {
        for &key in Key::ALL.iter().filter(|k| k.windows_vk().is_some()) {
            assert_eq!(decode_key(encode_key(key, Platform::Windows), Platform::Windows), key);
        }
        assert_eq!(encode_key(Key::F3, Platform::Windows), 0x72);
        assert_eq!(encode_key(Key::Semicolon, Platform::Windows), 0xBA);
    }

    #[test]
    fn matching_requires_modifier_subset() {
        let b = HotkeyBinding { code: encode_key(Key::KeyR, Platform::Mac), modifier: mask::CTRL_L };
        let press = |m| KeyPress { key: Key::KeyR, modifiers: m };
        assert!(b.matches(press(mask::CTRL_L), Platform::Mac));
        assert!(b.matches(press(mask::CTRL_L | mask::SHIFT_L), Platform::Mac));
        assert!(!b.matches(press(0), Platform::Mac));
        assert!(!b.matches(press(mask::CTRL_R), Platform::Mac));
        let unmodified = HotkeyBinding { modifier: 0, ..b };
        assert!(unmodified.matches(press(mask::SHIFT_L), Platform::Mac));
        assert!(!HotkeyBinding::UNBOUND.matches(press(0), Platform::Mac));
    }

    #[test]
    fn storage_uses_java_preference_keys() {
        let mut prefs = InMemoryPreferences::default();
        let binding = HotkeyBinding { code: 0x1_003B, modifier: 2 };
        store_binding(&mut prefs, HotkeyAction::Reset, binding);
        assert_eq!(prefs.0["hotkey_reset_code"], 0x1_003B);
        assert_eq!(prefs.0["hotkey_reset_modifier"], 2);
        assert_eq!(load_binding(&prefs, HotkeyAction::Reset), binding);
        assert_eq!(load_binding(&prefs, HotkeyAction::Undo), HotkeyBinding::UNBOUND);
    }

    #[test]
    fn display_text_matches_java_panel() {
        let b = HotkeyBinding { code: encode_key(Key::F3, Platform::Mac), modifier: mask::CTRL_L | mask::SHIFT_L };
        assert_eq!(b.display_text(Platform::Mac).as_deref(), Some("Shift+Ctrl+F3"));
        let n = HotkeyBinding { code: encode_key(Key::Numpad1, Platform::Linux), modifier: 0 };
        assert_eq!(n.display_text(Platform::Linux).as_deref(), Some("Num 1"));
        assert_eq!(HotkeyBinding::UNBOUND.display_text(Platform::Linux), None);
    }

    #[test]
    fn raw_codes_are_not_shown_as_the_table_key_with_the_same_number() {
        // 69 is the raw macOS code of numpad plus and also the JNativeHook code of Num Lock.
        let raw = HotkeyBinding::from_press(KeyPress { key: Key::Raw(69), modifiers: 0 }, Platform::Mac);
        assert_eq!(raw.key(Platform::Mac), Some(Key::Raw(69)));
        assert_eq!(raw.display_text(Platform::Mac).as_deref(), Some("Unknown keyCode: 0x45"));
        let num_lock = HotkeyBinding::from_press(KeyPress { key: Key::NumLock, modifiers: 0 }, Platform::Mac);
        assert_eq!(num_lock.display_text(Platform::Mac).as_deref(), Some("Num Lock"));
    }

    #[test]
    fn settings_upgrades_follow_java() {
        // Version 0 stored Java VK codes (VK_F1 = 0x70) -> VC (59) -> VK again on Windows.
        let mut b = [HotkeyBinding { code: 0x70, modifier: 0 }, HotkeyBinding::UNBOUND];
        assert_eq!(upgrade_hotkey_settings(0, Platform::Windows, &mut b), 3);
        assert_eq!(b[0].code, 0x70);
        assert_eq!(b[1], HotkeyBinding::UNBOUND);
        let mut linux = [HotkeyBinding { code: 59, modifier: 0 }];
        assert_eq!(upgrade_hotkey_settings(2, Platform::Linux, &mut linux), 3);
        assert_eq!(linux[0].code, 59 | (1 << 16));
        let mut mac = [HotkeyBinding { code: 0x7A, modifier: 0 }]; // raw mac F1
        upgrade_hotkey_settings(2, Platform::Mac, &mut mac);
        assert_eq!(mac[0].code, 59 | (1 << 16));
    }
}
