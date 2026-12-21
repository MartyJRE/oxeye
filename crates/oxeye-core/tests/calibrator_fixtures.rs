mod common;

use common::{int, load, num, Checker};
use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::math;
use oxeye_core::model::datastate::calibrator::{Calibrator, CalibratorStep};
use oxeye_core::position::{Dimension, PlayerPosition};
use oxeye_core::preferences::Preferences;
use oxeye_core::settings::{CalculatorSettings, StandardDeviationSettings};
use oxeye_core::version::McVersion;
use serde_json::Value;

fn xorshift(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed | 1;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn position(input: &Value) -> PlayerPosition {
    let detailed = input.get("y").is_some();
    PlayerPosition {
        x_in_player_dimension: num(&input["x"]),
        z_in_player_dimension: num(&input["z"]),
        y_in_player_dimension: detailed.then(|| num(&input["y"])),
        horizontal_angle: num(&input["yaw"]),
        vertical_angle: detailed.then(|| num(&input["pitch"])),
        dimension: Dimension::Overworld,
        correction_increments: input.get("correction_increments").map_or(0, |v| int(v) as i32),
    }
}

/// Splits `tp @p x y z alpha pitch` into the masked form and the alpha.
fn mask_alpha(command: &str) -> (String, Option<f64>) {
    let parts: Vec<&str> = command.split(' ').collect();
    if parts.len() == 7 && parts[0] == "tp" {
        let mut masked = parts.clone();
        masked[5] = "ALPHA";
        return (masked.join(" "), parts[5].parse().ok());
    }
    (command.to_owned(), None)
}

#[test]
fn replay_calibrator() {
    let ck = Checker::new("calibrator.json");
    let root = load("calibrator.json");
    for (index, s) in root["scenarios"].as_array().unwrap().iter().enumerate() {
        let id = s["id"].as_str().unwrap();
        let version = if s["mc_version"] == "POST_119" { McVersion::Post119 } else { McVersion::Pre119 };
        let adv = s["adv_statistics"].as_bool().unwrap();
        let preferences = Preferences {
            crosshair_correction: num(&s["crosshair_correction"]),
            sensitivity_automatic: num(&s["sensitivity_automatic"]),
            sensitivity_manual: num(&s["sensitivity_manual_f32"]) as f32,
            ..Preferences::default()
        };
        let (boat, manual) = (s["boat"].as_bool().unwrap(), s["manual"].as_bool().unwrap());
        let settings = CalculatorSettings::new(adv, version);
        let mut calibrator = Calibrator::new(settings, boat, manual, xorshift(6001 + index as u64));
        let std02 =
            StandardDeviationSettings { std: 0.2, alt_std: 0.2, manual_std: 0.2, boat_std: 0.2, zoomed_std: None };
        let reference = Calculator::new(settings, std02);
        for (k, step) in s["steps"].as_array().unwrap().iter().enumerate() {
            let at = |what: &str| format!("step {k} {what}");
            let input = &step["input"];
            let p = position(input);
            let steps = if manual {
                calibrator.on_new_limited_player_position_inputted(&p, &preferences)
            } else {
                calibrator.on_new_detailed_player_position_inputted(&p, &preferences)
            };
            if input["hotkey"] == "increment" {
                calibrator.on_increment_hotkey(&preferences);
            }
            let commands: Vec<&str> = steps
                .iter()
                .filter_map(|s| if let CalibratorStep::Command(c) = s { Some(c.as_str()) } else { None })
                .collect();
            let expected_commands = step["commands"].as_array().unwrap();
            ck.eq(id, &at("command count"), commands.len(), expected_commands.len());
            let mut alphas = Vec::new();
            for (c, e) in commands.iter().zip(expected_commands) {
                let (masked, alpha) = mask_alpha(c);
                ck.eq(id, &at("command"), masked, e.as_str().unwrap().to_owned());
                alphas.push(alpha);
            }
            ck.eq(id, &at("num_throws"), calibrator.num_throws(), int(&step["num_throws"]) as usize);
            ck.eq(
                id,
                &at("ready_to_calibrate"),
                calibrator.is_ready_to_calibrate(),
                step["ready_to_calibrate"].as_bool().unwrap(),
            );
            ck.eq(
                id,
                &at("stronghold_determined"),
                calibrator.is_stronghold_determined(),
                step["stronghold_determined"].as_bool().unwrap(),
            );
            ck.close(id, &at("std"), calibrator.std(version), &step["std"]);
            match (calibrator.errors(version), &step["errors"]) {
                (None, Value::Null) => {}
                (Some(errors), e) => {
                    let e = e.as_array().unwrap();
                    ck.eq(id, &at("errors length"), errors.len(), e.len());
                    for (a, e) in errors.iter().zip(e) {
                        ck.close(id, &at("error"), *a, e);
                    }
                }
                (errors, e) => panic!("{id}: {}: errors {errors:?} vs {e}", at("errors")),
            }
            let result = reference.triangulate(calibrator.throws(), &DivineContext::new(None));
            match (&step["best_chunk"], &result) {
                (Value::Null, None) => {}
                (e, Some(result)) => {
                    let best = result.best_prediction().chunk;
                    ck.eq(id, &at("best chunk"), (best.x, best.z), (int(&e[0]) as i32, int(&e[1]) as i32));
                    ck.close(id, &at("best weight"), best.weight, &e[2]);
                    // (a throw ignored because the player moved is re-issued with its own angle)
                    // The suggested alpha points at the prediction, give or take 5 degrees and boat rounding.
                    let moved = commands.iter().any(|c| c.starts_with("say "));
                    if let (false, Some(Some(alpha)), Some(next)) = (moved, alphas.last(), step["next_tp"].as_object())
                    {
                        let (x, z) = (num(&next["x"]), num(&next["z"]));
                        let bearing =
                            -math::atan2(f64::from(best.x * 16 + 8) - x, f64::from(best.z * 16 + 8) - z).to_degrees();
                        let diff = ((alpha - bearing) % 360.0 + 540.0) % 360.0 - 180.0;
                        assert!(diff.abs() <= 5.7, "{id}: {}: alpha {alpha} is {diff} degrees off", at("alpha"));
                    }
                }
                (e, None) => panic!("{id}: {}: expected best chunk {e}", at("best_chunk")),
            }
        }
        let final_throws = s["final_throws"].as_array().unwrap();
        ck.eq(id, "final throw count", calibrator.throws().len(), final_throws.len());
        for (t, e) in calibrator.throws().iter().zip(final_throws) {
            ck.close(id, "final throw angle", oxeye_core::position::OverworldRay::horizontal_angle(t), &e["angle"]);
            ck.close(id, "final throw correction", t.correction, &e["correction"]);
        }
    }
    ck.report();
}
