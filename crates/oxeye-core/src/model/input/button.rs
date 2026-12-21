use crate::endereye::ThrowTrust;
use crate::model::actions::alladvancements::RemoveStructureAction;
use crate::model::actions::common::{ResetAction, SetFossilAction};
use crate::model::actions::endereye::{RemoveEnderEyeThrowAction, ToggleThrowTrustAction};
use crate::model::datastate::alladvancements::AllAdvancementsStructureType;
use crate::model::ModelState;

pub struct ButtonInputHandler;

impl ButtonInputHandler {
    /// Ninjabrain Bot 1.5.2 has no trust or ignore overrides.
    pub fn trust_overrides_available(model: &ModelState) -> bool {
        !model.verified_run_mode()
    }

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

    /// Ignores the throw, or lets the model decide again. Does nothing in verified-run mode.
    pub fn on_toggle_ignore_throw_button_pressed(model: &mut ModelState, throw_index: usize) {
        if !Self::trust_overrides_available(model) {
            return;
        }
        model.execute_immediately(&[&ToggleThrowTrustAction::new(throw_index, ThrowTrust::Ignored)]);
    }

    /// Marks the throw as never botched, or lets the model decide again. Does nothing in verified-run mode.
    pub fn on_toggle_trust_throw_button_pressed(model: &mut ModelState, throw_index: usize) {
        if !Self::trust_overrides_available(model) {
            return;
        }
        model.execute_immediately(&[&ToggleThrowTrustAction::new(throw_index, ThrowTrust::Trusted)]);
    }

    pub fn on_remove_all_advancements_structure_button_pressed(
        model: &mut ModelState,
        structure_type: AllAdvancementsStructureType,
    ) {
        model.execute_immediately(&[&RemoveStructureAction::new(structure_type)]);
    }
}
