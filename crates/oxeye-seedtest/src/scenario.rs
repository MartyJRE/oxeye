//! Worlds from real seeds, and simulated players throwing eyes in them.

use std::f64::consts::PI;

use crate::cubiomes::{self, GameVersion, Stronghold};
use crate::rng::Rng;

/// Rings 1 and 2. A player within ~3000 blocks of the origin is always closer to two ring-1 strongholds than to
/// any ring-3 one (ring 3 starts at ~7400 blocks), so these hold the nearest and second-nearest stronghold.
pub const STRONGHOLDS_PER_WORLD: usize = 9;
pub const GOOD_EYES: usize = 6;
pub const BAD_SCENARIO_EYES: usize = 3;

/// Which stronghold layout the player throws in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Arm {
    /// cubiomes, with Minecraft's biome check.
    Real,
    /// The same ring positions, snapped as if every biome were valid (what the oxeye and Ninjabrain priors assume).
    AllBiomesValid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Start {
    /// Within 100 blocks of the world spawn.
    Spawn,
    /// Uniformly 0 to 3000 blocks from the origin, like after a nether exit.
    NetherExit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Every eye is good; up to six are thrown.
    Good,
    /// One of the first two eyes was measured while moving: 0.1 to 2 degrees off, log-uniform.
    Moved,
    /// One of the first two eyes flew to the second-nearest stronghold.
    OtherStronghold,
}

impl Start {
    pub const ALL: [Start; 2] = [Start::Spawn, Start::NetherExit];

    pub fn name(self) -> &'static str {
        match self {
            Start::Spawn => "spawn",
            Start::NetherExit => "nether",
        }
    }

    pub fn parse(s: &str) -> Option<Start> {
        Self::ALL.into_iter().find(|v| v.name() == s.trim())
    }
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Good, Kind::Moved, Kind::OtherStronghold];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Good => "good",
            Kind::Moved => "moved",
            Kind::OtherStronghold => "other-sh",
        }
    }

    /// Prefix lengths of the throw list that are evaluated.
    pub fn evaluated_eyes(self) -> &'static [usize] {
        match self {
            Kind::Good => &[1, 2, 3, 4, 5, 6],
            _ => &[2, 3],
        }
    }
}

impl Arm {
    pub fn name(self) -> &'static str {
        match self {
            Arm::Real => "real",
            Arm::AllBiomesValid => "all-valid",
        }
    }
}

#[derive(Debug, Clone)]
pub struct World {
    pub seed: u64,
    pub version: GameVersion,
    pub spawn: (i32, i32),
    pub real: Vec<Stronghold>,
    pub all_valid: Vec<Stronghold>,
}

impl World {
    /// `None` without cubiomes.
    pub fn generate(version: GameVersion, seed: u64) -> Option<World> {
        let real = cubiomes::strongholds(version, seed, STRONGHOLDS_PER_WORLD)?;
        let spawn = cubiomes::estimate_spawn(version, seed)?;
        let mut rng = Rng::keyed(&[seed, 0xA11]);
        let all_valid = real
            .iter()
            .map(|s| {
                Stronghold::from_chunk((snap(s.ring_chunk.0, &mut rng), snap(s.ring_chunk.1, &mut rng)), s.ring_chunk)
            })
            .collect();
        Some(World { seed, version, spawn, real, all_valid })
    }

    pub fn strongholds(&self, arm: Arm) -> &[Stronghold] {
        match arm {
            Arm::Real => &self.real,
            Arm::AllBiomesValid => &self.all_valid,
        }
    }
}

/// Biome snapping with every biome valid, as in oxeye's `robust_simulation` test: a uniform quart offset of up to
/// 28 quarts (112 blocks) per axis from the ring position's (8, 8) block.
fn snap(chunk: i32, rng: &mut Rng) -> i32 {
    let quart = (chunk * 16 + 8) >> 2;
    let offset = rng.below(57) as i32 - 28;
    (quart + offset) >> 2
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScenarioKey {
    pub seed: u64,
    pub version: GameVersion,
    pub start: Start,
    pub sigma: f64,
    pub kind: Kind,
    pub arm: Arm,
}

#[derive(Debug, Clone)]
pub struct Scenario {
    pub key: ScenarioKey,
    /// F3+C clipboard strings, one per throw.
    pub throws: Vec<String>,
    /// The stronghold the first eye flies to: the nearest one at the first throw.
    pub target: Stronghold,
    /// The chunk of the stronghold nearest to each throw.
    pub nearest: Vec<(i32, i32)>,
    pub bad_index: Option<usize>,
}

impl Scenario {
    /// Some of the first `eyes` eyes flew to a different stronghold than the first one.
    pub fn target_changed(&self, eyes: usize) -> bool {
        self.nearest[..eyes].iter().any(|&c| c != self.target.chunk)
    }
}

/// Minecraft's yaw towards a point: 0 is +z, 90 is -x.
pub fn yaw_to(x: f64, z: f64, tx: f64, tz: f64) -> f64 {
    -(tx - x).atan2(tz - z).to_degrees()
}

fn wrap_degrees(a: f64) -> f64 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// The clipboard text of F3+C (`/execute in ... run tp @s x y z yaw pitch`, two decimals).
pub fn f3c(x: f64, y: f64, z: f64, yaw: f64, pitch: f64) -> String {
    format!("/execute in minecraft:overworld run tp @s {x:.2} {y:.2} {z:.2} {yaw:.2} {pitch:.2}")
}

/// Strongholds sorted by distance from the player's block to their eye target, as Minecraft picks them.
fn by_distance(strongholds: &[Stronghold], version: GameVersion, x: f64, z: f64) -> Vec<Stronghold> {
    let (bx, bz) = (x.floor(), z.floor());
    let mc = version.mc();
    let d2 = |s: &Stronghold| {
        let (tx, tz) = s.eye_target(mc);
        (tx - bx).powi(2) + (tz - bz).powi(2)
    };
    let mut sorted = strongholds.to_vec();
    sorted.sort_by(|a, b| d2(a).total_cmp(&d2(b)));
    sorted
}

/// Throws eyes in a world. Randomness depends on everything but the arm, so both arms walk the same path.
pub fn generate(world: &World, key: ScenarioKey, sigma_index: usize) -> Scenario {
    let start_id = key.start as u64;
    let kind_id = key.kind as u64;
    let version_id = world
        .version
        .label
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    let mut rng = Rng::keyed(&[world.seed, version_id, start_id, sigma_index as u64, kind_id]);
    let mc = world.version.mc();
    let strongholds = world.strongholds(key.arm);
    let (mut x, mut z) = match key.start {
        Start::Spawn => {
            let (r, phi) = (rng.range(0.0, 100.0), rng.range(0.0, 2.0 * PI));
            (f64::from(world.spawn.0) + 0.5 + r * phi.cos(), f64::from(world.spawn.1) + 0.5 + r * phi.sin())
        }
        Start::NetherExit => {
            let (r, phi) = (rng.range(0.0, 3000.0), rng.range(0.0, 2.0 * PI));
            (r * phi.cos(), r * phi.sin())
        }
    };
    let n = if key.kind == Kind::Good { GOOD_EYES } else { BAD_SCENARIO_EYES };
    let bad_index = (key.kind != Kind::Good).then(|| rng.below(2) as usize);
    let mut throws = Vec::with_capacity(n);
    let mut target = None;
    let mut nearest_chunks = Vec::with_capacity(n);
    let mut last_yaw = 0.0f64;
    for i in 0..n {
        if i > 0 {
            // Walk sideways (perpendicular to the last eye), with a little forward drift.
            let phi = last_yaw.to_radians();
            let (dx, dz) = (-phi.sin(), phi.cos());
            let sideways = rng.range(20.0, 300.0) * rng.sign();
            let forward = rng.range(0.0, 30.0);
            x += dz * sideways + dx * forward;
            z += -dx * sideways + dz * forward;
        }
        let sorted = by_distance(strongholds, world.version, x, z);
        let nearest = sorted[0];
        target.get_or_insert(nearest);
        nearest_chunks.push(nearest.chunk);
        let bad = bad_index == Some(i);
        let flies_to = if bad && key.kind == Kind::OtherStronghold { sorted[1] } else { nearest };
        let (tx, tz) = flies_to.eye_target(mc);
        let true_yaw = yaw_to(x, z, tx, tz);
        let mut yaw = true_yaw + rng.gaussian() * key.sigma;
        if bad && key.kind == Kind::Moved {
            yaw += rng.sign() * 0.1 * (rng.f64() * 20f64.ln()).exp();
        }
        let y = 63.0 + rng.range(0.0, 12.0);
        let pitch = -31.6 + rng.gaussian() * 0.2;
        throws.push(f3c(x, y, z, wrap_degrees(yaw), pitch));
        last_yaw = true_yaw;
    }
    Scenario { key, throws, target: target.expect("at least one throw"), nearest: nearest_chunks, bad_index }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_follows_minecraft_convention() {
        assert!((yaw_to(0.0, 0.0, 0.0, 10.0) - 0.0).abs() < 1e-12);
        assert!((yaw_to(0.0, 0.0, -10.0, 0.0) - 90.0).abs() < 1e-12);
        assert!((yaw_to(0.0, 0.0, 10.0, 0.0) + 90.0).abs() < 1e-12);
        assert!((yaw_to(0.0, 0.0, 0.0, -10.0).abs() - 180.0).abs() < 1e-12);
    }

    #[test]
    fn f3c_round_trips_through_the_oxeye_parser() {
        let s = f3c(1234.5678, 70.0, -98.765, -123.456, -31.6);
        assert_eq!(s, "/execute in minecraft:overworld run tp @s 1234.57 70.00 -98.77 -123.46 -31.60");
        let parsed = oxeye_input::parse_f3c(&s).unwrap();
        assert_eq!((parsed.x, parsed.z, parsed.horizontal_angle), (1234.57, -98.77, -123.46));
    }
}
