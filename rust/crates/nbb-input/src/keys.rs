//! Platform-neutral key identity. Rows come from the Java `KeyConverter` / JNativeHook `VC_*` constants.

use global_hotkey::hotkey::Code;

macro_rules! key_table {
    ($($var:ident, $name:literal, $vc:literal, $numpad:literal, $vk:literal, $code:expr, $rdev:expr;)*) => {
        /// A physical key. Numpad variants share the JNativeHook `VC_*` code of the top-row key and differ by location.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($var,)*
            /// A code the table does not know; the raw stored integer is preserved.
            Raw(i32),
        }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$var,)*];

            /// JNativeHook `VC_*` code and whether the key has numpad location.
            pub fn native(self) -> Option<(i32, bool)> {
                match self { $(Key::$var => Some(($vc, $numpad)),)* Key::Raw(_) => None }
            }

            /// Windows virtual-key code, as reported by `NativeKeyEvent.getRawCode()` on Windows.
            pub fn windows_vk(self) -> Option<i32> {
                match self { $(Key::$var if $vk != 0 => Some($vk),)* _ => None }
            }

            pub fn display_name(self) -> Option<&'static str> {
                match self { $(Key::$var => Some($name),)* Key::Raw(_) => None }
            }

            pub fn code(self) -> Option<Code> {
                match self { $(Key::$var => Some($code),)* Key::Raw(_) => None }
            }

            pub fn from_rdev(key: rdev::Key) -> Option<Key> {
                $(if Some(key) == $rdev { return Some(Key::$var); })*
                None
            }

            fn from_native_exact(vc: i32, numpad: bool) -> Option<Key> {
                $(if $vc == vc && $numpad == numpad { return Some(Key::$var); })*
                None
            }

            fn from_windows_vk_table(vk: i32) -> Option<Key> {
                $(if $vk != 0 && $vk == vk { return Some(Key::$var); })*
                None
            }
        }
    };
}

include!("key_table_rows.rs");

impl Key {
    /// Decodes a JNativeHook key code plus location (numpad falls back to the plain key if there is no numpad variant).
    pub fn from_native(vc: i32, numpad: bool) -> Key {
        Key::from_native_exact(vc, numpad)
            .or_else(|| Key::from_native_exact(vc, !numpad))
            .unwrap_or(Key::Raw(vc))
    }

    pub fn from_windows_vk(vk: i32) -> Key {
        Key::from_windows_vk_table(vk).unwrap_or(Key::Raw(vk))
    }

    pub fn is_modifier(self) -> bool {
        matches!(self, Key::Shift | Key::Control | Key::Alt)
    }
}
