//! The evidence for verified-run mode: every calculator and blind golden fixture of the Java implementation is
//! replayed through `ModelState` (preferences, throw factory, angle adjustments, calculator) with verified-run mode on,
//! and must give Java's results. The stored preferences deliberately ask for everything the mode switches off (the
//! robust model, game view detection with a tall window and a 70° FOV, σ per throw from the view), so a result that
//! still matches Java shows those were really overridden.

mod common;

use common::{int, load, num, Checker};
use oxeye_core::divine::Fossil;
use oxeye_core::endereye::{DetectedGameView, EnderEyeThrow};
use oxeye_core::model::actions::endereye::{ChangeLastAngleAction, ToggleAltStdOnLastThrowAction};
use oxeye_core::model::actions::{Action, ActionContext};
use oxeye_core::model::input::EnderEyeThrowFactory;
use oxeye_core::model::ModelState;
use oxeye_core::position::{Dimension, PlayerPosition};
use oxeye_core::preferences::{AngleAdjustmentType, Preferences, StrongholdModelType};
use oxeye_core::stronghold::ChunkPrediction;
use oxeye_core::version::McVersion;
use serde_json::Value;

fn from_value<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

/// Verified-run mode on, and every oxeye-only option that changes a result switched on in the stored preferences.
fn verified_preferences() -> Preferences {
    Preferences {
        verified_run_mode: true,
        stronghold_model: StrongholdModelType::Robust,
        auto_detect_game_view: true,
        game_fov: 70.0,
        sigma_by_view: true,
        sigma_zoomed: 0.5,
        half_step_hotkeys: true,
        use_alt_std: true,
        ..Preferences::default()
    }
}

/// A tall (zoomed) window on a 1080p display: would trigger the zoomed σ and the detected tall step.
fn tempt_with_a_detected_tall_view(model: &mut ModelState) {
    model.set_detected_game_view(DetectedGameView { height: Some(8000.0), fov: Some(70.0) });
    model.set_display_height(Some(1080.0));
}

fn fixture_preferences(config: &Value) -> Preferences {
    let angle_adjustment_type = match config["angle_adjustment_type"].as_str().unwrap() {
        "TALL" => AngleAdjustmentType::Tall,
        "CUSTOM" => AngleAdjustmentType::Custom,
        _ => AngleAdjustmentType::Subpixel,
    };
    Preferences {
        sigma: num(&config["sigma_f32"]) as f32,
        sigma_alt: num(&config["sigma_alt_f32"]) as f32,
        sigma_manual: num(&config["sigma_manual_f32"]) as f32,
        sigma_boat: num(&config["sigma_boat_f32"]) as f32,
        use_adv_statistics: config["adv_statistics"].as_bool().unwrap(),
        mc_version: from_value::<McVersion>(&config["mc_version"]),
        crosshair_correction: num(&config["crosshair_correction"]),
        sensitivity_automatic: num(&config["sensitivity_automatic"]),
        sensitivity_manual: num(&config["sensitivity_manual_f32"]) as f32,
        angle_adjustment_type,
        resolution_height: num(&config["resolution_height_f32"]) as f32,
        custom_adjustment: num(&config["custom_adjustment"]),
        ..verified_preferences()
    }
}

struct InputThrow {
    throw: EnderEyeThrow,
    alt_std: bool,
    correction_steps: Vec<i32>,
}

/// Puts the scenario into the model as one transaction, so the calculator runs once.
struct LoadScenario {
    throws: Vec<InputThrow>,
    fossil: Option<Fossil>,
}

impl Action for LoadScenario {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.fossil.set(self.fossil);
        for input in &self.throws {
            ctx.state.throw_set.add(input.throw);
            if input.alt_std {
                ToggleAltStdOnLastThrowAction.execute(ctx);
            }
            for &steps in &input.correction_steps {
                ChangeLastAngleAction::new(steps).execute(ctx);
            }
        }
    }
}

/// Builds the throw with the model's own factory where the input allows it (F3+C and manual), as the clipboard does.
fn input_throw(model: &ModelState, input: &Value, config: &Value) -> InputThrow {
    let kind = input["kind"].as_str().unwrap();
    let limited = kind == "manual" || kind == "boat_manual";
    let position = PlayerPosition {
        x_in_player_dimension: num(&input["x"]),
        z_in_player_dimension: num(&input["z"]),
        y_in_player_dimension: (!limited).then(|| num(&input["y"])),
        horizontal_angle: num(&input["yaw"]),
        vertical_angle: (!limited).then(|| num(&input["pitch"])),
        dimension: Dimension::Overworld,
        correction_increments: 0,
    };
    let crosshair = num(&config["crosshair_correction"]);
    let throw = match kind {
        "normal" | "normal_alt_std" => EnderEyeThrowFactory::create_from_detailed_player_position(model, &position),
        "manual" => EnderEyeThrowFactory::create_from_limited_player_position(model, &position),
        "boat" | "boat_manual" => {
            let sensitivity =
                if limited { num(&config["sensitivity_manual_f32"]) } else { num(&config["sensitivity_automatic"]) };
            EnderEyeThrow::boat(&position, sensitivity, crosshair, num(&input["boat_angle"]) as f32)
        }
        other => panic!("unknown throw kind {other}"),
    };
    assert_eq!((throw.detected_height, throw.detected_fov, throw.zoomed), (None, None, false), "no game view is used");
    let correction_steps = input["correction_steps"].as_array().unwrap().iter().map(|v| int(v) as i32).collect();
    InputThrow { throw, alt_std: kind == "normal_alt_std", correction_steps }
}

fn check_prediction(ck: &Checker, id: &str, what: &str, p: &ChunkPrediction, player: &PlayerPosition, e: &Value) {
    ck.close(id, &format!("{what}.weight"), p.chunk.weight, &e["weight"]);
    ck.eq(id, &format!("{what}.success"), p.success, e["success"].as_bool().unwrap());
    if (i64::from(p.chunk.x), i64::from(p.chunk.z)) != (int(&e["chunk_x"]), int(&e["chunk_z"])) {
        // Only acceptable between near-tied weights; the weight check above already passed.
        return;
    }
    let info = p.structure_information(player);
    ck.eq(id, &format!("{what}.overworld_distance"), i64::from(info.overworld_distance), int(&e["overworld_distance"]));
    ck.close(id, &format!("{what}.travel_angle"), info.travel_angle, &e["travel_angle"]);
    ck.close(id, &format!("{what}.travel_angle_diff"), info.travel_angle_difference, &e["travel_angle_diff"]);
}

fn dimension(v: &Value) -> Dimension {
    match v.as_str().unwrap() {
        "OVERWORLD" => Dimension::Overworld,
        "NETHER" => Dimension::Nether,
        other => panic!("unknown dimension {other}"),
    }
}

fn replay(file: &'static str) {
    let ck = Checker::new(file);
    let root = load(file);
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let config = &s["config"];
        let mut model = ModelState::new(fixture_preferences(config));
        tempt_with_a_detected_tall_view(&mut model);
        assert_eq!(model.environment_state().calculator_settings, {
            let classic = Preferences { verified_run_mode: false, ..model.effective_preferences().clone() };
            oxeye_core::model::environment::calculator_settings(&classic)
        });

        let throws: Vec<InputThrow> =
            s["input_throws"].as_array().unwrap().iter().map(|input| input_throw(&model, input, config)).collect();
        let p = &s["player"];
        let player = PlayerPosition {
            x_in_player_dimension: num(&p["x"]),
            z_in_player_dimension: num(&p["z"]),
            y_in_player_dimension: Some(num(&p["y"])),
            horizontal_angle: num(&p["yaw"]),
            vertical_angle: Some(num(&p["pitch"])),
            dimension: dimension(&p["dimension"]),
            correction_increments: 0,
        };
        let fossil = config["fossil_x"].as_i64().map(|x| Fossil::new(x as i32));
        model.execute_immediately(&[
            &oxeye_core::model::actions::common::SetPlayerPositionAction::new(Some(player)),
            &LoadScenario { throws, fossil },
        ]);

        for (i, (actual, expected)) in model.throws().iter().zip(s["throws"].as_array().unwrap()).enumerate() {
            let what = format!("throw {i}");
            ck.eq(id, &format!("{what}.type"), actual.throw_type, from_value(&expected["type"]));
            ck.close(id, &format!("{what}.correction"), actual.correction, &expected["correction"]);
            let std = actual.standard_deviation(&model.environment_state().standard_deviation_settings);
            ck.close(id, &format!("{what}.std"), std, &expected["std"]);
        }
        ck.eq(id, "throw count", model.throws().len(), s["throws"].as_array().unwrap().len());

        let r = &s["result"];
        let Some(result) = model.calculator_result() else {
            ck.eq(id, "early_return", true, r["early_return"].as_bool().unwrap());
            continue;
        };
        ck.eq(id, "success", result.success(), r["success"].as_bool().unwrap());
        let best = result.best_prediction();
        check_prediction(&ck, id, "best", best, &player, &r["best"]);
        if (i64::from(best.chunk.x), i64::from(best.chunk.z))
            == (int(&r["best"]["chunk_x"]), int(&r["best"]["chunk_z"]))
        {
            let errors = best.angle_errors(model.throws());
            for (i, e) in r["best"]["angle_errors"].as_array().unwrap().iter().enumerate() {
                ck.close(id, &format!("best.angle_errors[{i}]"), errors[i], e);
            }
        }
        let expected_top = r["top"].as_array().unwrap();
        let top: Vec<_> = result.top_chunks().iter().map(|c| (c.x, c.z, c.weight)).collect();
        let n = top.len().min(expected_top.len());
        ck.chunk_list(id, "top", &top[..n], &Value::Array(expected_top[..n].to_vec()));
        let predictions = r["predictions"].as_array().unwrap();
        for (i, e) in predictions.iter().enumerate().take(result.top_predictions().len()) {
            check_prediction(&ck, id, &format!("predictions[{i}]"), &result.top_predictions()[i], &player, e);
        }
    }
    ck.report();
}

#[test]
fn verified_run_mode_replays_calculator_basic() {
    replay("calculator_basic.json");
}

#[test]
fn verified_run_mode_replays_calculator_corrections() {
    replay("calculator_corrections.json");
}

#[test]
fn verified_run_mode_replays_calculator_boat_manual() {
    replay("calculator_boat_manual.json");
}

#[test]
fn verified_run_mode_replays_calculator_divine() {
    replay("calculator_divine.json");
}

#[test]
fn verified_run_mode_replays_calculator_edge() {
    replay("calculator_edge.json");
}

#[test]
fn verified_run_mode_replays_blind() {
    let ck = Checker::new("blind.json");
    let root = load("blind.json");
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let preferences = Preferences {
            mc_version: from_value(&s["mc_version"]),
            use_adv_statistics: true,
            ..verified_preferences()
        };
        let mut model = ModelState::new(preferences);
        tempt_with_a_detected_tall_view(&mut model);
        let fossil = s["fossil_x"].as_i64().map(|x| Fossil::new(x as i32));
        let player = PlayerPosition {
            x_in_player_dimension: num(&s["nether_x"]),
            z_in_player_dimension: num(&s["nether_z"]),
            y_in_player_dimension: Some(64.0),
            horizontal_angle: 0.0,
            vertical_angle: Some(0.0),
            dimension: Dimension::Nether,
            correction_increments: 0,
        };
        model.execute_immediately(&[
            &oxeye_core::model::actions::common::SetFossilAction::new(fossil),
            &oxeye_core::model::actions::common::SetPlayerPositionAction::new(Some(player)),
        ]);
        let b = model.blind_result().expect("a blind result in the nether without throws");
        let e = &s["result"];
        ck.close(id, "x", b.x, &e["x"]);
        ck.close(id, "z", b.z, &e["z"]);
        ck.close(id, "highroll_probability", b.highroll_probability, &e["highroll_probability"]);
        ck.close(id, "highroll_threshold", b.highroll_threshold, &e["highroll_threshold"]);
        ck.close(id, "average_distance", b.average_distance, &e["average_distance"]);
        ck.close(id, "improve_direction", b.improve_direction, &e["improve_direction"]);
        ck.close(id, "improve_distance", b.improve_distance, &e["improve_distance"]);
        let (value, key) = b.evaluation_value_and_key();
        ck.close(id, "evaluation_value_f32", f64::from(value), &e["evaluation_value_f32"]);
        ck.eq(id, "evaluation_key", key, e["evaluation_key"].as_str().unwrap());
    }
    ck.report();
}
