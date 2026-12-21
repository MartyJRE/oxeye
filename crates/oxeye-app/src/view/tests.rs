use oxeye_core::model::input::on_clipboard_input;
use oxeye_core::model::input_data::Hotkey;
use oxeye_core::model::ModelState;
use oxeye_core::preferences::{AngleAdjustmentDisplayType, MainViewType, Preferences, StrongholdModelType};
use oxeye_input::parse_clipboard;
use oxeye_services::i18n::I18n;
use oxeye_services::overlay::{Correction, MainContent, ThrowKind};
use oxeye_services::theme::ThemeRegistry;

use super::*;

const THROW_1: &str = "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31";
const THROW_2: &str = "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64";

fn model_with(preferences: Preferences, inputs: &[&str]) -> ModelState {
    let mut model = ModelState::new(preferences);
    for input in inputs {
        on_clipboard_input(&mut model, parse_clipboard(input).expect("valid input").into());
    }
    model
}

fn view_of(model: &ModelState) -> MainView {
    let themes = ThemeRegistry::load("", "");
    build_view(model, &ViewContext { i18n: &I18n::english(), theme: themes.get(1) })
}

#[test]
fn an_empty_model_is_idle() {
    let view = view_of(&model_with(Preferences::default(), &[]));
    assert_eq!(view.overlay.main, MainContent::Idle);
    assert!(view.overlay.throws.is_empty());
    assert_eq!(view.overlay.title, APP_NAME);
    assert_eq!(view.overlay.version_text, format!("v{VERSION}"));
}

#[test]
fn throws_become_triangulation_rows() {
    let model = model_with(Preferences::default(), &[THROW_1, THROW_2]);
    let view = view_of(&model);
    assert_eq!(view.overlay.throws.len(), 2);
    assert_eq!(view.overlay.throws[0].kind, ThrowKind::Normal);
    let MainContent::Triangulation(predictions) = &view.overlay.main else { panic!("{:?}", view.overlay.main) };
    let best = model.top_prediction().unwrap();
    assert_eq!((predictions[0].chunk_x, predictions[0].chunk_z), (best.chunk.x, best.chunk.z));
    assert_eq!(predictions[0].weight, best.chunk.weight);
    assert!(predictions[0].overworld_distance > 0);
    assert_eq!(certainty_text(predictions[0].weight), format!("{:.1}%", best.chunk.weight * 100.0));
    assert!(view.overlay.throws[0].error.is_some());
}

#[test]
fn view_options_follow_the_preferences() {
    let preferences = Preferences { view: MainViewType::Detailed, show_angle_errors: true, ..Preferences::default() };
    let options = view_options(&preferences);
    assert!(options.detailed && options.show_angle_errors);
}

#[test]
fn correction_follows_the_display_type() {
    let preferences =
        Preferences { angle_adjustment_display_type: AngleAdjustmentDisplayType::Increments, ..Preferences::default() };
    let mut model = model_with(preferences, &[THROW_1]);
    oxeye_core::model::input::HotkeyInputHandler::on_hotkey(
        &mut model,
        oxeye_core::model::input_data::Hotkey::Increment,
    );
    let view = view_of(&model);
    assert_eq!(view.overlay.throws[0].correction, Correction::Increments(1));
}

#[test]
fn formats_corrections_like_java() {
    assert_eq!(correction_text(Correction::None), None);
    assert_eq!(correction_text(Correction::Increments(0)), None);
    assert_eq!(correction_text(Correction::Increments(2)), Some(("+2".into(), true)));
    assert_eq!(correction_text(Correction::Increments(-3)), Some(("-3".into(), false)));
    assert_eq!(correction_text(Correction::Degrees(0.01)), Some(("+0.01".into(), true)));
    assert_eq!(correction_text(Correction::Degrees(-0.0125)), Some(("-0.013".into(), false)));
    assert_eq!(correction_text(Correction::Degrees(1e-9)), None);
}

#[test]
fn formats_numbers_like_java() {
    assert_eq!(certainty_text(0.98765), "98.8%");
    assert_eq!(angle_diff_text(12.34), " (-> 12.3)");
    assert_eq!(angle_diff_text(-0.05), " (<- 0.1)");
    assert_eq!(two_decimals(-1306.605), "-1306.61");
    assert_eq!(angle_error_text(0.01234, ThrowKind::Normal), "0.012");
    assert_eq!(angle_error_text(0.01234, ThrowKind::Boat), "0.0123");
}

#[test]
fn display_coords_follow_the_stronghold_display_type() {
    let p = oxeye_services::overlay::PredictionView {
        chunk_x: -3,
        chunk_z: 5,
        weight: 0.5,
        overworld_distance: 100,
        player_in_nether: false,
        travel_angle: 0.0,
        travel_angle_diff: 0.0,
    };
    let mut options = view_options(&Preferences::default());
    assert_eq!(display_coords(&options, &p), (-44, 84));
    options.stronghold_display = oxeye_services::overlay::StrongholdDisplayType::EightEight;
    assert_eq!(display_coords(&options, &p), (-40, 88));
    options.stronghold_display = oxeye_services::overlay::StrongholdDisplayType::Chunk;
    assert_eq!(display_coords(&options, &p), (-3, 5));
}

#[test]
fn message_markup_splits_the_coloured_span() {
    let segments = parse_message_markup("Nether (1, 2) have <span style=\"color:#00CE29;\">62.5%</span> chance.");
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[0].text, "Nether (1, 2) have ");
    assert_eq!(segments[1], Segment { text: "62.5%".into(), color: Some(Rgba::from_rgb_int(0x00CE29)) });
    assert_eq!(segments[2].text, " chance.");
    assert_eq!(parse_message_markup("plain").len(), 1);
}

#[test]
fn information_messages_are_localized() {
    let preferences = Preferences { information_direction_help_enabled: true, ..Preferences::default() };
    let model = model_with(preferences, &[THROW_1, THROW_2]);
    let view = view_of(&model);
    let texts: Vec<String> = view.messages.iter().map(MessageView::plain_text).collect();
    assert!(texts.iter().any(|t| t.starts_with("Go left ")), "{texts:?}");
    assert_eq!(view.overlay.messages.len(), view.messages.len());
}

#[test]
fn all_advancements_rows_list_the_structures() {
    let rows = aa_rows(&model_with(Preferences::default(), &[]));
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| !r.removable && r.location.is_empty()));
    let preferences = Preferences { one_dot_twenty_plus_aa: true, ..Preferences::default() };
    assert_eq!(aa_rows(&model_with(preferences, &[])).len(), 8);
}

#[test]
fn boat_icons_need_boat_measurements() {
    assert!(!boat_view(&model_with(Preferences::default(), &[])).visible);
    let preferences = Preferences { use_precise_angle: true, ..Preferences::default() };
    assert!(boat_view(&model_with(preferences, &[])).visible);
}

#[test]
fn a_botched_throw_is_marked_and_explained() {
    use oxeye_core::model::input::{ButtonInputHandler, PlayerPositionInputHandler};
    use oxeye_core::position::{Dimension, PlayerPosition};
    use oxeye_core::preferences::StrongholdModelType;
    use oxeye_services::overlay::ThrowStatus;

    let preferences =
        Preferences { stronghold_model: StrongholdModelType::Robust, sigma: 0.01, ..Preferences::default() };
    let mut model = ModelState::new(preferences);
    for (x, z, error) in [(300.0, 200.0, 1.5), (500.0, -100.0, 0.004), (100.0, 500.0, -0.003)] {
        let coord = f64::from(oxeye_core::version::McVersion::Pre119.stronghold_chunk_coord());
        let yaw = -oxeye_core::math::atan2(1600.0 + coord - x, 960.0 + coord - z).to_degrees() + error;
        let position = PlayerPosition {
            x_in_player_dimension: x,
            z_in_player_dimension: z,
            y_in_player_dimension: Some(80.0),
            horizontal_angle: yaw,
            vertical_angle: Some(-31.0),
            dimension: Dimension::Overworld,
            correction_increments: 0,
        };
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, position);
    }
    let view = view_of(&model);
    let statuses: Vec<_> = view.overlay.throws.iter().map(|t| t.status).collect();
    assert_eq!(statuses, [ThrowStatus::Suspected, ThrowStatus::Normal, ThrowStatus::Normal]);
    let texts: Vec<_> = view.messages.iter().map(MessageView::plain_text).collect();
    assert!(texts.contains(&"Eye 1 looks off, likely moved, and was down-weighted.".to_owned()), "{texts:?}");

    ButtonInputHandler::on_toggle_ignore_throw_button_pressed(&mut model, 0);
    assert_eq!(view_of(&model).overlay.throws[0].status, ThrowStatus::Ignored);
}

#[test]
fn a_far_away_first_throw_says_so_instead_of_blaming_a_misread() {
    let far = "/execute in minecraft:overworld run tp @s 200000.50 70.00 10000.50 76.00 -31.00";
    for model in [StrongholdModelType::Classic, StrongholdModelType::Robust] {
        let preferences = Preferences { stronghold_model: model, ..Preferences::default() };
        let view = view_of(&model_with(preferences, &[far]));
        assert_eq!(view.overlay.main, MainContent::Failed { too_far: true }, "{model:?}");
    }
}

#[test]
fn half_steps_show_as_halves() {
    let preferences = Preferences {
        angle_adjustment_display_type: AngleAdjustmentDisplayType::Increments,
        half_step_hotkeys: true,
        ..Preferences::default()
    };
    let mut model = model_with(preferences, &[THROW_1]);
    for hotkey in [Hotkey::Increment, Hotkey::Increment, Hotkey::HalfIncrement] {
        oxeye_core::model::input::HotkeyInputHandler::on_hotkey(&mut model, hotkey);
    }
    let view = view_of(&model);
    assert_eq!(view.overlay.throws[0].correction, Correction::HalfIncrements(5));
    assert_eq!(correction_text(Correction::HalfIncrements(5)), Some(("+2.5".into(), true)));
    assert_eq!(correction_text(Correction::HalfIncrements(-1)), Some(("-0.5".into(), false)));
}
