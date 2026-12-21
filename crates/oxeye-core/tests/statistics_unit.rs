//! Ports of `src/test/java/ninjabrainbot/model/statistics/*`.

use oxeye_core::math;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::sync::OnceLock;

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::{DivineContext, Fossil};
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use oxeye_core::position::{OverworldPosition, OverworldRay};
use oxeye_core::settings::{CalculatorSettings, StandardDeviationSettings};
use oxeye_core::statistics::{Prior, RayApproximatedPrior};
use oxeye_core::stronghold::{Chunk, Ring, MAX_CHUNK};
use oxeye_core::version::McVersion;

struct Ray(f64, f64, f64);

impl OverworldPosition for Ray {
    fn x_in_overworld(&self) -> f64 {
        self.0
    }
    fn z_in_overworld(&self) -> f64 {
        self.1
    }
}

impl OverworldRay for Ray {
    fn horizontal_angle(&self) -> f64 {
        self.2
    }
}

fn no_divine() -> DivineContext {
    DivineContext::new(None)
}

fn total_strongholds_up_to(ring_number: usize) -> i32 {
    Ring::all().iter().take_while(|r| r.ring <= ring_number).map(|r| r.num_strongholds).sum()
}

fn probability_within(chunks: &[Chunk], radius: f64) -> f64 {
    let origin = Chunk::new(0, 0);
    let mut total = 0.0;
    for c in chunks {
        if f64::from(c.chunk_distance_squared(&origin)) > radius * radius {
            continue;
        }
        total += c.weight;
    }
    total
}

fn by_coords(chunks: &[Chunk]) -> HashMap<(i32, i32), f64> {
    chunks.iter().map(|c| ((c.x, c.z), c.weight)).collect()
}

fn assert_coords_in_square(chunks: &[Chunk], x: i32, z: i32, radius: i32) {
    let mut seen = HashSet::new();
    for c in chunks {
        assert!(seen.insert((c.x, c.z)), "Already contained chunk {c:?}");
        assert!((c.x - x).abs() <= radius && (c.z - z).abs() <= radius, "Chunk {c:?} is not in the square");
    }
    assert_eq!(chunks.len() as i32, (1 + 2 * radius) * (1 + 2 * radius), "Wrong number of chunks.");
}

fn weight_at(chunks: &[Chunk], x: i32, z: i32) -> f64 {
    chunks.iter().find(|c| c.x == x && c.z == z).unwrap().weight
}

/// Asserts per-chunk, RMS and mean error bounds of `actual` against `expected`, as the Java accuracy tests do.
fn assert_accuracy(
    actual: &[Chunk],
    expected: &HashMap<(i32, i32), f64>,
    avg_weight: f64,
    max_rel: f64,
    max_rms: f64,
    skip_missing: bool,
) {
    let mut total_squared_error = 0.0;
    let mut total_error = 0.0;
    let mut num_non_zero = 0;
    let mut num_chunks = 0;
    for c in actual {
        let Some(&e) = expected.get(&(c.x, c.z)) else {
            assert!(skip_missing, "chunk {c:?} missing from the reference prior");
            continue;
        };
        assert!(
            (e - c.weight).abs() <= avg_weight * max_rel,
            "Maximum allowed relative error exceeded for chunk {c:?} (expected {e})"
        );
        num_chunks += 1;
        let error = c.weight - e;
        total_error += error;
        if e != 0.0 {
            num_non_zero += 1;
            total_squared_error += error * error;
        }
    }
    let mean_error = total_error / f64::from(num_chunks);
    let rms = (total_squared_error / f64::from(num_non_zero)).sqrt();
    assert!(rms / avg_weight <= max_rms, "Relative RMS {} exceeded {max_rms}", rms / avg_weight);
    assert!(mean_error.abs() <= 1e-6, "Mean error {mean_error} exceeded 1 PPM");
}

fn average_weight_in_ring(ring: &Ring) -> f64 {
    let area = PI
        * (ring.outer_radius_post_snapping * ring.outer_radius_post_snapping
            - ring.inner_radius_post_snapping * ring.inner_radius_post_snapping);
    f64::from(ring.num_strongholds) / area
}

// ---- PriorTests --------------------------------------------------------------------------

#[test]
fn prior_probability_sums_to_number_of_strongholds() {
    for ring_number in [0, 1] {
        let ring = Ring::get(ring_number);
        let prior = Prior::new(0, 0, ring.outer_radius_post_snapping.ceil() as i32, &no_divine());
        let total = probability_within(prior.chunks(), ring.outer_radius_post_snapping);
        let expected = f64::from(total_strongholds_up_to(ring_number));
        assert!((total - expected).abs() <= 1e-3, "ring {ring_number}: {total} != {expected}");
    }
}

#[test]
fn prior_probability_sums_to_number_of_strongholds_with_fossil_divine() {
    let ring = Ring::get(0);
    for fossil in [0, 2, 6, 13, 15] {
        let divine = DivineContext::new(Some(Fossil::new(fossil)));
        let prior = Prior::new(0, 0, ring.outer_radius_post_snapping.ceil() as i32, &divine);
        let total = probability_within(prior.chunks(), ring.outer_radius_post_snapping);
        assert!((total - f64::from(ring.num_strongholds)).abs() <= 3e-3, "fossil {fossil}: {total}");
    }
}

#[test]
fn prior_get_chunks_returns_correct_chunk_coords() {
    for (x, z, r) in [(128, 0, 3), (100, -100, 10), (-50, 111, 6)] {
        assert_coords_in_square(Prior::new(x, z, r, &no_divine()).chunks(), x, z, r);
        assert_coords_in_square(Prior::approximated(x, z, r, &no_divine()).chunks(), x, z, r);
    }
}

#[test]
fn prior_probability_at_given_coords_is_independent_of_radius() {
    for (x, z, r) in [(128, 0, 3), (100, -100, 10), (-50, 111, 6), (-150, -10, 20)] {
        let prior0 = Prior::new(x, z, 0, &no_divine());
        let prior = Prior::new(x, z, r, &no_divine());
        assert_eq!(prior0.chunks()[0].weight, weight_at(prior.chunks(), x, z));
        let prior0 = Prior::approximated(x, z, 0, &no_divine());
        let prior = Prior::approximated(x, z, r, &no_divine());
        assert_eq!(prior0.chunks()[0].weight, weight_at(prior.chunks(), x, z));
    }
}

#[test]
fn prior_probability_at_given_coords_is_independent_of_center() {
    for (x, z, dx, dz) in [(128, 0, 10, 0), (100, -100, 0, 7), (-50, 111, 5, -12), (-150, -10, -20, 20)] {
        let prior0 = Prior::new(x, z, 0, &no_divine());
        let prior = Prior::new(x + dx, z + dz, dx.abs().max(dz.abs()), &no_divine());
        let expected = prior0.chunks()[0].weight;
        let actual = weight_at(prior.chunks(), x, z);
        assert!((expected - actual).abs() <= 1e-12 * expected, "({x}, {z}): {expected} != {actual}");
    }
}

// ---- ApproximatedPriorTests --------------------------------------------------------------

#[test]
fn approximated_prior_probability_sums_to_number_of_strongholds() {
    for ring_number in 0..4 {
        let ring = Ring::get(ring_number);
        let prior = Prior::approximated(0, 0, ring.outer_radius_post_snapping.ceil() as i32, &no_divine());
        let total = probability_within(prior.chunks(), ring.outer_radius_post_snapping);
        let expected = f64::from(total_strongholds_up_to(ring_number));
        assert!((total - expected).abs() <= expected * 1e-4, "ring {ring_number}: {total} != {expected}");
    }
}

fn first_ring_priors() -> &'static (Prior, Prior) {
    static PRIORS: OnceLock<(Prior, Prior)> = OnceLock::new();
    PRIORS.get_or_init(|| {
        let radius = Ring::get(0).outer_radius_post_snapping.ceil() as i32;
        (Prior::approximated(0, 0, radius, &no_divine()), Prior::new(0, 0, radius, &no_divine()))
    })
}

#[test]
fn approximated_prior_should_be_non_zero_if_true_prior_is_non_zero() {
    let (approximated, exact) = first_ring_priors();
    let expected = by_coords(exact.chunks());
    for c in approximated.chunks() {
        if c.weight == 0.0 {
            assert_eq!(
                expected[&(c.x, c.z)],
                0.0,
                "If the real probability is non-zero, the approximated probability has to be non-zero."
            );
        }
    }
}

#[test]
fn approximated_prior_accuracy_first_ring() {
    let (approximated, exact) = first_ring_priors();
    let avg = average_weight_in_ring(Ring::get(0));
    assert_accuracy(approximated.chunks(), &by_coords(exact.chunks()), avg, 0.15, 0.015, false);
}

// ---- RayApproximatedPriorTests -----------------------------------------------------------

fn true_prior_second_ring() -> &'static HashMap<(i32, i32), f64> {
    static PRIOR: OnceLock<HashMap<(i32, i32), f64>> = OnceLock::new();
    PRIOR.get_or_init(|| {
        let radius = Ring::get(1).outer_radius_post_snapping.ceil() as i32;
        by_coords(Prior::new(0, 0, radius, &no_divine()).chunks())
    })
}

fn ray_prior(x: f64, z: f64, angle: f64) -> RayApproximatedPrior {
    RayApproximatedPrior::new(&Ray(x, z, angle), 10.0 * PI / 180.0, &no_divine(), McVersion::Pre119)
}

#[test]
fn ray_prior_chunks_stay_within_stronghold_bounds_when_ray_misses_all_rings() {
    for (x, z, angle) in
        [(1e5, 1e5, 180.0), (1e5, 1e5, -90.0), (1e5, 1e5, -135.0), (-1e5, 1e5, -90.0), (1e5, -1e5, 180.0)]
    {
        let prior = RayApproximatedPrior::new(&Ray(x, z, angle), 0.03 * PI / 180.0, &no_divine(), McVersion::Pre119);
        for c in prior.chunks() {
            assert!(c.x.abs().min(c.z.abs()) <= MAX_CHUNK, "chunk {c:?} is outside the stronghold rings");
            assert_eq!(c.weight, 0.0);
        }
    }
}

#[test]
fn ray_prior_probabilities_are_identical_to_approximated_prior() {
    let ring = Ring::get(0);
    let approximated = by_coords(first_ring_priors().0.chunks());
    for (x, z, angle) in [(8.0, 8.0, 0.0), (0.0, -5000.0, 25.0), (1000.0, -1000.0, 45.0), (-150.0, -10.0, 20.0)] {
        assert_accuracy(
            ray_prior(x, z, angle).chunks(),
            &approximated,
            average_weight_in_ring(ring),
            0.05,
            0.001,
            true,
        );
    }
}

#[test]
fn ray_prior_approximation_accuracy_first_ring() {
    let avg = average_weight_in_ring(Ring::get(0));
    for (x, z, angle) in [(8.0, 8.0, 0.0), (1000.0, -1000.0, 45.0), (-150.0, -10.0, 20.0)] {
        assert_accuracy(ray_prior(x, z, angle).chunks(), true_prior_second_ring(), avg, 0.15, 0.02, true);
    }
}

#[test]
fn ray_prior_approximation_accuracy_second_ring() {
    let avg = average_weight_in_ring(Ring::get(1));
    for (x, z, angle) in
        [(0.0, -5000.0, 25.0), (-1000.0, 5000.0, -95.0), (-4000.0, 300.0, -45.0), (3000.0, -4000.0, -170.0)]
    {
        assert_accuracy(ray_prior(x, z, angle).chunks(), true_prior_second_ring(), avg, 0.15, 0.03, true);
    }
}

// ---- PosteriorTests ----------------------------------------------------------------------

#[test]
fn contradicting_throws_give_failed_result_without_nan() {
    for use_advanced_statistics in [true, false] {
        let std = 0.01;
        let calculator = Calculator::new(
            CalculatorSettings::new(use_advanced_statistics, McVersion::Pre119),
            StandardDeviationSettings { std, alt_std: std, manual_std: std, boat_std: std, zoomed_std: None },
        );
        let divine = no_divine();
        let throws = [
            EnderEyeThrow::new(0.0, 0.0, 0.0, -31.0, 0.0, 0, EnderEyeThrowType::Normal),
            EnderEyeThrow::new(500.0, 0.0, 180.0, -31.0, 0.0, 0, EnderEyeThrowType::Normal),
        ];
        let posterior = calculator.posterior(&throws, &divine).unwrap();
        assert!(!posterior.chunks().is_empty());
        for c in posterior.chunks() {
            assert!(c.weight.is_finite(), "Weight of {c:?} is not finite");
        }
        let result = calculator.triangulate(&throws, &divine).unwrap();
        assert!(!result.success());
    }
}

#[test]
fn throw_from_diagonal_towards_origin_gives_finite_normalized_weights() {
    for (x, z, std) in [(7000.5f64, 7000.5f64, 0.1), (12000.5, -12000.5, 0.01), (100000.0, 100000.0, 0.001)] {
        let calculator = Calculator::new(
            CalculatorSettings::new(true, McVersion::Pre119),
            StandardDeviationSettings { std, alt_std: std, manual_std: std, boat_std: std, zoomed_std: None },
        );
        let angle = -180.0 / PI * math::atan2(-x, -z);
        let throws = [EnderEyeThrow::new(x, z, angle, -31.0, 0.0, 0, EnderEyeThrowType::Normal)];
        let posterior = calculator.posterior(&throws, &no_divine()).unwrap();
        assert!(!posterior.chunks().is_empty());
        let mut weight_sum = 0.0;
        for c in posterior.chunks() {
            assert!(c.weight.is_finite(), "Weight of {c:?} is not finite");
            weight_sum += c.weight;
        }
        assert!((weight_sum - 1.0).abs() <= 1e-9, "({x}, {z}): weights sum to {weight_sum}");
    }
}

#[test]
fn closest_stronghold_condition_gives_zero_weight_outside_every_ring() {
    for (x, z, angle, std) in
        [(0.0, 0.0, -90.0, 0.1), (2000.0, 0.0, -90.0, 0.03), (-2000.0, 2000.0, 135.0, 0.1), (3000.0, 0.0, 90.0, 0.03)]
    {
        let calculator = Calculator::new(
            CalculatorSettings::new(true, McVersion::Pre119),
            StandardDeviationSettings { std, alt_std: std, manual_std: std, boat_std: std, zoomed_std: None },
        );
        let throws = [EnderEyeThrow::new(x, z, angle, -31.0, 0.0, 0, EnderEyeThrowType::Normal)];
        let posterior = calculator.posterior(&throws, &no_divine()).unwrap();
        let mut chunks_outside_rings = 0;
        for c in posterior.chunks() {
            if Ring::containing(f64::from(c.x * c.x + c.z * c.z).sqrt()).is_none() {
                assert_eq!(c.weight, 0.0, "Weight of {c:?} should be 0");
                chunks_outside_rings += 1;
            }
        }
        assert!(chunks_outside_rings > 0);
    }
}

// ---- DivineContextTests ------------------------------------------------------------------

#[test]
fn divine_density_at_angle_is_periodic() {
    let divine = DivineContext::new(Some(Fossil::new(5)));
    for phi in [0.3, 1.0, 2.5, 4.0, 6.0] {
        let density = divine.density_at_angle_before_snapping(phi);
        assert_eq!(density, divine.density_at_angle_before_snapping(phi + 2.0 * PI));
        assert_eq!(density, divine.density_at_angle_before_snapping(phi + 4.0 * PI));
        assert_eq!(density, divine.density_at_angle_before_snapping(phi - 2.0 * PI));
    }
}

#[test]
fn divine_density_at_angle_wraps_to_zero() {
    let divine = DivineContext::new(Some(Fossil::new(5)));
    for phi in [2.0 * PI, -1e-17] {
        assert_eq!(divine.density_at_angle_before_snapping(0.0), divine.density_at_angle_before_snapping(phi));
    }
}
