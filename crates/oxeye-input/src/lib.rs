//! Input side of Ninjabrain Bot: clipboard parsing and watching, hotkeys and key capture.
//! Ports `ninjabrainbot.io` (`ClipboardReader`, `KeyConverter`, `KeyboardListener`, `HotkeyPreference`) and the
//! parsing in `ninjabrainbot.model.datastate.endereye`.

pub mod clipboard;
pub mod game_key;
pub mod hotkey;
pub mod java_parse;
mod key_tables;
pub mod keys;
pub mod listener;
pub mod mac_hook;
pub mod model_glue;
pub mod presser;
pub mod watcher;
pub mod wayland;
pub mod windows_hook;

pub use clipboard::{
    parse_clipboard, parse_clipboard_with, parse_f3c, parse_f3c_with, parse_f3i, parse_input_1_12, ClipboardInput,
    F3CData, F3IData, InputData1_12, WorldNames,
};
pub use game_key::GameKey;
pub use hotkey::{HotkeyAction, HotkeyBinding, KeyPress, Platform};
pub use keys::Key;
pub use listener::{CaptureResult, GlobalHotkeyBackend, KeyboardListener};
pub use model_glue::{hotkey_action, model_hotkey};
pub use presser::KeyPresser;
pub use watcher::ClipboardReader;
