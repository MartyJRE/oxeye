use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dimension {
    Overworld,
    Nether,
    End,
}

pub trait OverworldPosition {
    fn x_in_overworld(&self) -> f64;
    fn z_in_overworld(&self) -> f64;

    fn distance_in_overworld(&self, other: &impl OverworldPosition) -> f64 {
        let dx = self.x_in_overworld() - other.x_in_overworld();
        let dz = self.z_in_overworld() - other.z_in_overworld();
        (dx * dx + dz * dz).sqrt()
    }
}

pub trait OverworldRay: OverworldPosition {
    /// In degrees, Minecraft yaw convention.
    fn horizontal_angle(&self) -> f64;
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub z: f64,
}

impl OverworldPosition for Position {
    fn x_in_overworld(&self) -> f64 {
        self.x
    }
    fn z_in_overworld(&self) -> f64 {
        self.z
    }
}

/// Player position as reported by F3+C (detailed) or F3+I / manual input (limited).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlayerPosition {
    pub x_in_player_dimension: f64,
    pub z_in_player_dimension: f64,
    /// Only present for detailed (F3+C) positions.
    pub y_in_player_dimension: Option<f64>,
    pub horizontal_angle: f64,
    /// Only present for detailed (F3+C) positions, in degrees.
    pub vertical_angle: Option<f64>,
    pub dimension: Dimension,
    pub correction_increments: i32,
}

impl PlayerPosition {
    pub fn is_in_overworld(&self) -> bool {
        self.dimension == Dimension::Overworld
    }
    pub fn is_in_nether(&self) -> bool {
        self.dimension == Dimension::Nether
    }
    pub fn is_in_end(&self) -> bool {
        self.dimension == Dimension::End
    }
    pub fn looking_below_horizon(&self) -> bool {
        self.vertical_angle.is_some_and(|a| a > 0.0)
    }
}

impl OverworldPosition for PlayerPosition {
    fn x_in_overworld(&self) -> f64 {
        match self.dimension {
            Dimension::Nether => self.x_in_player_dimension * 8.0,
            _ => self.x_in_player_dimension,
        }
    }
    fn z_in_overworld(&self) -> f64 {
        match self.dimension {
            Dimension::Nether => self.z_in_player_dimension * 8.0,
            _ => self.z_in_player_dimension,
        }
    }
}

impl OverworldRay for PlayerPosition {
    fn horizontal_angle(&self) -> f64 {
        self.horizontal_angle
    }
}
