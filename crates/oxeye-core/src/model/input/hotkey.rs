use crate::model::actions::alladvancements::SetHasEnteredEndAction;
use crate::model::actions::boat::{ResetBoatStateAction, ToggleEnteringBoatAction, ToggleMod360IndicatorAction};
use crate::model::actions::common::{ResetAction, ToggleLockedAction};
use crate::model::actions::endereye::{
    ChangeLastAngleAction, KeepOnlyMostRecentThrowAction, ToggleAltStdOnLastThrowAction, ToggleThrowTrustAction,
};
use crate::model::datastate::boat::BoatState;
use crate::model::input_data::Hotkey;
use crate::model::ModelState;
use crate::preferences::AllAdvancementsToggleType;

pub struct HotkeyInputHandler;

impl HotkeyInputHandler {
    pub fn on_hotkey(model: &mut ModelState, hotkey: Hotkey) {
        if model.verified_run_mode() && !hotkey.in_ninjabrain_1_5_2() {
            return;
        }
        match hotkey {
            Hotkey::Reset => {
                if !model.locked() {
                    model.execute_immediately(&[&ResetAction]);
                }
            }
            Hotkey::Undo => {
                if !model.locked() {
                    model.undo();
                }
            }
            Hotkey::Redo => {
                if !model.locked() {
                    model.redo();
                }
            }
            Hotkey::Increment => Self::change_last_angle_if_not_locked(model, 1),
            Hotkey::Decrement => Self::change_last_angle_if_not_locked(model, -1),
            Hotkey::IncrementByN => {
                let n = model.effective_preferences().adjustment_multiple;
                Self::change_last_angle_if_not_locked(model, n);
            }
            Hotkey::DecrementByN => {
                let n = model.effective_preferences().adjustment_multiple;
                Self::change_last_angle_if_not_locked(model, -n);
            }
            Hotkey::HalfIncrement => Self::change_last_angle_by_half_steps(model, 1),
            Hotkey::HalfDecrement => Self::change_last_angle_by_half_steps(model, -1),
            Hotkey::KeepOnlyMostRecentThrow => {
                if Self::editable(model) {
                    model.execute_immediately(&[&KeepOnlyMostRecentThrowAction]);
                }
            }
            Hotkey::AltStd => {
                if Self::editable(model) {
                    model.execute_immediately(&[&ToggleAltStdOnLastThrowAction]);
                }
            }
            Hotkey::ToggleIgnoreLastThrow => {
                if Self::editable(model) {
                    model.execute_immediately(&[&ToggleThrowTrustAction::ignore_last()]);
                }
            }
            Hotkey::Boat => Self::toggle_entering_boat_if_not_locked(model),
            Hotkey::Mod360 => Self::toggle_mod_360_indicator_if_not_locked(model),
            Hotkey::Lock => model.execute_immediately(&[&ToggleLockedAction]),
            Hotkey::ToggleAllAdvancementsMode => {
                if model.effective_preferences().all_advancements_toggle_type == AllAdvancementsToggleType::Hotkey {
                    let has_entered_end = model.has_entered_end();
                    model.execute_immediately(&[&SetHasEnteredEndAction::new(!has_entered_end)]);
                }
            }
        }
    }

    /// Not locked and not in all advancements mode.
    fn editable(model: &ModelState) -> bool {
        !model.locked() && !model.all_advancements_mode_enabled()
    }

    fn change_last_angle_if_not_locked(model: &mut ModelState, correction_increments: i32) {
        if Self::editable(model) {
            model.execute_immediately(&[&ChangeLastAngleAction::new(correction_increments)]);
        }
    }

    fn change_last_angle_by_half_steps(model: &mut ModelState, half_steps: i32) {
        if model.effective_preferences().half_step_hotkeys && Self::editable(model) {
            model.execute_immediately(&[&ChangeLastAngleAction::half_steps(half_steps)]);
        }
    }

    fn toggle_entering_boat_if_not_locked(model: &mut ModelState) {
        if model.effective_preferences().use_precise_angle && Self::editable(model) {
            if model.boat_data_state().reducing_modulo_360() {
                model.execute_immediately(&[&ToggleMod360IndicatorAction, &ToggleEnteringBoatAction]);
            } else {
                model.execute_immediately(&[&ToggleEnteringBoatAction]);
            }
        }
    }

    fn toggle_mod_360_indicator_if_not_locked(model: &mut ModelState) {
        if model.effective_preferences().use_precise_angle
            && model.boat_data_state().boat_state() == BoatState::Valid
            && Self::editable(model)
        {
            model.execute_immediately(&[&ToggleMod360IndicatorAction]);
        }
    }

    /// Runs when `use_precise_angle` is switched off.
    pub fn reset_boat_state(model: &mut ModelState) {
        if !model.effective_preferences().use_precise_angle {
            model.execute_immediately(&[&ResetBoatStateAction]);
        }
    }
}
