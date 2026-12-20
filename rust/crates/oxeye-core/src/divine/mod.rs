//! Port of `model.datastate.divine`.

use crate::math;
use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use crate::blind::BlindPosition;
use crate::statistics::DiscretizedDensity;
use crate::stronghold::{Ring, SNAPPING_RADIUS};
use crate::util::{dist, dist2, get_x, get_z, java_round_f32};

/// A buried-treasure/fossil divine: the block x (0..16) of the fossil in chunk (0, 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fossil {
    pub x: i32,
}

impl Fossil {
    pub fn new(x: i32) -> Self {
        Self { x }
    }

    /// `Fossil.tryCreateFromF3I`: a fossil if the F3+I block is in chunk (0, 0).
    pub fn try_create_from_f3i(x: i32, z: i32) -> Option<Fossil> {
        ((0..16).contains(&x) && (0..16).contains(&z)).then_some(Fossil { x })
    }
}

/// Angular distribution of first-ring strongholds given the (optional) fossil.
#[derive(Debug, Clone, PartialEq)]
pub struct DivineContext {
    fossil: Option<Fossil>,
    discretized_angular_density: DiscretizedDensity,
}

impl Default for DivineContext {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DivineContext {
    pub fn new(fossil: Option<Fossil>) -> Self {
        let mut context = Self { fossil: None, discretized_angular_density: DiscretizedDensity::new(0.0, 2.0 * PI) };
        if fossil.is_some() {
            context.set_fossil(fossil);
        }
        context
    }

    pub fn fossil(&self) -> Option<Fossil> {
        self.fossil
    }

    pub fn set_fossil(&mut self, fossil: Option<Fossil>) {
        self.fossil = fossil;
        let density = &mut self.discretized_angular_density;
        let Some(fossil) = fossil else {
            density.reset(1);
            density.set_uniform();
            return;
        };
        density.reset(16 * 3);
        let angle_index = sector_index(fossil);
        let sector_phi_min = 2.0 * PI * (f64::from(angle_index) / 16.0);
        let sector_phi_max = 2.0 * PI * (f64::from(angle_index + 1) / 16.0);
        self.add_density_three_strongholds(sector_phi_min, sector_phi_max);
        self.discretized_angular_density.normalize();
    }

    pub fn has_divine(&self) -> bool {
        self.fossil.is_some()
    }

    pub fn relative_density(&self) -> f64 {
        if self.fossil.is_none() {
            1.0
        } else {
            16.0 / 3.0
        }
    }

    /// Density of the first-ring stronghold angle `phi` (radians, any sign) before biome snapping.
    pub fn density_at_angle_before_snapping(&self, mut phi: f64) -> f64 {
        phi %= 2.0 * PI;
        if phi < 0.0 {
            phi += 2.0 * PI;
        }
        // A tiny negative phi rounds up to exactly 2pi above
        if phi >= 2.0 * PI {
            phi = 0.0;
        }
        self.discretized_angular_density.density(phi)
    }

    /// The closest of the three divine coords that are a distance r from (0, 0).
    pub fn closest_coords(&self, x: f64, z: f64, r: f64) -> BlindPosition {
        let Some(fossil) = self.fossil else {
            let multiplier = r / dist(x, z, 0.0, 0.0);
            return BlindPosition::new(x * multiplier, z * multiplier);
        };
        let n = Ring::get(0).num_strongholds;
        let mut min_dist2 = f64::MAX;
        let phi = 2.0 * PI * ((f64::from(sector_index(fossil)) + 0.5) / 16.0);
        let mut opt_x = 0.0;
        let mut opt_z = 0.0;
        for i in 0..n {
            let phi_i = phi + f64::from(i) * 2.0 * PI / f64::from(n);
            let x2 = get_x(r, phi_i);
            let z2 = get_z(r, phi_i);
            let d2 = dist2(x, z, x2, z2);
            if d2 < min_dist2 {
                min_dist2 = d2;
                opt_x = x2;
                opt_z = z2;
            }
        }
        BlindPosition::new(opt_x, opt_z)
    }

    fn add_density_three_strongholds(&mut self, mut min_phi: f64, mut max_phi: f64) {
        for _ in 0..3 {
            if min_phi > 2.0 * PI {
                min_phi -= 2.0 * PI;
            }
            if max_phi > 2.0 * PI {
                max_phi -= 2.0 * PI;
            }
            if max_phi >= min_phi {
                self.discretized_angular_density.add_density(min_phi, max_phi, 1.0);
            } else {
                self.discretized_angular_density.add_density(min_phi, 2.0 * PI, 1.0);
                self.discretized_angular_density.add_density(0.0, max_phi, 1.0);
            }
            min_phi += 2.0 / 3.0 * PI;
            max_phi += 2.0 / 3.0 * PI;
        }
    }
}

fn sector_index(fossil: Fossil) -> i32 {
    let angle_index = -4 + fossil.x;
    if angle_index < 0 {
        angle_index + 16
    } else {
        angle_index
    }
}

/// Nether coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DivineCoord {
    pub x: i32,
    pub z: i32,
}

impl std::fmt::Display for DivineCoord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({}, {})", self.x, self.z)
    }
}

/// Nether coordinates to travel to for each of the three first-ring strongholds.
#[derive(Debug, Clone, PartialEq)]
pub struct DivineResult {
    pub fossil: Fossil,
    pub safe: Vec<DivineCoord>,
    pub highroll: Vec<DivineCoord>,
}

impl DivineResult {
    pub fn new(fossil: Fossil) -> Self {
        let ring = Ring::get(0);
        let phi0 = (f64::from(fossil.x) + 0.5) / 16.0 * PI * 2.0;
        let safe_r = 2.0 * ring.center_radius();
        let highroll_r = 2.0 * (ring.inner_radius + f64::from(SNAPPING_RADIUS));
        let n = ring.num_strongholds;
        let round = |v: f64| java_round_f32(v as f32);
        let mut safe = Vec::with_capacity(n as usize);
        let mut highroll = Vec::with_capacity(n as usize);
        for i in 0..n {
            let phi = phi0 + 2.0 * PI * f64::from(i) / f64::from(n);
            safe.push(DivineCoord { x: round(safe_r * math::cos(phi)), z: round(safe_r * math::sin(phi)) });
            highroll.push(DivineCoord { x: round(highroll_r * math::cos(phi)), z: round(highroll_r * math::sin(phi)) });
        }
        Self { fossil, safe, highroll }
    }

    pub fn format_safe_coords(&self) -> String {
        format_coords(&self.safe)
    }

    pub fn format_highroll_coords(&self) -> String {
        format_coords(&self.highroll)
    }
}

fn format_coords(coords: &[DivineCoord]) -> String {
    coords.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}
