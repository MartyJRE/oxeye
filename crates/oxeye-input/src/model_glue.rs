//! Conversions into the plain-data inputs of `oxeye_core::model`, which cannot depend on this crate.

use oxeye_core::model::input_data as model;

use crate::clipboard::{ClipboardInput, F3IData};
use crate::hotkey::HotkeyAction;

impl From<F3IData> for model::F3IData {
    fn from(data: F3IData) -> Self {
        Self { x: data.x, y: data.y, z: data.z }
    }
}

impl From<ClipboardInput> for model::ClipboardInput {
    fn from(input: ClipboardInput) -> Self {
        match input {
            ClipboardInput::Detailed(position) => model::ClipboardInput::Detailed(position),
            ClipboardInput::Limited(position) => model::ClipboardInput::Limited(position),
            ClipboardInput::F3I(data) => model::ClipboardInput::F3I(data.into()),
        }
    }
}

/// The hotkey that triggers `hotkey`, for commands that arrive without a key press (the HTTP API).
pub fn hotkey_action(hotkey: model::Hotkey) -> HotkeyAction {
    match hotkey {
        model::Hotkey::Increment => HotkeyAction::Increment,
        model::Hotkey::Decrement => HotkeyAction::Decrement,
        model::Hotkey::Reset => HotkeyAction::Reset,
        model::Hotkey::Undo => HotkeyAction::Undo,
        model::Hotkey::Redo => HotkeyAction::Redo,
        model::Hotkey::AltStd => HotkeyAction::AltStd,
        model::Hotkey::Lock => HotkeyAction::Lock,
        model::Hotkey::Boat => HotkeyAction::Boat,
        model::Hotkey::Mod360 => HotkeyAction::Mod360,
        model::Hotkey::ToggleAllAdvancementsMode => HotkeyAction::ToggleAllAdvancementsMode,
        model::Hotkey::ToggleIgnoreLastThrow => HotkeyAction::ToggleIgnoreLastThrow,
        model::Hotkey::KeepOnlyMostRecentThrow => HotkeyAction::KeepOnlyMostRecentThrow,
        model::Hotkey::IncrementByN => HotkeyAction::IncrementByN,
        model::Hotkey::DecrementByN => HotkeyAction::DecrementByN,
        model::Hotkey::HalfIncrement => HotkeyAction::HalfIncrement,
        model::Hotkey::HalfDecrement => HotkeyAction::HalfDecrement,
    }
}

/// `None` for hotkeys the model does not handle (minimize is a window concern).
pub fn model_hotkey(action: HotkeyAction) -> Option<model::Hotkey> {
    Some(match action {
        HotkeyAction::Increment => model::Hotkey::Increment,
        HotkeyAction::Decrement => model::Hotkey::Decrement,
        HotkeyAction::Reset => model::Hotkey::Reset,
        HotkeyAction::Undo => model::Hotkey::Undo,
        HotkeyAction::Redo => model::Hotkey::Redo,
        HotkeyAction::AltStd => model::Hotkey::AltStd,
        HotkeyAction::Lock => model::Hotkey::Lock,
        HotkeyAction::Boat => model::Hotkey::Boat,
        HotkeyAction::Mod360 => model::Hotkey::Mod360,
        HotkeyAction::ToggleAllAdvancementsMode => model::Hotkey::ToggleAllAdvancementsMode,
        HotkeyAction::ToggleIgnoreLastThrow => model::Hotkey::ToggleIgnoreLastThrow,
        HotkeyAction::KeepOnlyMostRecentThrow => model::Hotkey::KeepOnlyMostRecentThrow,
        HotkeyAction::IncrementByN => model::Hotkey::IncrementByN,
        HotkeyAction::DecrementByN => model::Hotkey::DecrementByN,
        HotkeyAction::HalfIncrement => model::Hotkey::HalfIncrement,
        HotkeyAction::HalfDecrement => model::Hotkey::HalfDecrement,
        HotkeyAction::Minimize => return None,
    })
}
