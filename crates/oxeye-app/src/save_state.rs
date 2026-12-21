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
        state.boat.entering_boat.set(saved.entering_boat);
        state.boat.reducing_modulo_360.set(saved.reducing_modulo_360);
        state.boat.boat_angle.set(saved.boat_angle);
        state.boat.boat_state.set(saved.boat_state);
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
