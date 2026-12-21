//! Port of `model.datastate.blind`.

use serde::{Deserialize, Serialize};

use crate::position::PlayerPosition;
use crate::stronghold::Ring;

/// A position in the nether, in nether blocks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BlindPosition {
    pub x: f64,
    pub z: f64,
}

impl BlindPosition {
    pub fn new(x: f64, z: f64) -> Self {
        Self { x, z }
    }

    pub fn from_player_position(player_position: &PlayerPosition) -> Self {
        Self::new(player_position.x_in_player_dimension, player_position.z_in_player_dimension)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BlindEvaluation {
    Excellent,
    HighrollGood,
    HighrollOkay,
    BadButInRing,
    Bad,
    NotInRing,
}

impl BlindEvaluation {
    /// Colour value in [0, 1] and i18n key, as `BlindResult.evaluation()`.
    pub fn value_and_key(self) -> (f32, &'static str) {
        match self {
            BlindEvaluation::Excellent => (1.0, "blind_excellent"),
            BlindEvaluation::HighrollGood => (0.9, "blind_good_highroll"),
            BlindEvaluation::HighrollOkay => (0.7, "blind_okay_highroll"),
            BlindEvaluation::BadButInRing => (0.5, "blind_bad_in_ring"),
            BlindEvaluation::Bad => (0.2, "blind_bad"),
            BlindEvaluation::NotInRing => (0.0, "blind_not_in_ring"),
        }
    }
}

/// Port of `BlindResult`. Coordinates and distances are nether blocks except `average_distance`
/// (overworld blocks); `improve_direction` is in radians (`Coords.getPhi` convention).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlindResult {
    pub x: f64,
    pub z: f64,
    pub highroll_probability: f64,
    pub highroll_threshold: f64,
    pub average_distance: f64,
    pub avg_distance_derivative: f64,
    pub ninetieth_percentile_derivative: f64,
    pub improve_direction: f64,
    pub improve_distance: f64,
    pub opt_highroll_prob: f64,
    pub evaluation: BlindEvaluation,
}

impl BlindResult {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: f64,
        z: f64,
        highroll_probability: f64,
        highroll_threshold: f64,
        average_distance: f64,
        avg_distance_derivative: f64,
        ninetieth_percentile_derivative: f64,
        improve_direction: f64,
        improve_distance: f64,
        opt_highroll_prob: f64,
    ) -> Self {
        let mut result = Self {
            x,
            z,
            highroll_probability,
            highroll_threshold,
            average_distance,
            avg_distance_derivative: if avg_distance_derivative.is_nan() { 0.0 } else { avg_distance_derivative },
            ninetieth_percentile_derivative: if ninetieth_percentile_derivative.is_nan() {
                0.0
            } else {
                ninetieth_percentile_derivative
            },
            improve_direction,
            improve_distance,
            opt_highroll_prob,
            evaluation: BlindEvaluation::NotInRing,
        };
        result.evaluation = result.blind_evaluation();
        result
    }

    pub fn evaluation_value_and_key(&self) -> (f32, &'static str) {
        self.evaluation.value_and_key()
    }

    fn blind_evaluation(&self) -> BlindEvaluation {
        if Ring::containing((self.x * self.x + self.z * self.z).sqrt() / 2.0).is_none() {
            return BlindEvaluation::NotInRing;
        }
        // prevents divine from showing "Excellent" when not in a sector
        if self.highroll_probability / self.opt_highroll_prob < 0.01 {
            return BlindEvaluation::Bad;
        }
        let avg_speed = self.avg_distance_derivative.abs();
        let highroll_speed = self.ninetieth_percentile_derivative.abs();
        if avg_speed < 1.0 && highroll_speed < 1.0 {
            BlindEvaluation::Excellent
        } else if highroll_speed < 2.0 {
            BlindEvaluation::HighrollGood
        } else if highroll_speed < 4.0 {
            BlindEvaluation::HighrollOkay
        } else if highroll_speed < 8.0 {
            BlindEvaluation::BadButInRing
        } else {
            BlindEvaluation::Bad
        }
    }
}
