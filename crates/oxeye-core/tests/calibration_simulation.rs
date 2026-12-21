//! Synthetic calibration sessions with a known σ: the estimate, its interval, the outlier rule and the bias test
//! must behave as advertised, and the calibrator must reject the mistakes it claims to catch.

use oxeye_core::calibration::{analyze, required_throws, Center, ThrowStatus, ViewClass};
use oxeye_core::endereye::DetectedGameView;
use oxeye_core::model::datastate::calibrator::{Calibrator, CalibratorStep, ThrowRejection, ThrowValidation};
use oxeye_core::position::{Dimension, PlayerPosition};
use oxeye_core::preferences::Preferences;
use oxeye_core::settings::CalculatorSettings;
use oxeye_core::version::McVersion;

struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        let u = self.uniform().max(1e-300);
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * self.uniform()).cos()
    }
}

const SESSIONS: usize = 2000;

fn rate(count: usize, total: usize) -> f64 {
    count as f64 / total as f64
}

#[test]
fn clean_sessions_recover_sigma_within_the_interval() {
    let n = required_throws(Center::Zero);
    let mut rng = Rng(0x5EED_0001);
    for sigma in [0.004, 0.03, 0.1] {
        let (mut covered, mut flagged_sessions, mut false_bias, mut disagree, mut ratio_sum) = (0, 0, 0, 0, 0.0);
        for _ in 0..SESSIONS {
            let errors: Vec<f64> = (0..n).map(|_| sigma * rng.normal()).collect();
            let analysis = analyze(&errors, &[], false);
            let estimate = analysis.estimate.unwrap();
            covered += usize::from(estimate.contains(sigma));
            flagged_sessions += usize::from(analysis.statuses.contains(&ThrowStatus::Outlier));
            false_bias += usize::from(analysis.bias_significant);
            disagree += usize::from(analysis.estimators_disagree);
            ratio_sum += estimate.sigma / sigma;
            assert!(analysis.precise_enough() || analysis.accepted < n);
        }
        let coverage = rate(covered, SESSIONS);
        println!(
            "σ={sigma} n={n}: coverage {coverage:.3}, mean σ̂/σ {:.3}, sessions with a false outlier {:.3}, \
             false bias {:.3}, estimators disagree {:.3}",
            ratio_sum / SESSIONS as f64,
            rate(flagged_sessions, SESSIONS),
            rate(false_bias, SESSIONS),
            rate(disagree, SESSIONS)
        );
        assert!((0.72..=0.78).contains(&coverage), "the 75% interval covered σ {coverage}");
        assert!((ratio_sum / SESSIONS as f64 - 1.0).abs() < 0.03);
        assert!(rate(flagged_sessions, SESSIONS) < 0.05);
        assert!(rate(false_bias, SESSIONS) < 0.02);
        assert!(rate(disagree, SESSIONS) < 0.03);
    }
}

#[test]
fn injected_mismeasurements_are_flagged_and_left_out() {
    let n = 30;
    let sigma = 0.02;
    let mut rng = Rng(0x5EED_0002);
    let (mut caught, mut injected, mut covered) = (0, 0, 0);
    for _ in 0..SESSIONS {
        let mut errors: Vec<f64> = (0..n).map(|_| sigma * rng.normal()).collect();
        let bad = [(rng.uniform() * n as f64) as usize, (rng.uniform() * n as f64) as usize];
        for &i in &bad {
            let sign = if rng.uniform() < 0.5 { -1.0 } else { 1.0 };
            errors[i] = sign * sigma * (6.0 + 6.0 * rng.uniform());
        }
        let analysis = analyze(&errors, &[], false);
        let distinct = if bad[0] == bad[1] { 1 } else { 2 };
        injected += distinct;
        caught += bad.iter().take(distinct).filter(|&&i| analysis.statuses[i] == ThrowStatus::Outlier).count();
        covered += usize::from(analysis.estimate.unwrap().contains(sigma));
    }
    let detection = rate(caught, injected);
    let coverage = rate(covered, SESSIONS);
    println!("6-12σ mismeasurements: detection {detection:.3}, coverage after exclusion {coverage:.3}");
    assert!(detection > 0.95, "{detection}");
    assert!(coverage > 0.65, "{coverage}");
}

#[test]
fn a_systematic_bias_is_detected_and_its_correction_restores_coverage() {
    let n = required_throws(Center::Mean);
    let sigma = 0.01;
    let mut rng = Rng(0x5EED_0003);
    for (bias, min_power) in [(0.5, 0.25), (1.0, 0.95)] {
        let (mut detected, mut covered_after_correction) = (0, 0);
        for _ in 0..SESSIONS {
            let errors: Vec<f64> = (0..n).map(|_| sigma * (bias + rng.normal())).collect();
            detected += usize::from(analyze(&errors, &[], false).bias_significant);
            covered_after_correction += usize::from(analyze(&errors, &[], true).estimate.unwrap().contains(sigma));
        }
        let power = rate(detected, SESSIONS);
        let coverage = rate(covered_after_correction, SESSIONS);
        println!("bias {bias}σ, n={n}: detected {power:.3}, coverage about the mean {coverage:.3}");
        assert!(power >= min_power, "{power}");
        assert!((0.70..=0.78).contains(&coverage), "{coverage}");
    }
}

// ---- the whole calibrator ----

const STRONGHOLD: (f64, f64) = (92.0 * 16.0 + 8.0, -13.0 * 16.0 + 8.0);

fn f3c(x: f64, z: f64, angle: f64, pitch: f64) -> PlayerPosition {
    PlayerPosition {
        x_in_player_dimension: x,
        z_in_player_dimension: z,
        y_in_player_dimension: Some(251.0),
        horizontal_angle: (angle * 100.0).round() / 100.0,
        vertical_angle: Some(pitch),
        dimension: Dimension::Overworld,
        correction_increments: 0,
    }
}

fn last_teleport(steps: &[CalibratorStep]) -> Option<(f64, f64)> {
    steps.iter().rev().find_map(|s| match s {
        CalibratorStep::Command(c) if c.starts_with("tp @p") && c.contains(" 251 ") => {
            let parts: Vec<f64> = c.split(' ').skip(2).filter_map(|p| p.parse().ok()).collect();
            Some((parts[0], parts[2]))
        }
        _ => None,
    })
}

fn bearing(x: f64, z: f64) -> f64 {
    -(STRONGHOLD.0 - x).atan2(STRONGHOLD.1 - z).to_degrees()
}

fn validated(seed: u64) -> Calibrator {
    let mut calibrator = Calibrator::new(CalculatorSettings::new(true, McVersion::Pre119), false, false, move || {
        (seed % 97) as f64 / 97.0
    });
    calibrator.set_validation(Some(ThrowValidation {
        max_abs_error: 1.0,
        expected_view: Some(ViewClass::Normal),
        display_height: Some(1080.0),
        configured_tall_height: 16384.0,
    }));
    calibrator.set_detected_game_view(DetectedGameView { height: Some(1080.0), fov: Some(70.0) });
    calibrator
}

#[test]
fn simulated_players_are_measured_and_their_mistakes_rejected() {
    let preferences = Preferences::default();
    let sigma = 0.02;
    let (mut covered, sessions) = (0usize, 12u64);
    let mut rejections = [0usize; 4];
    for session in 0..sessions {
        let mut rng = Rng(0xCA11_B000 + session);
        let mut calibrator = validated(session);
        let mut at = last_teleport(
            &calibrator.on_new_detailed_player_position_inputted(&f3c(0.0, 0.0, 0.0, -31.2), &preferences),
        )
        .unwrap();
        let mut errors_added = 0;
        while calibrator.num_throws() < 30 {
            let (x, z) = at;
            let honest = bearing(x, z) + sigma * rng.normal();
            let mistake = (rng.uniform() * 12.0) as usize;
            let determined = calibrator.is_stronghold_determined();
            let (position, expected) = match mistake {
                0 => (f3c(x + 1.5, z, honest, -31.2), Some(0)),
                1 => (f3c(x, z, honest, 12.0), Some(1)),
                2 if determined => (f3c(x, z, honest + 4.0, -31.2), Some(2)),
                3 => {
                    calibrator.set_detected_game_view(DetectedGameView { height: Some(16384.0), fov: Some(30.0) });
                    (f3c(x, z, honest, -31.2), Some(3))
                }
                _ => (f3c(x, z, honest, -31.2), None),
            };
            let before = calibrator.num_throws();
            let steps = calibrator.on_new_detailed_player_position_inputted(&position, &preferences);
            calibrator.set_detected_game_view(DetectedGameView { height: Some(1080.0), fov: Some(70.0) });
            let rejection = calibrator.last_rejection();
            match expected {
                Some(kind) => {
                    let matched = matches!(
                        (kind, rejection),
                        (0, Some(ThrowRejection::Moved { .. }))
                            | (1, Some(ThrowRejection::BelowHorizon { .. }))
                            | (2, Some(ThrowRejection::ImplausibleAngle { .. }))
                            | (3, Some(ThrowRejection::WrongView { .. }))
                    );
                    assert!(matched, "mistake {kind} gave {rejection:?}");
                    assert_eq!(calibrator.num_throws(), before);
                    rejections[kind] += 1;
                }
                None => {
                    assert_eq!(rejection, None);
                    assert_eq!(calibrator.num_throws(), before + 1);
                    errors_added += 1;
                }
            }
            at = last_teleport(&steps).unwrap();
        }
        assert_eq!(errors_added, 30);
        assert!(calibrator.is_stronghold_determined());
        let errors = calibrator.errors(McVersion::Pre119).unwrap();
        let analysis = analyze(&errors, &[], false);
        covered += usize::from(analysis.estimate.unwrap().contains(sigma));
    }
    println!("pipeline: covered {covered}/{sessions}, rejections (moved, horizon, angle, view) {rejections:?}");
    assert!(rejections.iter().all(|r| *r > 0), "{rejections:?}");
    assert!(covered as u64 >= sessions / 2, "{covered}");
}

#[test]
fn a_removed_throw_is_measured_again_where_it_was() {
    let preferences = Preferences::default();
    let mut calibrator = validated(1);
    let mut at =
        last_teleport(&calibrator.on_new_detailed_player_position_inputted(&f3c(0.0, 0.0, 0.0, -31.2), &preferences))
            .unwrap();
    let mut positions = Vec::new();
    for _ in 0..3 {
        positions.push(at);
        let steps = calibrator
            .on_new_detailed_player_position_inputted(&f3c(at.0, at.1, bearing(at.0, at.1), -31.2), &preferences);
        at = last_teleport(&steps).unwrap();
    }
    let steps = calibrator.remove_throw(1, &preferences);
    assert_eq!(calibrator.num_throws(), 2);
    assert_eq!(last_teleport(&steps).unwrap(), positions[1]);
    let (x, z) = positions[1];
    calibrator.on_new_detailed_player_position_inputted(&f3c(x, z, bearing(x, z), -31.2), &preferences);
    assert_eq!(calibrator.last_rejection(), None, "measuring at the old spot is not a move");
    assert_eq!(calibrator.num_throws(), 3);
    assert!(calibrator.remove_throw(9, &preferences).is_empty());
}
