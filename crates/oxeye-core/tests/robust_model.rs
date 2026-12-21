use std::f64::consts::PI;

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType, ThrowTrust};
use oxeye_core::math;
use oxeye_core::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};
use oxeye_core::version::McVersion;

const STRONGHOLD: (i32, i32) = (100, 60);

fn throw_at(x: f64, z: f64, error: f64) -> EnderEyeThrow {
    let coord = f64::from(McVersion::Pre119.stronghold_chunk_coord());
    let dx = f64::from(STRONGHOLD.0) * 16.0 + coord - x;
    let dz = f64::from(STRONGHOLD.1) * 16.0 + coord - z;
    let angle = -math::atan2(dx, dz) * 180.0 / PI;
    EnderEyeThrow::new(x, z, angle + error, -31.6, 0.0, 0, EnderEyeThrowType::Normal)
}

fn calculator(model: StrongholdModel) -> Calculator {
    let std =
        StandardDeviationSettings { std: 0.01, alt_std: 0.01, manual_std: 0.01, boat_std: 0.01, zoomed_std: None };
    Calculator::new(CalculatorSettings::new(true, McVersion::Pre119).with_stronghold_model(model), std)
}

fn robust() -> Calculator {
    calculator(StrongholdModel::Robust(RobustSettings::default()))
}

fn clean_throws() -> Vec<EnderEyeThrow> {
    vec![throw_at(300.0, 200.0, 0.004), throw_at(500.0, -100.0, -0.006), throw_at(100.0, 500.0, 0.003)]
}

#[test]
fn clean_throws_give_the_classic_answer_and_flag_nothing() {
    let divine = DivineContext::new(None);
    let classic = calculator(StrongholdModel::Classic).triangulate(&clean_throws(), &divine).unwrap();
    let robust = robust().triangulate(&clean_throws(), &divine).unwrap();
    let (c, r) = (classic.best_prediction().chunk, robust.best_prediction().chunk);
    assert_eq!((c.x, c.z), STRONGHOLD);
    assert_eq!((r.x, r.z), STRONGHOLD);
    assert!((c.weight - r.weight).abs() < 0.02, "classic {} robust {}", c.weight, r.weight);
    assert!(classic.throw_outliers().is_empty());
    assert_eq!(robust.throw_outliers().len(), 3);
    assert!(robust.suspected_throws().is_empty());
    assert!(robust.throw_outliers().iter().all(|o| o.unwrap().overall < 0.05));
}

#[test]
fn a_botched_first_throw_is_set_aside() {
    let divine = DivineContext::new(None);
    let mut throws = clean_throws();
    throws[0] = throw_at(300.0, 200.0, 1.5);
    let classic = calculator(StrongholdModel::Classic).triangulate(&throws, &divine).unwrap();
    assert!(!classic.success() || (classic.best_prediction().chunk.x, classic.best_prediction().chunk.z) != STRONGHOLD);

    let result = robust().triangulate(&throws, &divine).unwrap();
    let best = result.best_prediction().chunk;
    assert_eq!((best.x, best.z), STRONGHOLD);
    assert!(best.weight > 0.9, "{}", best.weight);
    assert_eq!(result.suspected_throws(), vec![0]);
    let outlier = result.throw_outliers()[0].unwrap();
    assert!(outlier.overall > 0.99 && outlier.top > 0.99, "{outlier:?}");
}

#[test]
fn ignored_throws_are_left_out_and_keep_their_slot() {
    let divine = DivineContext::new(None);
    let mut throws = clean_throws();
    throws.insert(1, throw_at(400.0, 0.0, 20.0).with_trust(ThrowTrust::Ignored));
    for model in [StrongholdModel::Classic, StrongholdModel::Robust(RobustSettings::default())] {
        let result = calculator(model).triangulate(&throws, &divine).unwrap();
        let best = result.best_prediction().chunk;
        assert_eq!((best.x, best.z), STRONGHOLD);
    }
    let result = robust().triangulate(&throws, &divine).unwrap();
    assert_eq!(result.throw_outliers().len(), 4);
    assert!(result.throw_outliers()[1].is_none());
    assert!(result.suspected_throws().is_empty());

    let all_ignored: Vec<_> = throws.iter().map(|t| t.with_trust(ThrowTrust::Ignored)).collect();
    assert!(robust().triangulate(&all_ignored, &divine).is_none());
}

#[test]
fn a_trusted_throw_is_never_treated_as_botched() {
    let divine = DivineContext::new(None);
    let mut throws = clean_throws();
    throws[0] = throw_at(300.0, 200.0, 1.5).with_trust(ThrowTrust::Trusted);
    let result = robust().triangulate(&throws, &divine).unwrap();
    assert_eq!(result.throw_outliers()[0].unwrap().overall, 0.0);
    assert_ne!((result.best_prediction().chunk.x, result.best_prediction().chunk.z), STRONGHOLD);
}

#[test]
fn contradictory_throws_do_not_underflow() {
    let divine = DivineContext::new(None);
    let throws = vec![throw_at(300.0, 200.0, 0.0), throw_at(500.0, -100.0, 60.0), throw_at(100.0, 500.0, -80.0)];
    let result = robust().triangulate(&throws, &divine).unwrap();
    let total: f64 = result.top_chunks().iter().map(|c| c.weight).sum();
    assert!((total - 1.0).abs() < 1e-9, "{total}");
    assert!(result.top_chunks().iter().all(|c| c.weight.is_finite()));
    assert!(result.throw_outliers().iter().all(|o| o.unwrap().overall.is_finite()));
}
