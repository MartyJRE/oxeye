use crate::endereye::EnderEyeThrow;
use crate::math;
use crate::position::{OverworldPosition, OverworldRay, PlayerPosition, Position};
use crate::structure_information::StructureInformation;
use crate::version::McVersion;

/// A candidate stronghold chunk with its posterior weight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub weight: f64,
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z, weight: 0.0 }
    }

    pub fn with_weight(x: i32, z: i32, weight: f64) -> Self {
        Self { x, z, weight }
    }

    /// Equality on coordinates only, as Java's `Chunk.equals`.
    pub fn same_chunk(&self, other: &Chunk) -> bool {
        self.x == other.x && self.z == other.z
    }

    pub fn chunk_distance_squared(&self, other: &Chunk) -> i32 {
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        dx * dx + dz * dz
    }

    pub fn four_four_x(&self) -> i32 {
        16 * self.x + 4
    }
    pub fn four_four_z(&self) -> i32 {
        16 * self.z + 4
    }
    pub fn eight_eight_x(&self) -> i32 {
        16 * self.x + 8
    }
    pub fn eight_eight_z(&self) -> i32 {
        16 * self.z + 8
    }
    pub fn nether_x(&self) -> i32 {
        2 * self.x
    }
    pub fn nether_z(&self) -> i32 {
        2 * self.z
    }

    pub fn is_neighboring(&self, other: &Chunk) -> bool {
        (self.x - other.x).abs() <= 1 && (self.z - other.z).abs() <= 1
    }

    /// Distance in whole blocks (truncated) from the given position to the stronghold.
    pub fn overworld_distance(&self, version: McVersion, t: &impl OverworldPosition) -> i32 {
        let offset = version.stronghold_chunk_coord() as f64;
        let dx = 16.0 * self.x as f64 + offset - t.x_in_overworld();
        let dz = 16.0 * self.z as f64 + offset - t.z_in_overworld();
        (dx * dx + dz * dz).sqrt() as i32
    }

    /// Signed angle error in degrees, in [-180, 180].
    pub fn angle_error(&self, version: McVersion, t: &EnderEyeThrow) -> f64 {
        let offset = version.stronghold_chunk_coord() as f64;
        let dx = self.x as f64 * 16.0 + offset - t.x_in_overworld();
        let dz = self.z as f64 * 16.0 + offset - t.z_in_overworld();
        let gamma = -180.0 / std::f64::consts::PI * math::atan2(dx, dz);
        let mut delta = (t.horizontal_angle() - gamma) % 360.0;
        if delta < -180.0 {
            delta += 360.0;
        }
        if delta > 180.0 {
            delta -= 360.0;
        }
        delta
    }

    pub fn angle_errors(&self, version: McVersion, throws: &[EnderEyeThrow]) -> Vec<f64> {
        throws.iter().map(|t| self.angle_error(version, t)).collect()
    }
}

/// Port of `ChunkPrediction`; player-position-dependent parts of `StructureInformation`
/// are computed on demand by the caller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChunkPrediction {
    pub chunk: Chunk,
    pub success: bool,
    pub version: McVersion,
}

impl ChunkPrediction {
    pub fn new(chunk: Chunk, version: McVersion) -> Self {
        Self { chunk, success: chunk.weight.is_finite() && chunk.weight > 0.0005, version }
    }

    pub fn failed() -> Self {
        Self::new(Chunk::new(0, 0), McVersion::Pre119)
    }

    /// The position shown to the user (the 4,4 block of the chunk).
    pub fn position(&self) -> Position {
        Position { x: self.chunk.four_four_x() as f64, z: self.chunk.four_four_z() as f64 }
    }

    pub fn format_certainty(&self) -> String {
        format!("{:.1}%", self.chunk.weight * 100.0)
    }

    pub fn structure_information(&self, player: &PlayerPosition) -> StructureInformation {
        StructureInformation::new(&self.position(), player)
    }

    pub fn angle_errors(&self, throws: &[EnderEyeThrow]) -> Vec<f64> {
        self.chunk.angle_errors(self.version, throws)
    }

    pub fn angle_error(&self, t: &EnderEyeThrow) -> f64 {
        self.chunk.angle_error(self.version, t)
    }

    pub fn x_in_nether(&self) -> f64 {
        (self.chunk.x * 2) as f64
    }
    pub fn z_in_nether(&self) -> f64 {
        (self.chunk.z * 2) as f64
    }
}
