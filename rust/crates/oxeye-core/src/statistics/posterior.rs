use crate::math;
use std::f64::consts::PI;

use crate::divine::DivineContext;
use crate::endereye::EnderEyeThrow;
use crate::position::{OverworldPosition, OverworldRay};
use crate::settings::StandardDeviationSettings;
use crate::stronghold::{max_distance, Chunk, Ring, NUM_RINGS};
use crate::util::{get_phi, java_double_compare, java_min};
use crate::version::McVersion;

use super::approximated_density;
use super::ray_approximated_prior::RayApproximatedPrior;

/// Number of discretisation steps on each side in the closest-stronghold integral.
const K: i32 = 7;

/// Posterior stronghold distribution given the eye throws: port of `Posterior`.
#[derive(Debug, Clone)]
pub struct Posterior {
    standard_deviation_settings: StandardDeviationSettings,
    version: McVersion,
    chunks: Vec<Chunk>,
}

impl Posterior {
    /// With no throws the posterior has no chunks (Java would throw).
    pub fn new(
        eye_throws: &[EnderEyeThrow],
        divine_context: &DivineContext,
        standard_deviation_settings: &StandardDeviationSettings,
        use_adv_statistics: bool,
        version: McVersion,
    ) -> Self {
        let mut posterior =
            Self { standard_deviation_settings: *standard_deviation_settings, version, chunks: Vec::new() };
        let Some(first) = eye_throws.first() else {
            return posterior;
        };
        let sigma0 = first.standard_deviation(standard_deviation_settings);
        let px = first.x_in_overworld();
        let pz = first.z_in_overworld();
        let max_dist = max_distance(px, pz) / 16.0;
        let max_dist2 = max_dist * max_dist;

        // Exit early if the number of candidate strongholds is too large, as the calculation would be too slow and result in a failure anyway
        if max_dist * sigma0 > 1000.0 {
            return posterior;
        }

        let prior =
            RayApproximatedPrior::new(first, java_min(1.0, 30.0 * sigma0) / 180.0 * PI, divine_context, version);
        let mut chunks = prior.into_chunks();
        for chunk in &mut chunks {
            let dx = f64::from(chunk.x) - px / 16.0;
            let dz = f64::from(chunk.z) - pz / 16.0;
            if dx * dx + dz * dz > max_dist2 {
                chunk.weight = 0.0;
            }
        }
        posterior.chunks = chunks;
        for t in eye_throws {
            posterior.condition(t);
        }
        if use_adv_statistics {
            posterior.closest_stronghold_condition(first, 0.001);
        }
        posterior
    }

    pub fn condition(&mut self, t: &EnderEyeThrow) {
        let s1 = t.standard_deviation(&self.standard_deviation_settings);
        let coord = self.version.stronghold_chunk_coord();
        let (tx, tz) = (t.x_in_overworld(), t.z_in_overworld());
        let angle = t.horizontal_angle();
        let corner = throw_against_block_corner(tx, tz);
        for chunk in &mut self.chunks {
            let deltax = f64::from(chunk.x.wrapping_mul(16).wrapping_add(coord)) - tx;
            let deltaz = f64::from(chunk.z.wrapping_mul(16).wrapping_add(coord)) - tz;
            let gamma = -180.0 / PI * math::atan2(deltax, deltaz);
            let delta = ((gamma - angle) % 360.0).abs();
            let delta = java_min(delta, 360.0 - delta);
            let v2 = if corner { 0.0 } else { variance_from_position_imprecision(deltax * deltax + deltaz * deltaz) };
            let v = s1 * s1 + v2;
            chunk.weight *= math::exp(-delta * delta / (2.0 * v));
        }
        self.normalize();
    }

    /// Closest distance (blocks, truncated) to any chunk with probability above `tolerance`.
    pub fn min_distance(&self, tolerance: f64, position: &EnderEyeThrow) -> Option<i32> {
        self.closest_possible_chunk(tolerance, position).map(|c| c.overworld_distance(self.version, position))
    }

    /// Closest chunk with probability above `tolerance`.
    pub fn closest_possible_chunk(&self, tolerance: f64, position: &EnderEyeThrow) -> Option<Chunk> {
        let mut closest = None;
        let mut min_dist = f64::INFINITY;
        for c in &self.chunks {
            if c.weight > tolerance {
                let dist = f64::from(c.overworld_distance(self.version, position));
                if dist < min_dist {
                    min_dist = dist;
                    closest = Some(*c);
                }
            }
        }
        closest
    }

    /// The first chunk with the largest weight (`Double.compare` order, so NaN wins), or (0, 0).
    pub fn most_probable_chunk(&self) -> Chunk {
        let mut iter = self.chunks.iter();
        let Some(mut best) = iter.next() else {
            return Chunk::new(0, 0);
        };
        for c in iter {
            if java_double_compare(best.weight, c.weight).is_lt() {
                best = c;
            }
        }
        *best
    }

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    pub fn into_chunks(self) -> Vec<Chunk> {
        self.chunks
    }

    pub fn version(&self) -> McVersion {
        self.version
    }

    fn normalize(&mut self) {
        let mut weight_sum = 0.0;
        for chunk in &self.chunks {
            weight_sum += chunk.weight;
        }
        if !weight_sum.is_finite() {
            for chunk in &mut self.chunks {
                chunk.weight = 0.0;
            }
            return;
        }
        // All weights are zero when the throws contradict every chunk, keep them so the result is a failure instead of NaN
        if weight_sum.is_nan() || weight_sum <= 0.0 {
            return;
        }
        for chunk in &mut self.chunks {
            chunk.weight /= weight_sum;
        }
    }

    /// Conditions all chunk weights on the stronghold being closer than any other stronghold.
    /// Costly, so it is approximated for chunks below the given threshold.
    fn closest_stronghold_condition(&mut self, t: &EnderEyeThrow, probability_threshold: f64) {
        self.chunks.sort_by(|c1, c2| java_double_compare(c2.weight, c1.weight));
        let ctx = ClosestStrongholdContext::new(t, self.version);
        let mut total_closest_stronghold_probability = 0.0;
        let mut samples = 0;
        for (i, c) in self.chunks.iter_mut().enumerate() {
            if ring_of(c).is_none() {
                // No stronghold can be outside every ring, and these chunks say nothing about the average for the others
                c.weight = 0.0;
                continue;
            }
            if i < 100 || c.weight > probability_threshold {
                let a = ctx.condition(c);
                total_closest_stronghold_probability += a;
                samples += 1;
            } else {
                // Approximation, no need to be precise for chunks that don't matter
                c.weight *= total_closest_stronghold_probability / f64::from(samples);
            }
        }
        self.normalize();
    }
}

/// The ring containing the chunk after snapping. Squares in i32 like Java, which wraps for far-away chunks.
fn ring_of(chunk: &Chunk) -> Option<&'static Ring> {
    let r2 = chunk.x.wrapping_mul(chunk.x).wrapping_add(chunk.z.wrapping_mul(chunk.z));
    Ring::containing(f64::from(r2).sqrt())
}

fn throw_against_block_corner(throw_x: f64, throw_z: f64) -> bool {
    let near = |v: f64, frac: f64| (v - v.floor() - frac).abs() < 1e-6;
    (near(throw_x, 0.3) || near(throw_x, 0.7)) && (near(throw_z, 0.3) || near(throw_z, 0.7))
}

fn variance_from_position_imprecision(distance2: f64) -> f64 {
    // Assume the error is uniformly distributed for simplicity
    let max_lateral_error = 0.005 * 2f64.sqrt() * 180.0 / PI;
    max_lateral_error * max_lateral_error / distance2 / 6.0
}

/// Throw-dependent terms of `closestStrongholdCondition`, computed once per posterior.
struct ClosestStrongholdContext {
    tx: f64,
    tz: f64,
    coord: f64,
    r_p: f64,
    phi_p: f64,
    stronghold_r_min: f64,
    stronghold_r_max: f64,
}

impl ClosestStrongholdContext {
    fn new(t: &EnderEyeThrow, version: McVersion) -> Self {
        let tx = t.x_in_overworld();
        let tz = t.z_in_overworld();
        let r_p = (tx * tx + tz * tz).sqrt() / 16.0;
        let max_dist = max_distance(tx, tz) / 16.0;
        Self {
            tx,
            tz,
            coord: f64::from(version.stronghold_chunk_coord()),
            r_p,
            phi_p: get_phi(tx, tz),
            stronghold_r_min: r_p - max_dist,
            stronghold_r_max: r_p + max_dist,
        }
    }

    fn condition(&self, chunk: &mut Chunk) -> f64 {
        let mut closest_stronghold_probability = 1.0;
        let deltax = f64::from(chunk.x) + (self.coord - self.tx) / 16.0;
        let deltaz = f64::from(chunk.z) + (self.coord - self.tz) / 16.0;
        let d_i = (deltax * deltax + deltaz * deltaz).sqrt();
        let phi_prime = get_phi(f64::from(chunk.x), f64::from(chunk.z));
        let Some(ring_chunk) = ring_of(chunk) else {
            chunk.weight = 0.0;
            return 0.0;
        };
        for i in 0..NUM_RINGS {
            let ring = Ring::get(i);
            if self.stronghold_r_max < ring.inner_radius || self.stronghold_r_min > ring.outer_radius {
                continue;
            }
            let same_ring = ring_chunk.ring == ring.ring;
            let ak = ring_chunk.inner_radius;
            let dphi = if same_ring {
                2.0 / (2.0 * f64::from(K) + 1.0) * 15.0 * 2f64.sqrt() / ak
            } else {
                2.0 / (2.0 * f64::from(K) + 1.0) * PI / f64::from(ring.num_strongholds)
            };
            for l in 0..ring.num_strongholds {
                if same_ring && l == 0 {
                    continue;
                }
                let integral = self.integral(ring, l, phi_prime, dphi, d_i, same_ring);
                closest_stronghold_probability *= 1.0 - integral;
            }
        }
        chunk.weight *= closest_stronghold_probability;
        closest_stronghold_probability
    }

    fn integral(&self, ring: &Ring, l: i32, phi_prime: f64, dphi: f64, d_i: f64, same_ring_as_chunk: bool) -> f64 {
        let n = f64::from(ring.num_strongholds);
        let phi_prime_l_mu = phi_prime + (f64::from(l * 2) * PI / n);
        let snapping_scale = 15.0 * 2f64.sqrt();
        let mut pdfint = 0.0;
        let mut integral = 0.0;
        for k in -K..=K {
            let delta_phi = f64::from(k) * dphi;
            let pdf = if same_ring_as_chunk {
                math::pow(1.0 + delta_phi * ring.inner_radius / snapping_scale, 4.5)
                    * math::pow(1.0 - delta_phi * ring.inner_radius / snapping_scale, 4.5)
            } else {
                1.0
            };
            pdfint += pdf * dphi;
            let phi_prime_l = phi_prime_l_mu + f64::from(k) * dphi;
            let gamma = self.phi_p - phi_prime_l;
            let sin_beta = self.r_p / d_i * math::sin(gamma);
            if sin_beta < 1.0 && sin_beta > -1.0 {
                // Intersections of the ray at angle phi_prime_l with the circle of radius d_i around the player,
                // without dividing by sin(gamma) (0/0 when gamma = 0)
                let half_chord = d_i * (1.0 - sin_beta * sin_beta).sqrt();
                let mut r0 = self.r_p * math::cos(gamma) - half_chord;
                let mut r1 = self.r_p * math::cos(gamma) + half_chord;
                if r1 > ring.outer_radius_post_snapping {
                    r1 = ring.outer_radius_post_snapping;
                }
                if r0 < ring.inner_radius_post_snapping {
                    r0 = ring.inner_radius_post_snapping;
                }
                if r0 > ring.outer_radius_post_snapping {
                    r0 = ring.outer_radius_post_snapping;
                }
                if r1 < ring.inner_radius_post_snapping {
                    r1 = ring.inner_radius_post_snapping;
                }
                integral += pdf
                    * (approximated_density::cumulative_polar(r1) - approximated_density::cumulative_polar(r0))
                    * dphi
                    / n;
            } // else integrand is 0
        }
        integral /= pdfint;
        if integral > 1.0 {
            integral = 1.0;
        }
        integral
    }
}
