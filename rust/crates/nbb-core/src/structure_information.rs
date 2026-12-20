use crate::math;
use crate::position::{OverworldPosition, OverworldRay, PlayerPosition};

/// Player-relative information about a structure: the player-dependent part of Java's
/// `StructureInformation`, recomputed whenever the player moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StructureInformation {
    /// Truncated overworld blocks.
    pub overworld_distance: i32,
    /// Yaw (degrees) from the player to the structure.
    pub travel_angle: f64,
    /// `travel_angle` minus the player's yaw, in [-180, 180].
    pub travel_angle_difference: f64,
    pub player_is_in_nether: bool,
}

impl StructureInformation {
    pub fn new(structure: &impl OverworldPosition, player: &PlayerPosition) -> Self {
        let overworld_distance = structure.distance_in_overworld(player) as i32;
        let x_diff = structure.x_in_overworld() - player.x_in_overworld();
        let z_diff = structure.z_in_overworld() - player.z_in_overworld();
        let angle_to_structure = -math::atan2(x_diff, z_diff) * 180.0 / std::f64::consts::PI;
        let mut angle_difference = (angle_to_structure - player.horizontal_angle()) % 360.0;
        if angle_difference > 180.0 {
            angle_difference -= 360.0;
        }
        if angle_difference < -180.0 {
            angle_difference += 360.0;
        }
        Self {
            overworld_distance,
            travel_angle: angle_to_structure,
            travel_angle_difference: angle_difference,
            player_is_in_nether: player.is_in_nether(),
        }
    }

    pub fn nether_distance(&self) -> i32 {
        self.overworld_distance / 8
    }

    /// Distance in the player's dimension.
    pub fn format_distance_in_players_dimension(&self) -> String {
        let d = if self.player_is_in_nether { self.nether_distance() } else { self.overworld_distance };
        d.to_string()
    }

    pub fn travel_angle_diff_color(&self) -> f32 {
        (1.0 - self.travel_angle_difference.abs() / 180.0) as f32
    }
}
