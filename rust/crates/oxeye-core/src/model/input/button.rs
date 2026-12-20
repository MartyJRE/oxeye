use crate::model::actions::alladvancements::RemoveStructureAction;
use crate::model::actions::common::{ResetAction, SetFossilAction};
use crate::model::actions::endereye::RemoveEnderEyeThrowAction;
use crate::model::datastate::alladvancements::AllAdvancementsStructureType;
use crate::model::ModelState;

pub struct ButtonInputHandler;

impl ButtonInputHandler {
    pub fn on_reset_button_pressed(model: &mut ModelState) {
        model.execute_immediately(&[&ResetAction]);
    }

    pub fn on_undo_button_pressed(model: &mut ModelState) {
        model.undo();
    }

    pub fn on_redo_button_pressed(model: &mut ModelState) {
        model.redo();
    }

    pub fn on_remove_fossil_button_pressed(model: &mut ModelState) {
        model.execute_immediately(&[&SetFossilAction::new(None)]);
    }

    /// `throw_index` is the position in the throw list.
    pub fn on_remove_throw_button_pressed(model: &mut ModelState, throw_index: usize) {
        model.execute_immediately(&[&RemoveEnderEyeThrowAction::new(throw_index)]);
    }

    pub fn on_remove_all_advancements_structure_button_pressed(
        model: &mut ModelState,
        structure_type: AllAdvancementsStructureType,
    ) {
        model.execute_immediately(&[&RemoveStructureAction::new(structure_type)]);
    }
}
