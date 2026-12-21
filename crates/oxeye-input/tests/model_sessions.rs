//! Replays the scripted sessions of the Java oracle (clipboard strings, hotkeys, buttons, world changes)
//! through the clipboard parser and `oxeye_core::model`, comparing a state snapshot after each recorded step.

#[path = "../../oxeye-core/tests/common/mod.rs"]
mod common;
mod support;

use support::Harness;

use common::{int, load, Checker};
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType;
use oxeye_core::model::input_data::Hotkey;
use oxeye_core::model::ModelState;
use oxeye_core::position::{Dimension, OverworldPosition};
use oxeye_core::preferences::{AllAdvancementsToggleType, AngleAdjustmentType};
use oxeye_core::version::McVersion;
use serde_json::Value;

/// The session of `SessionFixtures`: a new world is entered and all information messages enabled. `verified` runs it
/// in verified-run mode with the oxeye-only options it switches off turned on and a tall window detected, which must
/// not change any result.
fn new_session(verified: bool) -> Harness {
    let mut harness = Harness::new();
    if verified {
        harness.update_preferences(|p| {
            p.verified_run_mode = true;
            p.stronghold_model = oxeye_core::preferences::StrongholdModelType::Robust;
            p.auto_detect_game_view = true;
            p.game_fov = 70.0;
            p.sigma_by_view = true;
            p.sigma_zoomed = 0.5;
        });
        harness
            .model
            .set_detected_game_view(oxeye_core::endereye::DetectedGameView { height: Some(8000.0), fov: Some(70.0) });
        harness.model.set_display_height(Some(1080.0));
    }
    harness.enter_new_world();
    harness.update_preferences(|p| {
        p.information_mismeasure_enabled = true;
        p.information_direction_help_enabled = true;
        p.information_combined_certainty_enabled = true;
        p.information_portal_linking_enabled = true;
    });
    harness
}

fn set_preference(session: &mut Harness, name: &str, value: &Value) {
    let f = || value.as_f64().unwrap();
    let b = || value.as_bool().unwrap();
    let s = || value.as_str().unwrap().to_owned();
    session.update_preferences(|p| match name {
        "sigma" => p.sigma = f() as f32,
        "sigma_alt" => p.sigma_alt = f() as f32,
        "sigma_manual" => p.sigma_manual = f() as f32,
        "sigma_boat" => p.sigma_boat = f() as f32,
        "sensitivity" => p.sensitivity_automatic = f(),
        "sensitivity_manual" => p.sensitivity_manual = f() as f32,
        "crosshair_correction" => p.crosshair_correction = f(),
        "resolution_height" => p.resolution_height = f() as f32,
        "boat_error" => p.boat_error_limit = f() as f32,
        "use_alt_std" => p.use_alt_std = b(),
        "use_precise_angle" => p.use_precise_angle = b(),
        "use_adv_statistics" => p.use_adv_statistics = b(),
        "all_advancements" => p.all_advancements = b(),
        "one_dot_twenty_plus_aa" => p.one_dot_twenty_plus_aa = b(),
        "mc_version" => {
            p.mc_version = if s() == "POST_119" { McVersion::Post119 } else { McVersion::Pre119 };
        }
        "angle_adjustment_type" => {
            p.angle_adjustment_type = match s().as_str() {
                "TALL" => AngleAdjustmentType::Tall,
                "CUSTOM" => AngleAdjustmentType::Custom,
                _ => AngleAdjustmentType::Subpixel,
            }
        }
        "aa_toggle_type" => {
            p.all_advancements_toggle_type =
                if s() == "Hotkey" { AllAdvancementsToggleType::Hotkey } else { AllAdvancementsToggleType::Automatic }
        }
        other => panic!("unknown preference {other}"),
    });
}

fn run_op(session: &mut Harness, op: &Value) {
    match op["op"].as_str().unwrap() {
        "clipboard" => session.set_clipboard(op["text"].as_str().unwrap()),
        "increment" => session.trigger_hotkey(Hotkey::Increment),
        "decrement" => session.trigger_hotkey(Hotkey::Decrement),
        "alt_std" => session.trigger_hotkey(Hotkey::AltStd),
        "reset" => session.trigger_hotkey(Hotkey::Reset),
        "undo" => session.trigger_hotkey(Hotkey::Undo),
        "redo" => session.trigger_hotkey(Hotkey::Redo),
        "lock" => session.trigger_hotkey(Hotkey::Lock),
        "boat" => session.trigger_hotkey(Hotkey::Boat),
        "mod360" => session.trigger_hotkey(Hotkey::Mod360),
        "toggle_aa" => session.trigger_hotkey(Hotkey::ToggleAllAdvancementsMode),
        "enter_end" => session.enter_end(),
        "reset_button" => session.reset_calculator(),
        other => panic!("unknown op {other}"),
    }
}

fn check_snapshot(ck: &Checker, id: &str, step: usize, model: &ModelState, expected: &Value) {
    let at = |what: &str| format!("step {step} {what}");
    let result_type = serde_json::to_value(model.result_type()).unwrap();
    ck.eq(id, &at("result_type"), &result_type, &expected["result_type"]);
    ck.eq(id, &at("locked"), model.locked(), expected["locked"].as_bool().unwrap());

    let std = model.environment_state().standard_deviation_settings;
    let throws = expected["throws"].as_array().unwrap();
    ck.eq(id, &at("throw count"), model.throws().len(), throws.len());
    for (i, (t, e)) in model.throws().iter().zip(throws).enumerate() {
        let w = |f: &str| at(&format!("throws[{i}].{f}"));
        let t_type = serde_json::to_value(t.throw_type).unwrap();
        ck.eq(id, &w("type"), &t_type, &e["type"]);
        ck.close(id, &w("x"), t.x, &e["x"]);
        ck.close(id, &w("z"), t.z, &e["z"]);
        ck.close(
            id,
            &w("angle_without_correction"),
            t.horizontal_angle_without_correction,
            &e["angle_without_correction"],
        );
        ck.close(id, &w("correction"), t.correction, &e["correction"]);
        ck.eq(id, &w("correction_increments"), i64::from(t.correction_increments), int(&e["correction_increments"]));
        ck.close(id, &w("angle"), oxeye_core::position::OverworldRay::horizontal_angle(t), &e["angle"]);
        ck.close(id, &w("vertical_angle"), t.vertical_angle, &e["vertical_angle"]);
        ck.close(id, &w("std"), t.standard_deviation(&std), &e["std"]);
        ck.close(
            id,
            &w("expected_std_next"),
            t.expected_standard_deviation_for_next_throw(&std),
            &e["expected_std_next"],
        );
    }

    let player = model.player_position();
    match (&expected["player"], player) {
        (Value::Null, None) => {}
        (e, Some(p)) => {
            ck.close(id, &at("player.x_player_dim"), p.x_in_player_dimension, &e["x_player_dim"]);
            ck.close(id, &at("player.z_player_dim"), p.z_in_player_dimension, &e["z_player_dim"]);
            ck.close(id, &at("player.x_overworld"), p.x_in_overworld(), &e["x_overworld"]);
            ck.close(id, &at("player.z_overworld"), p.z_in_overworld(), &e["z_overworld"]);
            ck.close(id, &at("player.yaw"), p.horizontal_angle, &e["yaw"]);
            let dimension = match p.dimension {
                Dimension::Overworld => "OVERWORLD",
                Dimension::Nether => "NETHER",
                Dimension::End => "END",
            };
            ck.eq(id, &at("player.dimension"), dimension, e["dimension"].as_str().unwrap());
            ck.eq(id, &at("player has y"), p.y_in_player_dimension.is_some(), e.get("y").is_some());
            if let (Some(y), Some(ey)) = (p.y_in_player_dimension, e.get("y")) {
                ck.close(id, &at("player.y"), y, ey);
                ck.close(id, &at("player.pitch"), p.vertical_angle.unwrap(), &e["pitch"]);
            }
        }
        (e, None) => panic!("{id}: {}: expected player {e}, got none", at("player")),
    }

    match (&expected["calculator"], model.calculator_result()) {
        (Value::Null, None) => {}
        (e, Some(result)) => {
            ck.eq(id, &at("calculator.success"), result.success(), e["success"].as_bool().unwrap());
            let best = result.best_prediction();
            let eb = &e["best"];
            ck.eq(
                id,
                &at("best chunk"),
                (best.chunk.x, best.chunk.z),
                (int(&eb["chunk_x"]) as i32, int(&eb["chunk_z"]) as i32),
            );
            ck.close(id, &at("best.weight"), best.chunk.weight, &eb["weight"]);
            ck.eq(id, &at("best.success"), best.success, eb["success"].as_bool().unwrap());
            let position = best.position();
            ck.close(id, &at("best.four_four_x"), position.x, &eb["four_four_x"]);
            ck.close(id, &at("best.four_four_z"), position.z, &eb["four_four_z"]);
            ck.close(id, &at("best.nether_x"), best.x_in_nether(), &eb["nether_x"]);
            ck.close(id, &at("best.nether_z"), best.z_in_nether(), &eb["nether_z"]);
            let info = best.structure_information(player.expect("a result needs a player position"));
            ck.eq(
                id,
                &at("best.overworld_distance"),
                i64::from(info.overworld_distance),
                int(&eb["overworld_distance"]),
            );
            ck.close(id, &at("best.travel_angle"), info.travel_angle, &eb["travel_angle"]);
            ck.close(id, &at("best.travel_angle_diff"), info.travel_angle_difference, &eb["travel_angle_diff"]);
            let errors = best.angle_errors(model.throws());
            let expected_errors = eb["angle_errors"].as_array().unwrap();
            ck.eq(id, &at("angle_errors length"), errors.len(), expected_errors.len());
            for (i, (a, e)) in errors.iter().zip(expected_errors).enumerate() {
                ck.close(id, &at(&format!("angle_errors[{i}]")), *a, e);
            }
            let top: Vec<(i32, i32, f64)> = result.top_chunks().iter().take(5).map(|c| (c.x, c.z, c.weight)).collect();
            ck.chunk_list(id, &at("calculator.top"), &top, &e["top"]);
        }
        (e, None) => panic!("{id}: {}: expected calculator {e}, got none", at("calculator")),
    }

    let boat = model.boat_data_state();
    let eb = &expected["boat"];
    ck.eq(id, &at("boat.state"), &serde_json::to_value(boat.boat_state()).unwrap(), &eb["state"]);
    match (boat.boat_angle(), &eb["angle"]) {
        (None, Value::Null) => {}
        (Some(a), e) => ck.close(id, &at("boat.angle"), f64::from(a), e),
        (None, e) => panic!("{id}: {}: expected boat angle {e}", at("boat.angle")),
    }
    ck.eq(id, &at("boat.entering"), boat.entering_boat(), eb["entering"].as_bool().unwrap());
    ck.eq(id, &at("boat.reducing_mod360"), boat.reducing_modulo_360(), eb["reducing_mod360"].as_bool().unwrap());

    match (&expected["blind"], model.blind_result()) {
        (Value::Null, None) => {}
        (e, Some(b)) => {
            ck.close(id, &at("blind.x"), b.x, &e["x"]);
            ck.close(id, &at("blind.z"), b.z, &e["z"]);
            ck.close(id, &at("blind.highroll_probability"), b.highroll_probability, &e["highroll_probability"]);
            ck.close(id, &at("blind.average_distance"), b.average_distance, &e["average_distance"]);
            ck.close(id, &at("blind.improve_direction"), b.improve_direction, &e["improve_direction"]);
            ck.close(id, &at("blind.improve_distance"), b.improve_distance, &e["improve_distance"]);
            ck.close(id, &at("blind.opt_highroll_prob"), b.opt_highroll_prob, &e["opt_highroll_prob"]);
            ck.eq(id, &at("blind.evaluation"), &serde_json::to_value(b.evaluation).unwrap(), &e["evaluation"]);
        }
        (e, None) => panic!("{id}: {}: expected blind {e}, got none", at("blind")),
    }

    match (&expected["divine"], model.divine_result()) {
        (Value::Null, None) => {}
        (e, Some(d)) => {
            ck.eq(id, &at("divine.fossil_x"), i64::from(d.fossil.x), int(&e["fossil_x"]));
            for (name, coords) in [("safe", &d.safe), ("highroll", &d.highroll)] {
                let expected_coords = e[name].as_array().unwrap();
                ck.eq(id, &at(&format!("divine.{name} length")), coords.len(), expected_coords.len());
                for (c, e) in coords.iter().zip(expected_coords) {
                    ck.eq(
                        id,
                        &at(&format!("divine.{name}")),
                        (i64::from(c.x), i64::from(c.z)),
                        (int(&e[0]), int(&e[1])),
                    );
                }
            }
        }
        (e, None) => panic!("{id}: {}: expected divine {e}, got none", at("divine")),
    }

    let aa = &expected["all_advancements"];
    ck.eq(id, &at("aa.mode_enabled"), model.all_advancements_mode_enabled(), aa["mode_enabled"].as_bool().unwrap());
    ck.eq(id, &at("aa.has_entered_end"), model.has_entered_end(), aa["has_entered_end"].as_bool().unwrap());
    for structure_type in AllAdvancementsStructureType::ALL {
        let e = &aa["structures"][structure_type.name()];
        let what = |f: &str| at(&format!("aa.{}.{f}", structure_type.name()));
        match (e, model.all_advancements_position(structure_type)) {
            (Value::Null, None) => {}
            (e, Some(position)) => {
                ck.close(id, &what("x"), position.x, &e["x"]);
                ck.close(id, &what("z"), position.z, &e["z"]);
                let info = model.all_advancements_structure_information(structure_type).unwrap();
                ck.eq(
                    id,
                    &what("overworld_distance"),
                    i64::from(info.overworld_distance),
                    int(&e["overworld_distance"]),
                );
                ck.close(id, &what("travel_angle"), info.travel_angle, &e["travel_angle"]);
                ck.close(id, &what("travel_angle_diff"), info.travel_angle_difference, &e["travel_angle_diff"]);
            }
            (e, None) => panic!("{id}: {}: expected {e}, got none", what("position")),
        }
    }

    let messages = expected["messages"].as_array().unwrap();
    let actual: Vec<_> = model.information_messages().collect();
    ck.eq(
        id,
        &at("messages"),
        &actual.iter().map(|m| serde_json::to_value(m.message_type).unwrap()).collect::<Vec<_>>(),
        &messages.iter().map(|m| m["type"].clone()).collect::<Vec<_>>(),
    );
    for (m, e) in actual.iter().zip(messages) {
        ck.eq(id, &at("message severity"), &serde_json::to_value(m.severity).unwrap(), &e["severity"]);
        ck.eq(id, &at("message text"), m.message(), e["message"].as_str().unwrap().to_owned());
    }
}

fn replay(file: &'static str) {
    replay_in(file, false);
}

fn replay_in(file: &'static str, verified: bool) {
    let ck = Checker::new(file);
    let root = load(file);
    let scenarios = root["scenarios"].as_array().unwrap();
    for scenario in scenarios {
        let id = scenario["id"].as_str().unwrap();
        let mut session = new_session(verified);
        let snapshots = scenario["snapshots"].as_array().unwrap();
        let mut step = 0;
        for op in scenario["ops"].as_array().unwrap() {
            if op["op"] == "set" {
                set_preference(&mut session, op["name"].as_str().unwrap(), &op["value"]);
                continue;
            }
            run_op(&mut session, op);
            if !snapshots[step].is_null() {
                check_snapshot(&ck, id, step, &session.model, &snapshots[step]);
            }
            step += 1;
        }
        assert_eq!(step, snapshots.len(), "{file}: {id}: snapshots are aligned to non-set ops");
    }
    ck.report();
}

#[test]
fn replay_information() {
    replay("information.json");
}

#[test]
fn replay_pipeline() {
    replay("pipeline.json");
}

#[test]
fn replay_all_advancements() {
    replay("all_advancements.json");
}

#[test]
fn verified_run_mode_replays_information() {
    replay_in("information.json", true);
}

#[test]
fn verified_run_mode_replays_pipeline() {
    replay_in("pipeline.json", true);
}

#[test]
fn verified_run_mode_replays_all_advancements() {
    replay_in("all_advancements.json", true);
}
