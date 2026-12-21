//! Telling a throw made too far away from a misread one (upstream #62, #70).

use std::f64::consts::PI;

use oxeye_core::calculator::{Calculator, FailureReason};
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use oxeye_core::math;
use oxeye_core::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};
use oxeye_core::version::McVersion;

fn calculator(model: StrongholdModel, sigma: f64) -> Calculator {
    let std =
        StandardDeviationSettings { std: sigma, alt_std: sigma, manual_std: sigma, boat_std: sigma, zoomed_std: None };
    Calculator::new(CalculatorSettings::new(true, McVersion::Pre119).with_stronghold_model(model), std)
}

fn models() -> [StrongholdModel; 2] {
    [StrongholdModel::Classic, StrongholdModel::Robust(RobustSettings::default())]
}

fn throw(x: f64, z: f64, angle: f64) -> EnderEyeThrow {
    EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal)
}

/// A throw from (x, z) at the stronghold in chunk (100, 60), `error` degrees off.
fn aimed(x: f64, z: f64, error: f64) -> EnderEyeThrow {
    let dx = 100.0 * 16.0 + 8.0 - x;
    let dz = 60.0 * 16.0 + 8.0 - z;
    throw(x, z, -math::atan2(dx, dz) * 180.0 / PI + error)
}

fn reason(model: StrongholdModel, sigma: f64, throws: &[EnderEyeThrow]) -> Option<FailureReason> {
    calculator(model, sigma).triangulate(throws, &DivineContext::new(None)).unwrap().failure_reason()
}

#[test]
fn coordinates_far_outside_the_rings_are_too_far() {
    // #70: a random teleport to (200000, 10000).
    let toward_origin = -math::atan2(-200000.0, -10000.0) * 180.0 / PI;
    for model in models() {
        // The usual σ makes the candidate set too large to be worth computing.
        assert_eq!(
            reason(model, 0.1, &[throw(200000.0, 10000.0, toward_origin)]),
            Some(FailureReason::TooFar),
            "{model:?}"
        );
        // Looking away from the rings there is nothing to find at all.
        for sigma in [0.0046, 0.01, 0.1] {
            let away = throw(200000.0, 10000.0, toward_origin + 180.0);
            assert_eq!(reason(model, sigma, &[away]), Some(FailureReason::TooFar), "{model:?} {sigma}");
        }
        // A very sharp σ may still find a chunk, with a negligible certainty, but it never panics or hangs.
        let _ = reason(model, 0.0046, &[throw(200000.0, 10000.0, toward_origin)]);
    }
}

#[test]
fn a_first_throw_that_only_points_beyond_the_closest_stronghold_limit_is_too_far() {
    // #62: from inside the first ring the narrow cone around this ray has no chunk near the player, only chunks on
    // the other side of the origin, which no closest stronghold can be.
    for model in models() {
        assert_eq!(reason(model, 0.01, &[throw(2000.0, 0.0, 90.0)]), Some(FailureReason::TooFar), "{model:?}");
    }
}

#[test]
fn a_botched_first_throw_is_a_misread_for_the_classic_model() {
    let throws = [aimed(300.0, 200.0, 1.5), aimed(500.0, -100.0, 0.004), aimed(100.0, 500.0, -0.003)];
    assert_eq!(reason(StrongholdModel::Classic, 0.01, &throws), Some(FailureReason::Misread));
}

#[test]
fn a_successful_result_has_no_failure_reason() {
    let throws = [aimed(300.0, 200.0, 0.004), aimed(500.0, -100.0, -0.003)];
    for model in models() {
        assert_eq!(reason(model, 0.01, &throws), None, "{model:?}");
    }
}
