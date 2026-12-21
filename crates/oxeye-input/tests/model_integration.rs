//! Ports of the model-related Java integration tests (`DataStateIntegrationTests`, `AllAdvancementsIntegrationTests`,
//! `BlindTests`, `BoatCalculatedTravelTests`, `CalculatedTravelTests`, `NextDirectionProviderIntegrationTests`,
//! `PreferencesIntegrationTests`, `ResultTypeProviderTests`, `ActiveInstanceInputHandlerTest`). The GUI adapter
//! assertions become assertions on the model state they displayed.

mod support;

use oxeye_core::blind::BlindEvaluation;
use oxeye_core::math;
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType as Structure;
use oxeye_core::model::datastate::boat::BoatState;
use oxeye_core::model::datastate::result_type::ResultType;
use oxeye_core::model::input::ActiveInstanceInputHandler;
use oxeye_core::model::input_data::{F3IData, Hotkey, MinecraftWorld};
use oxeye_core::model::ModelState;
use oxeye_core::position::{Dimension, OverworldRay};
use oxeye_core::preferences::Preferences;
use oxeye_core::version::McVersion;
use support::{player_position, player_position_in_nether, player_position_look_down, Harness};

fn assert_top_prediction(h: &Harness, chunk_x: i32, chunk_z: i32) {
    let prediction = h.model.top_prediction().expect("a successful triangulation");
    assert_eq!((prediction.chunk.x, prediction.chunk.z), (chunk_x, chunk_z));
    assert_eq!((prediction.x_in_nether(), prediction.z_in_nether()), (f64::from(2 * chunk_x), f64::from(2 * chunk_z)));
}

fn assert_structure(h: &Harness, structure: Structure, x: f64, z: f64) {
    let position = h.model.all_advancements_position(structure).unwrap_or_else(|| panic!("{structure:?} is missing"));
    assert_eq!((position.x, position.z), (x, z), "{structure:?}");
}

// ---- CalculatedTravelTests -------------------------------------------------------------------------------------

const TWO_EYE_CASES: [(&str, &str, i32, i32); 3] = [
    (
        "/execute in minecraft:overworld run tp @s 199.50 71.00 -63.50 60.23 -31.39",
        "/execute in minecraft:overworld run tp @s 196.49 69.00 -69.35 59.99 -31.52",
        -78,
        47,
    ),
    (
        "/execute in minecraft:overworld run tp @s 809.90 69.00 -2091.99 91.72 -31.27",
        "/execute in minecraft:overworld run tp @s 812.25 63.09 -2100.82 91.48 -31.60",
        -74,
        -135,
    ),
    (
        "/execute in minecraft:overworld run tp @s 4798.40 63.00 -307.89 174.14 -31.39",
        "/execute in minecraft:overworld run tp @s 4786.13 64.00 -309.25 174.56 -31.60",
        289,
        -121,
    ),
];

#[test]
fn two_eye_calculated_travel_eye_spies() {
    for (f3c1, f3c2, chunk_x, chunk_z) in TWO_EYE_CASES {
        let mut h = Harness::new().with_pro_settings();
        h.set_clipboard(f3c1);
        h.set_clipboard(f3c2);
        assert_top_prediction(&h, chunk_x, chunk_z);
    }
}

#[test]
fn two_eye_calculated_travel_fails_when_moving() {
    let cases = [
        (
            "/execute in minecraft:overworld run tp @s -14.76 65.00 46.01 193.84 -31.23",
            "/execute in minecraft:overworld run tp @s -24.67 64.00 43.06 194.73 -31.48",
        ),
        (
            "/execute in minecraft:overworld run tp @s 2006.33 67.00 3960.43 370.84 -31.19",
            "/execute in minecraft:overworld run tp @s 2016.72 68.00 3970.79 372.41 -31.60",
        ),
        (
            "/execute in minecraft:overworld run tp @s -1917.30 65.00 -6.70 12.77 -31.31",
            "/execute in minecraft:overworld run tp @s -1907.40 65.00 -3.65 14.67 -31.64",
        ),
    ];
    for (f3c1, f3c2) in cases {
        let mut h = Harness::new().with_pro_settings();
        h.set_clipboard(f3c1);
        h.set_clipboard(f3c2);
        assert_eq!(h.model.result_type(), ResultType::Failed, "{f3c1}");
        assert!(!h.model.calculator_result().unwrap().success());
    }
}

// ---- BoatCalculatedTravelTests ---------------------------------------------------------------------------------

fn boat_measurement(h: &mut Harness, boat_f3c: &str, ender_eye_f3c: &str, subpixel_corrections: i32) {
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::None);
    h.trigger_hotkey(Hotkey::Boat);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Measuring);
    h.set_clipboard(boat_f3c);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Valid);
    h.set_clipboard(ender_eye_f3c);
    h.input_subpixel_corrections(subpixel_corrections);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Valid);
}

#[test]
fn one_eye_boat_calculated_travel_eye_spies() {
    let cases = [
        (
            "/execute in minecraft:overworld run tp @s 1274.04 92.55 1064.56 -78.75 32.82",
            "/execute in minecraft:overworld run tp @s 1275.31 93.00 1064.81 -146.11 -32.13",
            7,
            133,
            -14,
        ),
        (
            "/execute in minecraft:overworld run tp @s -1380.20 80.00 1138.90 -143.16 28.53",
            "/execute in minecraft:overworld run tp @s -1376.84 80.00 1132.87 -60.46 -31.73",
            5,
            -43,
            95,
        ),
        (
            "/execute in minecraft:overworld run tp @s 3430.24 62.07 -4805.87 104.06 74.04",
            "/execute in minecraft:overworld run tp @s 3430.24 63.09 -4805.87 93.92 -31.81",
            23,
            111,
            -308,
        ),
    ];
    for (boat_f3c, ender_eye_f3c, corrections, chunk_x, chunk_z) in cases {
        let mut h = Harness::new().with_boat_settings();
        boat_measurement(&mut h, boat_f3c, ender_eye_f3c, corrections);
        assert_top_prediction(&h, chunk_x, chunk_z);

        let angle_error = h.model.calculator_result().unwrap().best_prediction().angle_error(&h.model.throws()[0]);
        let to_rad = std::f64::consts::PI / 180.0;
        let smallest_possible_correction =
            math::atan(2.0 * math::tan(15.0 * to_rad) / f64::from(h.preferences.resolution_height))
                / math::cos(-31.0 * to_rad)
                / to_rad;
        assert!(angle_error.abs() < smallest_possible_correction, "{angle_error}");
    }
}

/// The stronghold 16 blocks away must be predicted (https://www.twitch.tv/doogile/clip/ModernAmericanOcelotVoHiYo-m3fCvCpnO95utKaE).
#[test]
fn one_eye_boat_calculated_travel_eye_spies_doogile_position_imprecision() {
    let mut h = Harness::new().with_doogile_boat_settings();
    boat_measurement(
        &mut h,
        "/execute in minecraft:overworld run tp @s -1306.60 62.07 587.31 -2.67 74.04",
        "/execute in minecraft:overworld run tp @s -1306.60 62.07 587.31 -55.68 -31.81",
        0,
    );
    assert_top_prediction(&h, -81, 37);
}

// ---- AllAdvancementsIntegrationTests ---------------------------------------------------------------------------

const SPEEDRUN: [&str; 3] = [
    "/execute in minecraft:the_nether run tp @s 59.37 85.00 -2.89 -133.68 81.14",
    "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31",
    "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64",
];

fn do_any_percent_split(h: &mut Harness, stronghold_chunk: (i32, i32)) {
    h.enter_new_world();
    assert!(!h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::None);
    h.set_clipboard(SPEEDRUN[0]);
    assert!(!h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::Blind);
    h.set_clipboard(SPEEDRUN[1]);
    h.set_clipboard(SPEEDRUN[2]);
    assert!(!h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    assert_top_prediction(h, stronghold_chunk.0, stronghold_chunk.1);
}

fn assert_no_structures(h: &Harness, structures: &[Structure]) {
    for structure in structures {
        assert!(h.model.all_advancements_position(*structure).is_none(), "{structure:?}");
    }
}

#[test]
fn all_advancements_typical_speedrun() {
    let mut h = Harness::new().with_all_advancements_settings().with_pro_settings();
    do_any_percent_split(&mut h, (138, -25));

    h.enter_end();
    assert!(h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::AllAdvancements);
    assert_structure(&h, Structure::Stronghold, 138.0 * 16.0 + 4.0, -25.0 * 16.0 + 4.0);
    assert_no_structures(&h, &[Structure::Spawn, Structure::Outpost, Structure::Monument]);

    h.set_clipboard("/execute in minecraft:overworld run tp @s -214.50 71.00 185.50 0.00 0.00");
    assert_structure(&h, Structure::Spawn, -215.0, 185.0);
    h.set_clipboard("/execute in minecraft:overworld run tp @s 1567.77 101.81 2166.25 -343.40 11.85");
    assert_structure(&h, Structure::Outpost, 1538.0, 2265.0);
    h.set_clipboard("/execute in minecraft:overworld run tp @s 3357.69 55.29 3693.87 -48.99 50.06");
    assert_structure(&h, Structure::Monument, 3357.0, 3693.0);

    h.reset_calculator();
    assert_ne!(h.model.result_type(), ResultType::AllAdvancements);
    assert_no_structures(&h, &[Structure::Stronghold, Structure::Spawn, Structure::Outpost, Structure::Monument]);
}

#[test]
fn all_advancements_hotkeys_are_disabled_in_aa_mode() {
    let mut h = Harness::new().with_all_advancements_settings().with_pro_settings();
    do_any_percent_split(&mut h, (138, -25));
    h.enter_end();
    for step in [10, -10] {
        h.input_subpixel_corrections(step);
        assert_structure(&h, Structure::Stronghold, 138.0 * 16.0 + 4.0, -25.0 * 16.0 + 4.0);
    }
    h.input_standard_deviation_toggle();
    assert_structure(&h, Structure::Stronghold, 138.0 * 16.0 + 4.0, -25.0 * 16.0 + 4.0);
}

#[test]
fn all_advancements_speedrun_with_boat() {
    let mut h = Harness::new().with_boat_settings().with_all_advancements_settings().with_pro_settings();
    h.enter_new_world();
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::None);
    h.trigger_hotkey(Hotkey::Boat);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Measuring);
    h.set_clipboard("/execute in minecraft:overworld run tp @s -1306.60 62.07 587.31 -2.67 74.04");
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Valid);
    h.set_clipboard("/execute in minecraft:overworld run tp @s -1306.60 62.07 587.31 -55.68 -31.81");
    h.input_subpixel_corrections(0);

    assert!(!h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Valid);
    assert_top_prediction(&h, -81, 37);

    h.trigger_hotkey(Hotkey::Boat);
    h.enter_end();
    assert!(h.model.all_advancements_mode_enabled());
    assert_eq!(h.model.result_type(), ResultType::AllAdvancements);
    assert_structure(&h, Structure::Stronghold, -81.0 * 16.0 + 4.0, 37.0 * 16.0 + 4.0);
    assert_no_structures(&h, &[Structure::Spawn, Structure::Outpost, Structure::Monument]);

    h.set_clipboard("/execute in minecraft:overworld run tp @s -214.50 71.00 185.50 0.00 0.00");
    assert_structure(&h, Structure::Spawn, -215.0, 185.0);
    assert_eq!(h.model.boat_data_state().boat_state(), BoatState::Measuring);
}

// ---- BlindTests ------------------------------------------------------------------------------------------------

fn blind_test_base(f3c: &str, expected_probability_percent: f64, expected_evaluation: BlindEvaluation) {
    let mut h = Harness::new().with_pro_settings();
    h.set_clipboard(f3c);
    let blind = h.model.blind_result().expect("a blind result");
    assert_eq!(blind.evaluation, expected_evaluation, "{f3c}");
    assert!((blind.highroll_probability - expected_probability_percent / 100.0).abs() < 0.001, "{f3c}");
}

#[test]
fn blind_calculation_not_in_ring() {
    for (f3c, percent) in [
        ("/execute in minecraft:the_nether run tp @s -1.00 80.00 -19.50 0.04 0.08", 0.0),
        ("/execute in minecraft:the_nether run tp @s -3.50 81.50 95.33 1.37 47.75", 0.0),
        ("/execute in minecraft:the_nether run tp @s 10.03 81.50 -107.62 -300.56 35.95", 0.0),
        ("/execute in minecraft:the_nether run tp @s -116.91 81.50 -85.55 -389.51 29.71", 2.2),
        ("/execute in minecraft:the_nether run tp @s 358.32 80.00 -192.67 -157.99 39.66", 0.0),
    ] {
        blind_test_base(f3c, percent, BlindEvaluation::NotInRing);
    }
}

#[test]
fn blind_calculation_excellent() {
    for (f3c, percent) in [
        ("/execute in minecraft:the_nether run tp @s 155.00 73.00 157.60 -25.41 77.67", 10.2),
        ("/execute in minecraft:the_nether run tp @s -155.00 73.00 -155.00 -25.41 77.67", 10.1),
        ("/execute in minecraft:the_nether run tp @s 462.88 80.00 -398.47 -292.43 37.24", 7.5),
        ("/execute in minecraft:the_nether run tp @s -636.77 80.00 -27.55 -254.74 43.32", 7.4),
    ] {
        blind_test_base(f3c, percent, BlindEvaluation::Excellent);
    }
}

#[test]
fn blind_calculation_highroll_good() {
    blind_test_base(
        "/execute in minecraft:the_nether run tp @s 7.46 80.00 217.01 -197.69 37.85",
        10.1,
        BlindEvaluation::HighrollGood,
    );
}

#[test]
fn blind_calculation_bad() {
    for (f3c, percent) in [
        ("/execute in minecraft:the_nether run tp @s 21.65 80.00 170.19 -362.57 33.70", 5.5),
        ("/execute in minecraft:the_nether run tp @s -40.88 80.00 -155.30 -540.73 27.98", 4.4),
    ] {
        blind_test_base(f3c, percent, BlindEvaluation::Bad);
    }
}

#[test]
fn blind_with_divine_not_in_divine_sector() {
    let mut h = Harness::new().with_pro_settings();
    h.set_clipboard("/setblock 10 73 0 minecraft:bone_block[axis=y]");
    h.set_clipboard("/execute in minecraft:the_nether run tp @s 155.00 73.00 157.60 -25.41 77.67");
    let blind = h.model.blind_result().unwrap();
    assert_eq!(blind.evaluation, BlindEvaluation::Bad);
    assert!(blind.highroll_probability.abs() < 0.001);

    h.click_remove_fossil_button();
    let blind = h.model.blind_result().unwrap();
    assert_eq!(blind.evaluation, BlindEvaluation::Excellent);
    assert!((blind.highroll_probability - 0.102).abs() < 0.001);
}

#[test]
fn blind_with_divine_in_divine_sector() {
    let mut h = Harness::new().with_pro_settings();
    h.set_clipboard("/setblock 12 73 0 minecraft:bone_block[axis=y]");
    h.set_clipboard("/execute in minecraft:the_nether run tp @s 170.00 73.00 150.60 -25.41 77.67");
    let blind = h.model.blind_result().unwrap();
    assert_eq!(blind.evaluation, BlindEvaluation::Excellent);
    assert!((blind.highroll_probability - 0.498).abs() < 0.001);

    h.click_remove_fossil_button();
    let blind = h.model.blind_result().unwrap();
    assert_eq!(blind.evaluation, BlindEvaluation::Excellent);
    assert!((blind.highroll_probability - 0.102).abs() < 0.001);
}

// ---- DataStateIntegrationTests ---------------------------------------------------------------------------------

#[test]
fn data_components_only_send_one_event_on_reset() {
    let mut h = Harness::new().with_pro_settings().with_all_advancements_settings();
    h.input_f3i(F3IData { x: 4, y: 0, z: 0 });
    h.input_detailed_player_position(support::detailed(0.0, 80.0, 0.0, 12.0, -31.0, Dimension::Overworld));
    h.input_detailed_player_position(support::detailed(0.0, 80.0, 1000.0, 12.0, -31.0, Dimension::Nether));
    assert_eq!(h.model.result_type(), ResultType::Triangulation);

    h.reset_calculator();

    let events = h.model.last_events();
    assert!(events.calculator_result, "the calculator result is cleared exactly once");
    assert!(events.result_type);
    assert!(h.model.calculator_result().is_none());
    assert_eq!(h.model.result_type(), ResultType::None);
}

// ---- NextDirectionProviderIntegrationTests ---------------------------------------------------------------------

struct Random(u64);

impl Random {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn expected_certainty_on_next_throw_is_at_least_as_good_as_promised() {
    use oxeye_core::model::information::{InformationMessageKind, InformationMessageType};
    use oxeye_core::util::{get_phi, get_x, get_z};

    let mut chunk_random = Random(0x9e3779b97f4a7c15);
    let mut position_random = Random(0xd1b54a32d192ed03);
    let mut h = Harness::new().with_pro_settings();
    h.update_preferences(|p| p.information_direction_help_enabled = true);
    let (mut total_probability, mut samples) = (0.0, 0);
    for _ in 0..100 {
        h.reset_calculator();
        let ring = oxeye_core::stronghold::Ring::get(0);
        let phi = position_random.next_f64() * 2.0 * std::f64::consts::PI;
        let r = position_random.next_f64() * ring.outer_radius_post_snapping * 16.0;
        let first =
            player_position(get_x(r, phi), get_z(r, phi), position_random.next_f64() * 2.0 * std::f64::consts::PI);
        h.input_detailed_player_position(first);
        let Some(message) =
            h.model.information_messages().find(|m| m.message_type == InformationMessageType::NextThrowDirection)
        else {
            continue;
        };
        let InformationMessageKind::GoLeftOrRight { left_distance, .. } = message.kind else { unreachable!() };
        let sample = chunk_random.next_f64();
        let mut cumulative = 0.0;
        let chunks = h.model.calculator_result().unwrap().top_chunks();
        let Some(stronghold) = chunks.iter().find(|c| {
            cumulative += c.weight;
            cumulative > sample
        }) else {
            continue;
        };
        let left_angle = first.horizontal_angle / 180.0 * std::f64::consts::PI * 2.0 - 0.5 * std::f64::consts::PI;
        let x = first.x_in_player_dimension + get_x(f64::from(left_distance), left_angle);
        let z = first.z_in_player_dimension + get_z(f64::from(left_distance), left_angle);
        let angle = get_phi(f64::from(stronghold.eight_eight_x()) - x, f64::from(stronghold.eight_eight_z()) - z)
            / std::f64::consts::PI
            * 180.0;
        h.input_detailed_player_position(player_position(x, z, angle));
        let top = h.model.calculator_result().unwrap().top_chunks();
        total_probability += top[0].weight + if top[0].is_neighboring(&top[1]) { top[1].weight } else { 0.0 };
        samples += 1;
    }
    let average = total_probability / f64::from(samples);
    assert!(average > 0.95, "Average certainty after second throw did not exceed 95%: {average}");
}

// ---- PreferencesIntegrationTests -------------------------------------------------------------------------------

#[test]
fn crosshair_correction_integration() {
    for crosshair_correction in [0.1f32, -0.231, 1.0, -1.0, -0.001, 0.014] {
        let mut h = Harness::new();
        h.update_preferences(|p| p.crosshair_correction = f64::from(crosshair_correction));
        let mut horizontal_angle = crosshair_correction * 1522545.0 % 360.0;
        if horizontal_angle > 180.0 {
            horizontal_angle -= 360.0;
        }
        if horizontal_angle < -180.0 {
            horizontal_angle += 360.0;
        }
        h.set_clipboard(&format!("/execute in minecraft:overworld run tp @s 0 64 0 {horizontal_angle} -31"));
        let horizontal_angle = f64::from(horizontal_angle);
        let packet_rounding_corrected =
            horizontal_angle - 0.000824 * math::sin((horizontal_angle + 45.0) * std::f64::consts::PI / 180.0);
        let actual = h.model.throws()[0].horizontal_angle();
        assert!(
            (actual - (packet_rounding_corrected + f64::from(crosshair_correction))).abs() < 1e-4,
            "{crosshair_correction}"
        );
    }
}

// ---- ResultTypeProviderTests -----------------------------------------------------------------------------------

#[test]
fn result_type_updates_correctly() {
    let mut h = Harness::new();
    assert_eq!(h.model.result_type(), ResultType::None);

    h.input_f3i(F3IData { x: 1, y: 0, z: 0 });
    assert_eq!(h.model.result_type(), ResultType::Divine);
    assert_eq!(h.model.divine_result().unwrap().fossil.x, 1);

    h.input_detailed_player_position(player_position_in_nether(213.0, 142.0, -45.0));
    assert_eq!(h.model.result_type(), ResultType::Blind);
    assert_eq!(h.model.blind_result().unwrap().evaluation, BlindEvaluation::Excellent);
    let highroll_probability = h.model.blind_result().unwrap().highroll_probability;
    assert!(highroll_probability > 0.4);

    let distance = |h: &Harness| {
        let result = h.model.calculator_result().unwrap();
        assert!(result.success());
        result.best_prediction().structure_information(h.model.player_position().unwrap()).overworld_distance
    };
    h.input_detailed_player_position(player_position(2000.0, 1000.0, -45.0));
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    let distance_after_first_throw = distance(&h);

    h.input_detailed_player_position(player_position_look_down(2100.0, 1100.0, -45.0));
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    let distance_after_second_throw = distance(&h);
    assert!(distance_after_second_throw < distance_after_first_throw);

    h.input_detailed_player_position(player_position(2000.0, 1000.0, 45.0));
    assert_eq!(h.model.result_type(), ResultType::Failed);
    assert!(!h.model.calculator_result().unwrap().success());

    h.model.undo();
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    assert_eq!(distance(&h), distance_after_second_throw);

    h.model.undo();
    assert_eq!(h.model.result_type(), ResultType::Triangulation);
    assert_eq!(distance(&h), distance_after_first_throw);

    h.model.undo();
    assert_eq!(h.model.result_type(), ResultType::Blind);
    assert_eq!(h.model.blind_result().unwrap().evaluation, BlindEvaluation::Excellent);
    assert_eq!(h.model.blind_result().unwrap().highroll_probability, highroll_probability);

    h.model.undo();
    assert_eq!(h.model.result_type(), ResultType::Divine);
    assert_eq!(h.model.divine_result().unwrap().fossil.x, 1);

    h.model.undo();
    assert_eq!(h.model.result_type(), ResultType::None);
}

// ---- Detected game view -------------------------------------------------------------------------------------

#[test]
fn detected_game_view_is_kept_on_the_throw_across_undo_redo_and_later_changes() {
    use oxeye_core::endereye::DetectedGameView;
    let mut h = Harness::new();
    h.update_preferences(|p| {
        p.angle_adjustment_type = oxeye_core::preferences::AngleAdjustmentType::Tall;
        p.resolution_height = 4000.0;
    });
    h.model.set_detected_game_view(DetectedGameView { height: Some(16384.0), fov: Some(30.0) });
    h.input_detailed_player_position(player_position(2000.0, 1000.0, 45.0));
    // The window is resized back and the detection changes after the measurement.
    h.model.set_detected_game_view(DetectedGameView { height: Some(1080.0), fov: Some(70.0) });
    h.trigger_hotkey(Hotkey::Increment);

    let throw = h.model.throws()[0];
    assert_eq!((throw.detected_height, throw.detected_fov), (Some(16384.0), Some(30.0)));
    let to_rad = std::f64::consts::PI / 180.0;
    let step = math::atan(2.0 * math::tan(15.0 * to_rad) / 16384.0) / math::cos(throw.vertical_angle * to_rad) / to_rad;
    assert_eq!(throw.correction, step);

    h.model.undo();
    assert_eq!(h.model.throws()[0].correction, 0.0);
    assert_eq!(h.model.throws()[0].detected_height, Some(16384.0));
    h.model.redo();
    assert_eq!(h.model.throws()[0].correction, step);
    assert_eq!(h.model.throws()[0].detected_fov, Some(30.0));

    // Without auto-detection the manual values win and nothing is recorded.
    h.update_preferences(|p| p.auto_detect_game_view = false);
    h.input_detailed_player_position(player_position(2100.0, 1000.0, 50.0));
    assert_eq!(h.model.throws()[1].detected_height, None);
}

// ---- ActiveInstanceInputHandlerTest ----------------------------------------------------------------------------

fn world(name: &str) -> MinecraftWorld {
    MinecraftWorld {
        instance_name: "instance 1".into(),
        name: name.into(),
        mc_version: Some(McVersion::Pre119),
        has_entered_end: false,
    }
}

/// A model that is not reset (it has a throw), with auto reset on instance change set as given.
fn model_with_throw(auto_reset: bool, all_advancements_mode: bool) -> ModelState {
    let preferences = Preferences {
        auto_reset_when_changing_instance: auto_reset,
        all_advancements: all_advancements_mode,
        ..Preferences::default()
    };
    let mut h = Harness::new();
    h.update_preferences(|p| *p = preferences);
    h.set_clipboard("/execute in minecraft:overworld run tp @s 100.00 70.00 100.00 30.00 -31.00");
    if all_advancements_mode {
        h.enter_end();
    }
    h.model
}

#[test]
fn changing_minecraft_world_executes_reset_action() {
    for preference_enabled in [true, false] {
        let mut model = model_with_throw(preference_enabled, false);
        let mut handler = ActiveInstanceInputHandler::new(Some(world("world 1")));
        handler.on_new_active_world(&mut model, Some(world("world 2")));
        assert_eq!(model.throws().is_empty(), preference_enabled);
    }
}

#[test]
fn changing_minecraft_world_from_none_does_not_reset() {
    for preference_enabled in [true, false] {
        let mut model = model_with_throw(preference_enabled, false);
        let mut handler = ActiveInstanceInputHandler::new(None);
        handler.on_new_active_world(&mut model, Some(world("world 1")));
        assert!(!model.throws().is_empty());
    }
}

#[test]
fn changing_minecraft_world_in_aa_mode_does_not_reset() {
    for aa_mode in [true, false] {
        let mut model = model_with_throw(true, aa_mode);
        assert_eq!(model.all_advancements_mode_enabled(), aa_mode);
        let mut handler = ActiveInstanceInputHandler::new(Some(world("world 1")));
        handler.on_new_active_world(&mut model, Some(world("world 2")));
        assert_eq!(model.throws().is_empty(), !aa_mode);
    }
}

/// Upstream #198: this clipboard registers a manual throw at the coordinates 10000000, which made the Java
/// calculator consider an enormous number of chunks and crash.
#[test]
fn absurd_manual_input_neither_hangs_nor_panics() {
    use oxeye_core::preferences::StrongholdModelType;
    for model in [StrongholdModelType::Classic, StrongholdModelType::Robust] {
        let mut h = Harness::new();
        h.update_preferences(|p| p.stronghold_model = model);
        let started = std::time::Instant::now();
        h.set_clipboard("10000000 10000000 10000000 10000000");
        assert_eq!(h.model.throws().len(), 1);
        let result = h.model.calculator_result();
        assert!(result.is_none_or(|r| !r.success() || r.best_prediction().chunk.weight < 0.01));
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "{model:?} took {:?}", started.elapsed());
    }
}

fn three_throws() -> Harness {
    let mut h = Harness::new();
    for (x, angle) in [(1000.0, -100.0), (1100.0, -101.0), (1200.0, -102.0)] {
        h.input_detailed_player_position(player_position(x, 1000.0, angle));
    }
    assert_eq!(h.model.throws().len(), 3);
    h
}

#[test]
fn keep_only_most_recent_throw_is_one_undo_step_and_respects_the_lock() {
    let mut h = three_throws();
    let last = h.model.throws()[2];
    h.trigger_hotkey(Hotkey::KeepOnlyMostRecentThrow);
    assert_eq!(h.model.throws(), &[last]);
    h.trigger_hotkey(Hotkey::KeepOnlyMostRecentThrow);
    assert_eq!(h.model.throws().len(), 1);
    h.model.undo();
    assert_eq!(h.model.throws().len(), 3);

    h.trigger_hotkey(Hotkey::Lock);
    h.trigger_hotkey(Hotkey::KeepOnlyMostRecentThrow);
    assert_eq!(h.model.throws().len(), 3);
}

#[test]
fn adjusting_by_n_steps_works_for_every_adjustment_type() {
    use oxeye_core::model::actions::endereye::tall_step_degrees;
    use oxeye_core::preferences::AngleAdjustmentType;
    let cases = [
        (AngleAdjustmentType::Subpixel, 0.01),
        (AngleAdjustmentType::Custom, 0.02),
        (AngleAdjustmentType::Tall, tall_step_degrees(30.0, 16384.0, -31.0)),
    ];
    for (adjustment, step) in cases {
        let mut h = three_throws();
        h.update_preferences(|p| {
            p.angle_adjustment_type = adjustment;
            p.custom_adjustment = 0.02;
            p.adjustment_multiple = 4;
        });
        let before = h.model.throws()[2];
        h.trigger_hotkey(Hotkey::IncrementByN);
        let after = h.model.throws()[2];
        assert_eq!(after.correction_increments, 4, "{adjustment:?}");
        assert!((after.correction - before.correction - 4.0 * step).abs() < 1e-12, "{adjustment:?}");
        h.trigger_hotkey(Hotkey::DecrementByN);
        h.trigger_hotkey(Hotkey::DecrementByN);
        assert_eq!(h.model.throws()[2].correction_increments, -4);
        h.model.undo();
        assert_eq!(h.model.throws()[2].correction_increments, 0);
    }
}

#[test]
fn half_steps_need_the_preference_and_use_the_tall_step_of_the_throw() {
    use oxeye_core::model::actions::endereye::tall_step_degrees;
    use oxeye_core::preferences::AngleAdjustmentType;
    let mut h = three_throws();
    h.update_preferences(|p| p.angle_adjustment_type = AngleAdjustmentType::Tall);
    h.trigger_hotkey(Hotkey::HalfIncrement);
    assert_eq!(h.model.throws()[2].correction_half_steps, 0);

    h.update_preferences(|p| p.half_step_hotkeys = true);
    h.trigger_hotkey(Hotkey::Increment);
    h.trigger_hotkey(Hotkey::HalfIncrement);
    let throw = h.model.throws()[2];
    assert_eq!((throw.correction_increments, throw.correction_half_steps), (1, 1));
    assert_eq!(throw.correction_steps(), 1.5);
    assert!((throw.correction - 1.5 * tall_step_degrees(30.0, 16384.0, -31.0)).abs() < 1e-12);
    h.trigger_hotkey(Hotkey::HalfDecrement);
    h.trigger_hotkey(Hotkey::HalfDecrement);
    assert_eq!(h.model.throws()[2].correction_steps(), 0.5);
}
