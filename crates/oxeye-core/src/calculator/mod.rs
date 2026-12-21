//! Port of `model.datastate.calculator`: the pure parts of `Calculator`, `CalculatorResult` and
//! `TopPredictionProvider`.

use crate::math;
use std::f64::consts::PI;

use crate::blind::{BlindPosition, BlindResult};
use crate::divine::{DivineContext, DivineResult};
use crate::endereye::EnderEyeThrow;
use crate::settings::{CalculatorSettings, StandardDeviationSettings, StrongholdModel};
use crate::statistics::{Posterior, Prior, ThrowOutlier};
use crate::stronghold::{Chunk, ChunkPrediction, Ring};
use crate::util::{dist, get_phi, java_double_compare};
use crate::version::McVersion;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calculator {
    pub calculator_settings: CalculatorSettings,
    pub standard_deviation_settings: StandardDeviationSettings,
}

/// Result of a triangulation. Player-relative information is computed on demand with
/// [`ChunkPrediction::structure_information`].
#[derive(Debug, Clone, PartialEq)]
pub struct CalculatorResult {
    best_prediction: ChunkPrediction,
    /// Every posterior chunk, sorted by weight descending (stable).
    top_chunks: Vec<Chunk>,
    top_predictions: Vec<ChunkPrediction>,
    /// Robust model only: one entry per throw of the throw list, `None` for ignored throws.
    throw_outliers: Vec<Option<ThrowOutlier>>,
    /// Whether the first throw is too far from every stronghold; only read when the result failed.
    first_throw_too_far: bool,
}

/// Why a calculation found no stronghold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureReason {
    /// The first throw was made too far away for any stronghold to be the closest one (or for the rings to be seen
    /// at all), so the throws can be fine and the player only needs to move closer.
    TooFar,
    /// The throws contradict each other or every stronghold position.
    Misread,
}

/// A throw is flagged as botched above this probability.
pub const SUSPECTED_THROW_THRESHOLD: f64 = 0.5;
/// With fewer active throws there is no majority to tell which throw is the odd one out.
pub const MIN_THROWS_FOR_SUSPICION: usize = 3;

impl CalculatorResult {
    /// A failed result (Java's no-argument constructor).
    pub fn failed() -> Self {
        Self {
            best_prediction: ChunkPrediction::failed(),
            top_chunks: Vec::new(),
            top_predictions: Vec::new(),
            throw_outliers: Vec::new(),
            first_throw_too_far: false,
        }
    }

    pub fn new(posterior: Posterior, num_predictions: usize) -> Self {
        let version = posterior.version();
        let throw_outliers = posterior.outliers().iter().copied().map(Some).collect();
        let first_throw_too_far = posterior.first_throw_too_far();
        let best_prediction = ChunkPrediction::new(posterior.most_probable_chunk(), version);
        let mut top_chunks = posterior.into_chunks();
        top_chunks.sort_by(|a, b| java_double_compare(b.weight, a.weight));
        let top_predictions =
            top_chunks.iter().take(num_predictions.max(1)).map(|c| ChunkPrediction::new(*c, version)).collect();
        Self { best_prediction, top_chunks, top_predictions, throw_outliers, first_throw_too_far }
    }

    /// Spreads the outlier probabilities of the active throws over the whole throw list.
    fn with_ignored_throws(mut self, throws: &[EnderEyeThrow]) -> Self {
        if self.throw_outliers.is_empty() {
            return self;
        }
        let mut active = std::mem::take(&mut self.throw_outliers).into_iter();
        self.throw_outliers =
            throws.iter().map(|t| if t.is_ignored() { None } else { active.next().flatten() }).collect();
        self
    }

    /// Outlier probabilities per throw of the throw list; empty for the classic model.
    pub fn throw_outliers(&self) -> &[Option<ThrowOutlier>] {
        &self.throw_outliers
    }

    /// Indices of throws that the robust model considers botched.
    pub fn suspected_throws(&self) -> Vec<usize> {
        let active = self.throw_outliers.iter().filter(|o| o.is_some()).count();
        if !self.success() || active < MIN_THROWS_FOR_SUSPICION {
            return Vec::new();
        }
        self.throw_outliers
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_some_and(|o| o.overall > SUSPECTED_THROW_THRESHOLD))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn best_prediction(&self) -> &ChunkPrediction {
        &self.best_prediction
    }

    pub fn top_predictions(&self) -> &[ChunkPrediction] {
        &self.top_predictions
    }

    pub fn top_chunks(&self) -> &[Chunk] {
        &self.top_chunks
    }

    pub fn success(&self) -> bool {
        self.best_prediction.success
    }

    /// `None` for a successful result.
    pub fn failure_reason(&self) -> Option<FailureReason> {
        if self.success() {
            None
        } else if self.first_throw_too_far {
            Some(FailureReason::TooFar)
        } else {
            Some(FailureReason::Misread)
        }
    }
}

/// `TopPredictionProvider`: the best prediction of a successful result.
pub fn top_prediction(result: Option<&CalculatorResult>) -> Option<ChunkPrediction> {
    result.filter(|r| r.success()).map(|r| *r.best_prediction())
}

impl Calculator {
    pub fn new(
        calculator_settings: CalculatorSettings,
        standard_deviation_settings: StandardDeviationSettings,
    ) -> Self {
        Self { calculator_settings, standard_deviation_settings }
    }

    fn mc_version(&self) -> McVersion {
        self.calculator_settings.mc_version
    }

    /// `None` without throws that are not ignored.
    pub fn triangulate(
        &self,
        eye_throws: &[EnderEyeThrow],
        divine_context: &DivineContext,
    ) -> Option<CalculatorResult> {
        let posterior = self.posterior(eye_throws, divine_context)?;
        let result = CalculatorResult::new(posterior, self.calculator_settings.number_of_returned_predictions);
        Some(result.with_ignored_throws(eye_throws))
    }

    /// The posterior over the throws that are not ignored.
    pub fn posterior(&self, eye_throws: &[EnderEyeThrow], divine_context: &DivineContext) -> Option<Posterior> {
        let active: Vec<EnderEyeThrow>;
        let eye_throws = if eye_throws.iter().any(EnderEyeThrow::is_ignored) {
            active = eye_throws.iter().filter(|t| !t.is_ignored()).copied().collect();
            &active[..]
        } else {
            eye_throws
        };
        if eye_throws.is_empty() {
            return None;
        }
        let adv = self.calculator_settings.use_advanced_statistics;
        let std = &self.standard_deviation_settings;
        Some(match &self.calculator_settings.stronghold_model {
            StrongholdModel::Classic => Posterior::new(eye_throws, divine_context, std, adv, self.mc_version()),
            StrongholdModel::Robust(robust) => {
                Posterior::new_robust(eye_throws, divine_context, std, adv, self.mc_version(), robust)
            }
        })
    }

    pub fn divine(&self, divine_context: &DivineContext) -> Option<DivineResult> {
        divine_context.fossil().map(DivineResult::new)
    }

    /// Blind travel advice for a nether position.
    pub fn blind(&self, b: BlindPosition, divine_context: &DivineContext) -> BlindResult {
        let distance_threshold = 400;
        let h = 2;
        let phi_p = get_phi(b.x, b.z);
        let probability = highroll_probability(b.x, b.z, distance_threshold, divine_context, self.mc_version());
        // difference in x direction
        let (delta_x1, delta_z1) = (h, 0);
        let step = f64::from(delta_x1 * delta_x1 + delta_z1 * delta_z1).sqrt();
        let probability1 = highroll_probability(
            b.x + f64::from(delta_x1),
            b.z + f64::from(delta_z1),
            distance_threshold,
            divine_context,
            self.mc_version(),
        );
        let probability_derivative1 = (probability1 - probability) / step;
        // difference in z direction
        let (delta_x2, delta_z2) = (delta_z1, -delta_x1);
        let probability2 = highroll_probability(
            b.x + f64::from(delta_x2),
            b.z + f64::from(delta_z2),
            distance_threshold,
            divine_context,
            self.mc_version(),
        );
        let probability_derivative2 = (probability2 - probability) / step;
        let probability_derivative = (probability_derivative1 * probability_derivative1
            + probability_derivative2 * probability_derivative2)
            .sqrt();
        let ninetieth_percentile_derivative = probability_derivative
            * (0.1 / (2.0 * probability * probability * probability)).sqrt()
            * f64::from(distance_threshold);
        let avg_dist = average_distance(b.x, b.z, 10.0, 20.0);
        let avg_dist2 =
            average_distance(b.x - f64::from(h) * math::sin(phi_p), b.z + f64::from(h) * math::cos(phi_p), 10.0, 20.0);
        let avg_dist_derivative = (avg_dist2 - avg_dist) / f64::from(h);
        // Optimal coords
        let closest_ring = Ring::closest_rings(b.x / 2.0, b.z / 2.0).0;
        let opt_dist = (closest_ring.inner_radius + f64::from(distance_threshold) / 16.0) * 2.0;
        let mut opt_x = b.x;
        let mut opt_z = b.z;
        let mut opt_highroll_prob = 0.1;
        if closest_ring.ring == 0 {
            let divine_pos = divine_context.closest_coords(opt_x, opt_z, opt_dist);
            opt_x = divine_pos.x;
            opt_z = divine_pos.z;
            opt_highroll_prob *= divine_context.relative_density();
        }
        let opt_r = (opt_x * opt_x + opt_z * opt_z).sqrt();
        opt_x *= opt_dist / opt_r;
        opt_z *= opt_dist / opt_r;
        BlindResult::new(
            b.x,
            b.z,
            probability,
            f64::from(distance_threshold),
            avg_dist * 16.0,
            avg_dist_derivative,
            ninetieth_percentile_derivative,
            get_phi(opt_x - b.x, opt_z - b.z),
            dist(opt_x, opt_z, b.x, b.z),
            opt_highroll_prob,
        )
    }
}

/// Probability that a stronghold is within `distance_threshold` overworld blocks of the nether position.
fn highroll_probability(
    x: f64,
    z: f64,
    distance_threshold: i32,
    divine_context: &DivineContext,
    version: McVersion,
) -> f64 {
    let mut probability = 0.0;
    let prior = Prior::new(
        (x as i32).wrapping_mul(8) / 16,
        (z as i32).wrapping_mul(8) / 16,
        distance_threshold / 16 + 1,
        divine_context,
    );
    let threshold2 = f64::from(distance_threshold * distance_threshold);
    for c in prior.chunks() {
        let dx = f64::from(c.x.wrapping_mul(16).wrapping_add(version.stronghold_chunk_coord())) - x * 8.0;
        let dz = f64::from(c.z.wrapping_mul(16).wrapping_add(version.stronghold_chunk_coord())) - z * 8.0;
        if dx * dx + dz * dz < threshold2 {
            probability += c.weight;
        }
    }
    probability
}

#[derive(Debug, Clone, Copy)]
struct Uniform {
    a: f64,
    b: f64,
}

/// Expected distance (chunks) to the closest stronghold from a nether position.
fn average_distance(nether_x: f64, nether_z: f64, rd_phi: f64, d_r: f64) -> f64 {
    let (ring, ring2) = Ring::closest_rings(nether_x / 2.0, nether_z / 2.0);
    let section_angle = 2.0 * PI / f64::from(ring.num_strongholds);
    let section_angle2 = 2.0 * PI / f64::from(ring2.num_strongholds);
    let ring_thickness = ring.outer_radius - ring.inner_radius;
    let mut d_phi = rd_phi / ring.inner_radius;
    let n_phi = (section_angle / d_phi) as i32;
    d_phi = section_angle / f64::from(n_phi);
    let n_r = (ring_thickness / d_r) as i32;
    let d_r = ring_thickness / f64::from(n_r);
    let phi0 = get_phi(nether_x, nether_z);
    let z = nether_z / 2.0;
    let x = nether_x / 2.0;
    let samples = f64::from(n_phi.wrapping_mul(n_r));
    let mut integral = 0.0;
    for i in 0..n_phi {
        let phi = phi0 - section_angle / 2.0 + f64::from(i) * d_phi;
        let i2 = i % 5 - 2;
        let phi2 = phi0 + f64::from(i2) / 5.0 * section_angle2;
        for j in 0..n_r {
            let r = ring.inner_radius + (f64::from(j) + 0.5) * d_r;
            let d = distance(x, z, phi, r);
            // Approximate the non-closest strongholds using uniform distributions,
            // works well if they are far, which they should be if they are not the closest stronghold
            let other_strongholds = [
                stronghold_distr(x, z, phi + section_angle, ring),
                stronghold_distr(x, z, phi - section_angle, ring),
                stronghold_distr(x, z, phi2, ring2),
                stronghold_distr(x, z, phi2 + section_angle2, ring2),
                stronghold_distr(x, z, phi2 - section_angle2, ring2),
            ];
            let (cumulative_prob, expected) = approx_average_dist(&other_strongholds, d);
            integral += (d * (1.0 - cumulative_prob) + expected * cumulative_prob) / samples;
        }
    }
    integral
}

fn stronghold_distr(x: f64, z: f64, phi: f64, ring: &Ring) -> Uniform {
    let min = distance(x, z, phi, ring.inner_radius);
    let max = distance(x, z, phi, ring.outer_radius);
    if min < max {
        Uniform { a: min, b: max }
    } else {
        Uniform { a: max, b: min }
    }
}

/// Probability that one of the distributions is below `max_dist`, and the expected minimum given that.
fn approx_average_dist(distributions: &[Uniform; 5], max_dist: f64) -> (f64, f64) {
    let mut discontinuities = [0.0; 11];
    let mut len = 0;
    for u in distributions {
        if u.a < max_dist {
            discontinuities[len] = u.a;
            len += 1;
            if u.b < max_dist {
                discontinuities[len] = u.b;
                len += 1;
            }
        }
    }
    discontinuities[len] = max_dist;
    len += 1;
    let discontinuities = &mut discontinuities[..len];
    discontinuities.sort_by(|a, b| java_double_compare(*a, *b));
    let mut cumulative_prob = 0.0;
    let mut expected_distance = 0.0;
    for w in discontinuities.windows(2) {
        let (lower, upper) = (w[0], w[1]);
        let center = (lower + upper) / 2.0;
        let mut complementary_prob = 1.0;
        let mut n = 0.0;
        for u in distributions {
            if center > u.a && center < u.b {
                // Distribution is in interval
                complementary_prob *= (u.b - upper) / (u.b - lower);
                n += (upper - lower) / (u.b - lower);
            }
        }
        let prob = (1.0 - cumulative_prob) * (1.0 - complementary_prob);
        cumulative_prob += prob;
        let ev = (upper + n * lower) / (n + 1.0); // Approximation
        expected_distance += prob * ev;
    }
    (cumulative_prob, if cumulative_prob > 0.0 { expected_distance / cumulative_prob } else { 0.0 })
}

fn distance(x: f64, z: f64, phi: f64, r: f64) -> f64 {
    let dx = x + r * math::sin(phi);
    let dz = z - r * math::cos(phi);
    (dx * dx + dz * dz).sqrt()
}
