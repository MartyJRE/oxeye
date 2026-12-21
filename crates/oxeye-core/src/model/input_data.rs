//! Plain-data inputs of the model, so it needs no dependency on the clipboard, hotkey or OS layers.
//! `oxeye-input` converts its `ClipboardInput` and `HotkeyAction` into these.

use crate::position::PlayerPosition;
use crate::version::McVersion;

/// `F3IData`: the block coordinates of an F3+I `/setblock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct F3IData {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// A recognised clipboard string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClipboardInput {
    /// F3+C.
    Detailed(PlayerPosition),
    /// Manual (pre 1.12) input.
    Limited(PlayerPosition),
    F3I(F3IData),
}

/// The hotkeys that act on the model (`HotkeyInputHandler`); minimize is purely a window concern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hotkey {
    Increment,
    Decrement,
    Reset,
    Undo,
    Redo,
    AltStd,
    Lock,
    Boat,
    Mod360,
    ToggleAllAdvancementsMode,
    /// Ignore the last throw, or stop ignoring it.
    ToggleIgnoreLastThrow,
    /// Remove all throws except the most recent one.
    KeepOnlyMostRecentThrow,
    /// Adjust the last throw by the configured number of steps.
    IncrementByN,
    DecrementByN,
    /// Adjust the last throw by half a step; needs the half-step preference.
    HalfIncrement,
    HalfDecrement,
}

impl Hotkey {
    pub const ALL: [Hotkey; 16] = [
        Hotkey::Increment,
        Hotkey::Decrement,
        Hotkey::Reset,
        Hotkey::Undo,
        Hotkey::Redo,
        Hotkey::AltStd,
        Hotkey::Lock,
        Hotkey::Boat,
        Hotkey::Mod360,
        Hotkey::ToggleAllAdvancementsMode,
        Hotkey::ToggleIgnoreLastThrow,
        Hotkey::KeepOnlyMostRecentThrow,
        Hotkey::IncrementByN,
        Hotkey::DecrementByN,
        Hotkey::HalfIncrement,
        Hotkey::HalfDecrement,
    ];

    /// Whether Ninjabrain Bot 1.5.2 has this hotkey; the others do nothing in verified-run mode.
    pub fn in_ninjabrain_1_5_2(self) -> bool {
        !matches!(
            self,
            Hotkey::ToggleIgnoreLastThrow
                | Hotkey::KeepOnlyMostRecentThrow
                | Hotkey::IncrementByN
                | Hotkey::DecrementByN
                | Hotkey::HalfIncrement
                | Hotkey::HalfDecrement
        )
    }
}

/// The active Minecraft world as far as the model cares (`IMinecraftWorldFile` plus its instance's version).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinecraftWorld {
    pub instance_name: String,
    pub name: String,
    /// The Minecraft version of the instance, when known.
    pub mc_version: Option<McVersion>,
    pub has_entered_end: bool,
}
