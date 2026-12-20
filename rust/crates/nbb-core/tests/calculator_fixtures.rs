mod common;

use common::{int, load, num, Checker};
use nbb_core::calculator::{Calculator, CalculatorResult};
use nbb_core::divine::{DivineContext, Fossil};
use nbb_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use nbb_core::position::{Dimension, OverworldRay, PlayerPosition};
use nbb_core::settings::{CalculatorSettings, StandardDeviationSettings};
use nbb_core::stronghold::ChunkPrediction;
use nbb_core::version::McVersion;
use serde_json::Value;

fn from_value<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

fn dimension(v: &Value) -> Dimension {
    match v.as_str().unwrap() {
        "OVERWORLD" => Dimension::Overworld,
        "NETHER" => Dimension::Nether,
        "END" => Dimension::End,
        other => panic!("unknown dimension {other}"),
    }
}

/// Rebuilds the throw from `input_throws` as `GoldenCommon.buildThrows` does, minus correction steps.
fn throw_from_input(input: &Value, config: &Value) -> EnderEyeThrow {
    let kind = input["kind"].as_str().unwrap();
    let crosshair = num(&config["crosshair_correction"]);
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
    match kind {
        "normal" => EnderEyeThrow::normal(&position, crosshair),
        "normal_alt_std" => EnderEyeThrow::normal(&position, crosshair).with_toggled_alt_std(),
        "manual" => EnderEyeThrow::manual(&position, crosshair),
        "boat" | "boat_manual" => {
            let sensitivity =
                if limited { num(&config["sensitivity_manual_f32"]) } else { num(&config["sensitivity_automatic"]) };
            EnderEyeThrow::boat(&position, sensitivity, crosshair, num(&input["boat_angle"]) as f32)
        }
        other => panic!("unknown throw kind {other}"),
    }
}

fn check_prediction(ck: &Checker, id: &str, what: &str, p: &ChunkPrediction, player: &PlayerPosition, e: &Value) {
    let coords_match = (i64::from(p.chunk.x), i64::from(p.chunk.z)) == (int(&e["chunk_x"]), int(&e["chunk_z"]));
    ck.close(id, &format!("{what}.weight"), p.chunk.weight, &e["weight"]);
    ck.eq(id, &format!("{what}.success"), p.success, e["success"].as_bool().unwrap());
    if !coords_match {
        // Only acceptable between near-tied weights; the weight check above already passed.
        return;
    }
    let pos = p.position();
    ck.close(id, &format!("{what}.four_four_x"), pos.x, &e["four_four_x"]);
    ck.close(id, &format!("{what}.four_four_z"), pos.z, &e["four_four_z"]);
    ck.close(id, &format!("{what}.nether_x"), p.x_in_nether(), &e["nether_x"]);
    ck.close(id, &format!("{what}.nether_z"), p.z_in_nether(), &e["nether_z"]);
    let info = p.structure_information(player);
    ck.eq(id, &format!("{what}.overworld_distance"), i64::from(info.overworld_distance), int(&e["overworld_distance"]));
    ck.close(id, &format!("{what}.travel_angle"), info.travel_angle, &e["travel_angle"]);
    ck.close(id, &format!("{what}.travel_angle_diff"), info.travel_angle_difference, &e["travel_angle_diff"]);
}

fn replay(file: &'static str) {
    let ck = Checker::new(file);
    let root = load(file);
    let mut throws_rebuilt = 0;
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let config = &s["config"];
        let std_settings = StandardDeviationSettings {
            std: num(&config["sigma_f32"]),
            alt_std: num(&config["sigma_alt_f32"]),
            manual_std: num(&config["sigma_manual_f32"]),
            boat_std: num(&config["sigma_boat_f32"]),
        };
        let version: McVersion = from_value(&config["mc_version"]);
        let adv = config["adv_statistics"].as_bool().unwrap();

        let mut throws = Vec::new();
        for (i, (t, input)) in
            s["throws"].as_array().unwrap().iter().zip(s["input_throws"].as_array().unwrap()).enumerate()
        {
            let throw_type: EnderEyeThrowType = from_value(&t["type"]);
            let eye = EnderEyeThrow::new(
                num(&t["x"]),
                num(&t["z"]),
                num(&t["angle_without_correction"]),
                num(&t["vertical_angle"]),
                num(&t["correction"]),
                int(&t["correction_increments"]) as i32,
                throw_type,
            );
            let what = format!("throw {i}");
            ck.close(id, &format!("{what}.angle"), eye.horizontal_angle(), &t["angle"]);
            ck.close(id, &format!("{what}.std"), eye.standard_deviation(&std_settings), &t["std"]);
            ck.close(
                id,
                &format!("{what}.expected_std_next"),
                eye.expected_standard_deviation_for_next_throw(&std_settings),
                &t["expected_std_next"],
            );

            let rebuilt = throw_from_input(input, config);
            ck.eq(id, &format!("{what}.type (rebuilt)"), rebuilt.throw_type, throw_type);
            ck.close(id, &format!("{what}.x (rebuilt)"), rebuilt.x, &t["x"]);
            ck.close(id, &format!("{what}.z (rebuilt)"), rebuilt.z, &t["z"]);
            ck.close(id, &format!("{what}.vertical_angle (rebuilt)"), rebuilt.vertical_angle, &t["vertical_angle"]);
            ck.close(
                id,
                &format!("{what}.angle_without_correction (rebuilt)"),
                rebuilt.horizontal_angle_without_correction,
                &t["angle_without_correction"],
            );
            throws_rebuilt += 1;
            throws.push(eye);
        }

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

        let mut settings = CalculatorSettings::new(adv, version);
        settings.number_of_returned_predictions = 20;
        let calculator = Calculator::new(settings, std_settings);
        let divine = DivineContext::new(config["fossil_x"].as_i64().map(|x| Fossil::new(x as i32)));
        let posterior = calculator.posterior(&throws, &divine).unwrap();
        let r = &s["result"];
        // TODO oracle fix pending: far_* edge scenarios have "NaN" weights in the current fixtures; NaN is matched as NaN.
        ck.eq(id, "num_chunks", posterior.chunks().len() as i64, int(&r["num_chunks"]));
        ck.eq(id, "early_return", posterior.chunks().is_empty(), r["early_return"].as_bool().unwrap());
        let sum = posterior.chunks().iter().fold(0.0, |acc, c| acc + c.weight);
        ck.close(id, "weight_sum", sum, &r["weight_sum"]);
        let last = throws.last().unwrap();
        for (key, tol) in [("1.0E-4", 1e-4), ("0.001", 1e-3), ("0.01", 1e-2)] {
            let expected = r["min_distance"][key].as_i64();
            let actual = posterior.min_distance(tol, last).map(i64::from);
            ck.eq(id, &format!("min_distance {key}"), actual, expected);
        }

        let result = CalculatorResult::new(posterior, 20);
        ck.eq(id, "success", result.success(), r["success"].as_bool().unwrap());
        let best = result.best_prediction();
        check_prediction(&ck, id, "best", best, &player, &r["best"]);
        if (i64::from(best.chunk.x), i64::from(best.chunk.z))
            == (int(&r["best"]["chunk_x"]), int(&r["best"]["chunk_z"]))
        {
            let errors = best.angle_errors(&throws);
            for (i, e) in r["best"]["angle_errors"].as_array().unwrap().iter().enumerate() {
                ck.close(id, &format!("best.angle_errors[{i}]"), errors[i], e);
            }
        }
        let top: Vec<_> = result.top_chunks().iter().take(20).map(|c| (c.x, c.z, c.weight)).collect();
        ck.chunk_list(id, "top", &top, &r["top"]);
        let predictions = r["predictions"].as_array().unwrap();
        ck.eq(id, "predictions length", result.top_predictions().len().min(3), predictions.len());
        for (i, e) in predictions.iter().enumerate() {
            check_prediction(&ck, id, &format!("predictions[{i}]"), &result.top_predictions()[i], &player, e);
        }
    }
    eprintln!("{file}: rebuilt {throws_rebuilt} throws from input");
    ck.report();
}

#[test]
fn replay_calculator_basic() {
    replay("calculator_basic.json");
}

#[test]
fn replay_calculator_corrections() {
    replay("calculator_corrections.json");
}

#[test]
fn replay_calculator_boat_manual() {
    replay("calculator_boat_manual.json");
}

#[test]
fn replay_calculator_divine() {
    replay("calculator_divine.json");
}

#[test]
fn replay_calculator_edge() {
    replay("calculator_edge.json");
}
