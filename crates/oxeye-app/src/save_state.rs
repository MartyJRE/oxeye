//! The model state kept between sessions (`DomainModelImportExportService`). The undo history is not kept.

use oxeye_core::divine::Fossil;
use oxeye_core::endereye::EnderEyeThrow;
use oxeye_core::model::actions::{Action, ActionContext};
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType;
use oxeye_core::model::datastate::boat::BoatState;
use oxeye_core::model::datastate::FundamentalState;
use oxeye_core::position::{PlayerPosition, Position};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedState {
    pub throws: Vec<EnderEyeThrow>,
    pub player_position: Option<PlayerPosition>,
    pub fossil: Option<Fossil>,
    pub locked: bool,
    pub entering_boat: bool,
    pub reducing_modulo_360: bool,
    pub boat_angle: Option<f32>,
    pub boat_state: BoatState,
    pub has_entered_end: bool,
    pub structures: Vec<(AllAdvancementsStructureType, Option<Position>)>,
}

const STORED_STRUCTURES: [AllAdvancementsStructureType; 7] = [
    AllAdvancementsStructureType::Spawn,
    AllAdvancementsStructureType::Outpost,
    AllAdvancementsStructureType::Monument,
    AllAdvancementsStructureType::DeepDark,
    AllAdvancementsStructureType::CityQuery,
    AllAdvancementsStructureType::ShulkerTransport,
    AllAdvancementsStructureType::GeneralLocation,
];

impl SavedState {
    pub fn capture(state: &FundamentalState) -> Self {
        Self {
            throws: state.throw_set.get().to_vec(),
            player_position: *state.player_position.get(),
            fossil: *state.fossil.get(),
            locked: *state.locked.get(),
            entering_boat: state.boat.entering_boat(),
            reducing_modulo_360: state.boat.reducing_modulo_360(),
            boat_angle: state.boat.boat_angle(),
            boat_state: state.boat.boat_state(),
            has_entered_end: *state.all_advancements.has_entered_end.get(),
            structures: STORED_STRUCTURES.iter().map(|&s| (s, state.all_advancements.position(s))).collect(),
        }
    }
}

/// Loads a [`SavedState`] into the model as one action.
pub struct RestoreAction(pub SavedState);

impl Action for RestoreAction {
    fn execute(&self, ctx: &mut ActionContext) {
        let saved = &self.0;
        let state = &mut *ctx.state;
        // A list longer than the capacity can only come from a damaged file.
        let count = saved.throws.len().min(state.throw_set.max_capacity());
        let _ = state.throw_set.set(&saved.throws[..count]);
        state.player_position.set(saved.player_position);
        state.fossil.set(saved.fossil);
        state.locked.set(saved.locked);
        // A boat state that the measurement flow can't leave again (#195, #115), one saved with the boat
        // measurement off, or one saved before anything was measured (when the default boat type may have
        // changed since) is replaced by the default.
        state.boat.entering_boat.set(saved.entering_boat);
        state.boat.reducing_modulo_360.set(saved.reducing_modulo_360);
        state.boat.boat_angle.set(saved.boat_angle);
        state.boat.boat_state.set(saved.boat_state);
        let untouched = saved.throws.is_empty() && saved.player_position.is_none();
        if !ctx.preferences.use_precise_angle || untouched {
            state.boat.reset();
        } else {
            state.boat.reset_if_inconsistent();
        }
        state.all_advancements.has_entered_end.set(saved.has_entered_end);
        for (structure, position) in &saved.structures {
            if *structure != AllAdvancementsStructureType::Stronghold {
                state.all_advancements.set_position(*structure, *position);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxeye_core::endereye::EnderEyeThrowType;
    use oxeye_core::model::ModelState;
    use oxeye_core::preferences::{DefaultBoatType, Preferences};

    fn saved_with_boat(boat_state: BoatState, entering: bool, angle: Option<f32>) -> SavedState {
        let state = FundamentalState::new(DefaultBoatType::Gray);
        SavedState {
            throws: vec![EnderEyeThrow::new(1.0, 2.0, 30.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal)],
            entering_boat: entering,
            boat_angle: angle,
            boat_state,
            ..SavedState::capture(&state)
        }
    }

    fn restored(preferences: Preferences, saved: SavedState) -> ModelState {
        let mut model = ModelState::new(preferences);
        model.execute_immediately(&[&RestoreAction(saved)]);
        model
    }

    fn precise(default_boat_type: DefaultBoatType) -> Preferences {
        Preferences { use_precise_angle: true, default_boat_type, ..Preferences::default() }
    }

    #[test]
    fn a_valid_boat_without_an_angle_is_not_restored() {
        let model = restored(precise(DefaultBoatType::Gray), saved_with_boat(BoatState::Valid, false, None));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
        assert!(model.boat_data_state().is_consistent());
        assert_eq!(model.throws().len(), 1);
    }

    #[test]
    fn measuring_without_entering_the_boat_is_not_restored() {
        let model = restored(precise(DefaultBoatType::Gray), saved_with_boat(BoatState::Measuring, false, None));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
    }

    #[test]
    fn a_consistent_boat_state_is_kept() {
        let model = restored(precise(DefaultBoatType::Gray), saved_with_boat(BoatState::Valid, false, Some(1.40625)));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Valid);
        assert_eq!(model.boat_data_state().boat_angle(), Some(1.40625));
    }

    #[test]
    fn the_boat_is_reset_when_the_boat_measurement_is_off() {
        let preferences = Preferences { use_precise_angle: false, ..Preferences::default() };
        let model = restored(preferences, saved_with_boat(BoatState::Valid, false, Some(0.0)));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
        assert_eq!(model.boat_data_state().boat_angle(), None);
    }

    #[test]
    fn an_untouched_save_follows_the_current_default_boat_type() {
        let mut saved = saved_with_boat(BoatState::Valid, false, Some(0.0));
        saved.throws.clear();
        let model = restored(precise(DefaultBoatType::Gray), saved);
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
    }

    #[test]
    fn changing_the_default_boat_type_updates_an_untouched_boat_and_what_reset_returns_to() {
        let mut model = ModelState::new(precise(DefaultBoatType::Green));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Valid);
        model.update_preferences(precise(DefaultBoatType::Gray));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
        model.update_preferences(precise(DefaultBoatType::Blue));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Measuring);
        model.reset();
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Measuring);
        model.update_preferences(precise(DefaultBoatType::Gray));
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
        model.reset();
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
    }

    #[test]
    fn coordinates_survive_the_save_file_exactly() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..200_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let value = (state >> 11) as f64 / (1u64 << 53) as f64 * 60_000.0 - 30_000.0;
            let back: f64 = serde_json::from_str(&serde_json::to_string(&value).unwrap()).unwrap();
            assert_eq!(back.to_bits(), value.to_bits(), "{value}");
        }
    }

    #[test]
    fn undo_does_not_bring_an_old_default_boat_back() {
        use oxeye_core::model::input::on_clipboard_input;
        let mut model = ModelState::new(precise(DefaultBoatType::Green));
        let throw = "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31";
        on_clipboard_input(&mut model, oxeye_input::parse_clipboard(throw).unwrap().into());
        model.update_preferences(precise(DefaultBoatType::Gray));
        model.undo();
        assert!(model.throws().is_empty(), "the change of the default is not a step of its own");
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
    }

    #[test]
    fn detected_view_survives_a_round_trip_and_old_files_still_load() {
        let throw = EnderEyeThrow::new(1.0, 2.0, 30.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal);
        let detected =
            throw.with_detected_view(oxeye_core::endereye::DetectedGameView { height: Some(16384.0), fov: Some(30.0) });
        let json = serde_json::to_string(&[detected, throw]).unwrap();
        let back: Vec<EnderEyeThrow> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, vec![detected, throw]);
        assert!(!serde_json::to_string(&throw).unwrap().contains("detected"));

        let old = r#"{"x":1.0,"z":2.0,"horizontal_angle_without_correction":30.0,"vertical_angle":-31.6,"correction":0.0,"correction_increments":0,"throw_type":"NORMAL"}"#;
        assert_eq!(serde_json::from_str::<EnderEyeThrow>(old).unwrap(), throw);
    }
}
