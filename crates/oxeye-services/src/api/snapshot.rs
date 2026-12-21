//! The immutable copy of the model state that the HTTP server renders from.

use oxeye_core::endereye::EnderEyeThrowType;
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType;
use oxeye_core::model::datastate::boat::BoatState;
use oxeye_core::model::datastate::result_type::ResultType;
use oxeye_core::model::information::{InformationMessageSeverity, InformationMessageType};
use oxeye_core::model::ModelState;
use oxeye_core::position::{OverworldPosition, OverworldRay};

use oxeye_core::blind::BlindEvaluation;

#[derive(Debug, Clone, PartialEq)]
pub struct PredictionData {
    pub certainty: f64,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub overworld_distance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EyeThrowData {
    pub x_in_overworld: f64,
    pub z_in_overworld: f64,
    pub angle: f64,
    pub angle_without_correction: f64,
    pub correction: f64,
    pub correction_increments: i32,
    pub error: f64,
    pub throw_type: EnderEyeThrowType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPositionData {
    pub is_in_overworld: bool,
    pub is_in_nether: bool,
    pub x_in_overworld: f64,
    pub z_in_overworld: f64,
    pub horizontal_angle: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructureData {
    pub x_in_overworld: f64,
    pub z_in_overworld: f64,
    pub overworld_distance: i32,
    pub travel_angle: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlindData {
    pub x: f64,
    pub z: f64,
    pub highroll_probability: f64,
    pub highroll_threshold: f64,
    pub average_distance: f64,
    pub improve_direction: f64,
    pub improve_distance: f64,
    pub evaluation: BlindEvaluation,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivineData {
    pub fossil_x: i32,
    pub formatted_highroll_coords: String,
    pub formatted_safe_coords: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageData {
    pub severity: InformationMessageSeverity,
    pub message_type: InformationMessageType,
    pub message: String,
}

/// Everything the API queries read, copied out of [`ModelState`] so that the server never touches the model.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiSnapshot {
    pub result_type: ResultType,
    pub predictions: Vec<PredictionData>,
    pub eye_throws: Vec<EyeThrowData>,
    pub player_position: Option<PlayerPositionData>,
    pub all_advancements_mode_enabled: bool,
    /// One entry per [`AllAdvancementsStructureType::ALL`], `None` where the structure has no position.
    pub structures: Vec<(AllAdvancementsStructureType, Option<StructureData>)>,
    pub has_divine: bool,
    pub blind_result: Option<BlindData>,
    pub divine_result: Option<DivineData>,
    pub boat_angle: Option<f32>,
    pub boat_state: BoatState,
    pub information_messages: Vec<MessageData>,
}

impl ApiSnapshot {
    pub fn from_model(model: &ModelState) -> Self {
        let player = model.player_position();
        let result = model.calculator_result().filter(|r| r.success());
        let predictions = match result {
            Some(result) => result
                .top_predictions()
                .iter()
                .map(|p| PredictionData {
                    certainty: p.chunk.weight,
                    chunk_x: p.chunk.x,
                    chunk_z: p.chunk.z,
                    // Java throws a NullPointerException without a player position, which the server never sees
                    // because predictions only exist once a throw was measured.
                    overworld_distance: player.map_or(0.0, |player| p.position().distance_in_overworld(player)),
                })
                .collect(),
            None => Vec::new(),
        };
        let best = result.map(|r| *r.best_prediction());
        let eye_throws = model
            .throws()
            .iter()
            .map(|t| EyeThrowData {
                x_in_overworld: t.x_in_overworld(),
                z_in_overworld: t.z_in_overworld(),
                angle: t.horizontal_angle(),
                angle_without_correction: t.horizontal_angle_without_correction,
                correction: t.correction,
                correction_increments: t.correction_increments,
                error: best.map_or(0.0, |p| p.angle_error(t)),
                throw_type: t.throw_type,
            })
            .collect();
        let structures = AllAdvancementsStructureType::ALL
            .iter()
            .map(|&t| {
                let data = model.all_advancements_structure_information(t).zip(model.all_advancements_position(t)).map(
                    |(info, position)| StructureData {
                        x_in_overworld: position.x_in_overworld(),
                        z_in_overworld: position.z_in_overworld(),
                        overworld_distance: info.overworld_distance,
                        travel_angle: info.travel_angle,
                    },
                );
                (t, data)
            })
            .collect();
        Self {
            result_type: model.result_type(),
            predictions,
            eye_throws,
            player_position: player.map(|p| PlayerPositionData {
                is_in_overworld: p.is_in_overworld(),
                is_in_nether: p.is_in_nether(),
                x_in_overworld: p.x_in_overworld(),
                z_in_overworld: p.z_in_overworld(),
                horizontal_angle: p.horizontal_angle(),
            }),
            all_advancements_mode_enabled: model.all_advancements_mode_enabled(),
            structures,
            has_divine: model.divine_context().has_divine(),
            blind_result: model.blind_result().map(|b| BlindData {
                x: b.x,
                z: b.z,
                highroll_probability: b.highroll_probability,
                highroll_threshold: b.highroll_threshold,
                average_distance: b.average_distance,
                improve_direction: b.improve_direction,
                improve_distance: b.improve_distance,
                evaluation: b.evaluation,
            }),
            divine_result: model.divine_result().map(|d| DivineData {
                fossil_x: d.fossil.x,
                formatted_highroll_coords: d.format_highroll_coords(),
                formatted_safe_coords: d.format_safe_coords(),
            }),
            boat_angle: model.boat_data_state().boat_angle(),
            boat_state: model.boat_data_state().boat_state(),
            information_messages: model
                .information_messages()
                .map(|m| MessageData { severity: m.severity, message_type: m.message_type, message: m.message() })
                .collect(),
        }
    }
}
