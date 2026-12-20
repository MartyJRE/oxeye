//! Port of `model.input`: decides how inputs (player positions, F3+I locations, hotkeys, button presses,
//! world changes) become actions. The handlers are stateless except [`ActiveInstanceInputHandler`].

mod active_instance;
mod button;
mod f3i;
mod hotkey;
mod player_position;

pub use active_instance::ActiveInstanceInputHandler;
pub use button::ButtonInputHandler;
pub use f3i::F3ILocationInputHandler;
pub use hotkey::HotkeyInputHandler;
pub use player_position::{EnderEyeThrowFactory, PlayerPositionInputHandler};

use crate::model::input_data::ClipboardInput;
use crate::model::ModelState;

/// What the clipboard source wires up in Java: positions to the player position handler, F3+I to the F3+I handler.
pub fn on_clipboard_input(model: &mut ModelState, input: ClipboardInput) {
    match input {
        ClipboardInput::Detailed(position) => {
            PlayerPositionInputHandler::on_new_detailed_player_position_inputted(model, position)
        }
        ClipboardInput::Limited(position) => {
            PlayerPositionInputHandler::on_new_limited_player_position_inputted(model, position)
        }
        ClipboardInput::F3I(data) => F3ILocationInputHandler::on_new_f3i_location(model, data),
    }
}
