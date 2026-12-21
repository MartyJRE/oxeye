use crate::calibration::{classify_game_height, ViewClass};
use crate::endereye::{EnderEyeThrow, EnderEyeThrowType};
use crate::model::actions::alladvancements::TryAddAllAdvancementsStructureAction;
use crate::model::actions::boat::{ReduceBoatAngleMod360Action, SetBoatAngleAction};
use crate::model::actions::common::SetPlayerPositionAction;
use crate::model::actions::endereye::{AddEnderEyeThrowAction, ChangeLastAngleAction};
use crate::model::actions::util::JointAction;
use crate::model::actions::Action;
use crate::model::ModelState;
use crate::position::{OverworldPosition, PlayerPosition};
use crate::preferences::{AngleAdjustmentType, Preferences};

/// Port of `EnderEyeThrowFactory`.
pub struct EnderEyeThrowFactory;

impl EnderEyeThrowFactory {
    fn boat_angle(model: &ModelState) -> Option<f32> {
        if model.effective_preferences().use_precise_angle {
            model.boat_data_state().boat_angle()
        } else {
            None
        }
    }

    pub fn create_from_detailed_player_position(model: &ModelState, position: &PlayerPosition) -> EnderEyeThrow {
        let preferences: &Preferences = model.effective_preferences();
        let throw = match Self::boat_angle(model) {
            Some(boat_angle) => EnderEyeThrow::boat(
                position,
                preferences.sensitivity_automatic,
                preferences.crosshair_correction,
                boat_angle,
            ),
            None => EnderEyeThrow::normal(position, preferences.crosshair_correction),
        };
        let throw = if preferences.auto_detect_game_view {
            throw.with_detected_view(model.detected_game_view())
        } else {
            throw
        };
        throw.with_zoomed(Self::uses_zoomed_sigma(preferences, &throw, model.display_height()))
    }

    /// Whether a new F3+C throw gets the zoomed σ: `sigma_by_view` is on, it is a normal (not boat) throw and the
    /// player measures zoomed. A tall window shows that, but tools like Toolscreen's EyeZoom leave the window as it is, so
    /// having chosen the tall resolution adjustment, which only makes sense for zoomed measuring, counts as well.
    pub fn uses_zoomed_sigma(preferences: &Preferences, throw: &EnderEyeThrow, display_height: Option<f64>) -> bool {
        preferences.sigma_by_view
            && throw.throw_type == EnderEyeThrowType::Normal
            && (preferences.angle_adjustment_type == AngleAdjustmentType::Tall
                || classify_game_height(
                    throw.detected_height,
                    display_height,
                    f64::from(preferences.resolution_height),
                ) == ViewClass::Tall)
    }

    pub fn create_from_limited_player_position(model: &ModelState, position: &PlayerPosition) -> EnderEyeThrow {
        let preferences: &Preferences = model.effective_preferences();
        match Self::boat_angle(model) {
            Some(boat_angle) => EnderEyeThrow::boat(
                position,
                f64::from(preferences.sensitivity_manual),
                preferences.crosshair_correction,
                boat_angle,
            ),
            None => EnderEyeThrow::manual(position, preferences.crosshair_correction),
        }
    }
}

/// Decides if/how inputted player positions affect the data state.
pub struct PlayerPositionInputHandler;

impl PlayerPositionInputHandler {
    pub fn on_new_detailed_player_position_inputted(model: &mut ModelState, position: PlayerPosition) {
        let set_player_position = SetPlayerPositionAction::new(Some(position));
        match Self::action_for_detailed(model, &position) {
            None => model.execute_immediately(&[&set_player_position]),
            Some(action) => model.execute_immediately(&[&set_player_position, action.as_ref()]),
        }
    }

    fn action_for_detailed(model: &ModelState, position: &PlayerPosition) -> Option<Box<dyn Action>> {
        if model.locked() {
            return None;
        }
        if model.all_advancements_mode_enabled() {
            return Some(Box::new(TryAddAllAdvancementsStructureAction::new(*position)));
        }
        let preferences = model.effective_preferences();
        if preferences.use_precise_angle && model.boat_data_state().entering_boat() {
            return Some(Box::new(SetBoatAngleAction::new(position.horizontal_angle, preferences.boat_error_limit)));
        }
        if preferences.use_precise_angle && model.boat_data_state().reducing_modulo_360() {
            return Some(Box::new(ReduceBoatAngleMod360Action::new(
                position.horizontal_angle,
                preferences.sensitivity_automatic,
            )));
        }
        if !position.is_in_overworld() || position.looking_below_horizon() {
            return None;
        }
        let throw_to_add = EnderEyeThrowFactory::create_from_detailed_player_position(model, position);
        if Self::should_skip_adding_throw(model, &throw_to_add) {
            return None;
        }
        Some(Box::new(AddEnderEyeThrowAction::new(throw_to_add)))
    }

    /// `position` must come from manual (pre 1.12) input.
    pub fn on_new_limited_player_position_inputted(model: &mut ModelState, position: PlayerPosition) {
        let set_player_position = SetPlayerPositionAction::new(Some(position));
        match Self::action_for_limited(model, &position) {
            None => model.execute_immediately(&[&set_player_position]),
            Some(action) => model.execute_immediately(&[&set_player_position, action.as_ref()]),
        }
    }

    fn action_for_limited(model: &ModelState, position: &PlayerPosition) -> Option<Box<dyn Action>> {
        if model.locked() || !position.is_in_overworld() {
            return None;
        }
        let throw_to_add = EnderEyeThrowFactory::create_from_limited_player_position(model, position);
        if Self::should_skip_adding_throw(model, &throw_to_add) {
            return None;
        }
        let add = AddEnderEyeThrowAction::new(throw_to_add);
        if position.correction_increments != 0 {
            return Some(Box::new(JointAction::new(add, ChangeLastAngleAction::new(position.correction_increments))));
        }
        Some(Box::new(add))
    }

    fn should_skip_adding_throw(model: &ModelState, throw_to_add: &EnderEyeThrow) -> bool {
        let Some(last_throw) = model.throws().last() else { return false };
        last_throw.x_in_overworld() == throw_to_add.x_in_overworld()
            && last_throw.z_in_overworld() == throw_to_add.z_in_overworld()
            && last_throw.horizontal_angle_without_correction == throw_to_add.horizontal_angle_without_correction
    }
}
