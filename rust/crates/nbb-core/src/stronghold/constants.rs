use super::Ring;
use crate::math;

pub const SNAPPING_RADIUS: i32 = 7;
pub const DIST_PARAM: i32 = 32;
pub const NUM_STRONGHOLDS: i32 = 128;
pub const NUM_RINGS: usize = 8;
pub const MAX_CHUNK: i32 =
    (DIST_PARAM as f32 * ((4 + (NUM_RINGS as i32 - 1) * 6) as f32 + 0.5f32 * 2.5f32)) as i32 + 2 * SNAPPING_RADIUS + 1;

/// Maximum distance the stronghold can be from the given position, in blocks.
pub fn max_distance(x: f64, z: f64) -> f64 {
    let r = (x * x + z * z).sqrt() / 16.0;
    let mut max_distance = f64::INFINITY;
    for ring in Ring::all() {
        let angle = math::cos(std::f64::consts::PI / ring.num_strongholds as f64);
        let inner = ring.inner_radius * ring.inner_radius + r * r - 2.0 * r * ring.inner_radius * angle;
        let outer = ring.outer_radius * ring.outer_radius + r * r - 2.0 * r * ring.outer_radius * angle;
        let max = if inner > outer { inner } else { outer }.sqrt();
        if max < max_distance {
            max_distance = max;
        }
    }
    (max_distance + std::f64::consts::SQRT_2 * (SNAPPING_RADIUS as f64 + 0.5)) * 16.0
}
