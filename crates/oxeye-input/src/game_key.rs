//! Keys as Minecraft names them in `options.txt`, which are physical positions on a US keyboard.

use rdev::Key as RKey;

/// Name after `key.keyboard.`, scan code (also the number older versions store), key to press and how to show it.
const KEYS: [(&str, u16, RKey, &str); 47] = [
    ("1", 0x02, RKey::Num1, "1"),
    ("2", 0x03, RKey::Num2, "2"),
    ("3", 0x04, RKey::Num3, "3"),
    ("4", 0x05, RKey::Num4, "4"),
    ("5", 0x06, RKey::Num5, "5"),
    ("6", 0x07, RKey::Num6, "6"),
    ("7", 0x08, RKey::Num7, "7"),
    ("8", 0x09, RKey::Num8, "8"),
    ("9", 0x0A, RKey::Num9, "9"),
    ("0", 0x0B, RKey::Num0, "0"),
    ("minus", 0x0C, RKey::Minus, "-"),
    ("equal", 0x0D, RKey::Equal, "="),
    ("q", 0x10, RKey::KeyQ, "Q"),
    ("w", 0x11, RKey::KeyW, "W"),
    ("e", 0x12, RKey::KeyE, "E"),
    ("r", 0x13, RKey::KeyR, "R"),
    ("t", 0x14, RKey::KeyT, "T"),
    ("y", 0x15, RKey::KeyY, "Y"),
    ("u", 0x16, RKey::KeyU, "U"),
    ("i", 0x17, RKey::KeyI, "I"),
    ("o", 0x18, RKey::KeyO, "O"),
    ("p", 0x19, RKey::KeyP, "P"),
    ("left.bracket", 0x1A, RKey::LeftBracket, "["),
    ("right.bracket", 0x1B, RKey::RightBracket, "]"),
    ("a", 0x1E, RKey::KeyA, "A"),
    ("s", 0x1F, RKey::KeyS, "S"),
    ("d", 0x20, RKey::KeyD, "D"),
    ("f", 0x21, RKey::KeyF, "F"),
    ("g", 0x22, RKey::KeyG, "G"),
    ("h", 0x23, RKey::KeyH, "H"),
    ("j", 0x24, RKey::KeyJ, "J"),
    ("k", 0x25, RKey::KeyK, "K"),
    ("l", 0x26, RKey::KeyL, "L"),
    ("semicolon", 0x27, RKey::SemiColon, ";"),
    ("apostrophe", 0x28, RKey::Quote, "'"),
    ("grave.accent", 0x29, RKey::BackQuote, "`"),
    ("backslash", 0x2B, RKey::BackSlash, "\\"),
    ("z", 0x2C, RKey::KeyZ, "Z"),
    ("x", 0x2D, RKey::KeyX, "X"),
    ("c", 0x2E, RKey::KeyC, "C"),
    ("v", 0x2F, RKey::KeyV, "V"),
    ("b", 0x30, RKey::KeyB, "B"),
    ("n", 0x31, RKey::KeyN, "N"),
    ("m", 0x32, RKey::KeyM, "M"),
    ("comma", 0x33, RKey::Comma, ","),
    ("period", 0x34, RKey::Dot, "."),
    ("slash", 0x35, RKey::Slash, "/"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameKey {
    pub(crate) scan: u16,
    pub(crate) key: RKey,
    label: &'static str,
}

impl GameKey {
    /// The key Ninjabrain Bot asks players to bind to "Open Command".
    pub const K: Self = Self { scan: 0x25, key: RKey::KeyK, label: "K" };
    pub(crate) const C: Self = Self { scan: 0x2E, key: RKey::KeyC, label: "C" };
    pub(crate) const V: Self = Self { scan: 0x2F, key: RKey::KeyV, label: "V" };
    pub(crate) const ENTER: Self = Self { scan: 0x1C, key: RKey::Return, label: "Enter" };
    /// Paste is Cmd+V on macOS and Ctrl+V elsewhere.
    pub(crate) const PASTE_MODIFIER: Self = Self {
        scan: 0x1D,
        key: if cfg!(target_os = "macos") { RKey::MetaLeft } else { RKey::ControlLeft },
        label: "Ctrl",
    };

    /// Reads `key.keyboard.slash` (1.13+) or `53` (older). `None` for unbound keys, mouse buttons and keys that
    /// oxeye doesn't press.
    pub fn from_minecraft(value: &str) -> Option<Self> {
        let name = value.strip_prefix("key.keyboard.");
        let number: Option<u16> = value.parse().ok();
        KEYS.iter()
            .find(|(key, scan, ..)| name == Some(key) || number == Some(*scan))
            .map(|(_, scan, key, label)| Self { scan: *scan, key: *key, label })
    }

    pub fn label(&self) -> &'static str {
        self.label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_and_old_numbers() {
        let slash = GameKey::from_minecraft("key.keyboard.slash").unwrap();
        assert_eq!((slash.scan, slash.label()), (0x35, "/"));
        assert_eq!(GameKey::from_minecraft("53"), Some(slash), "1.12 and older");
        assert_eq!(GameKey::from_minecraft("key.keyboard.k"), Some(GameKey::K));
        assert_eq!(GameKey::from_minecraft("key.keyboard.v"), Some(GameKey::V));
        for unusable in ["key.keyboard.unknown", "key.mouse.4", "0", "-98", "", "key.keyboard.keypad.1"] {
            assert_eq!(GameKey::from_minecraft(unusable), None, "{unusable}");
        }
    }
}
