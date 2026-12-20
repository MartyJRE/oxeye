//! Runs the painting code headless: no window or GPU is needed.

use egui_kittest::Harness;
use oxeye_app::assets::Icons;
use oxeye_app::ui::{draw_main_window, FrameParams};
use oxeye_app::view::{build_view, ViewContext};
use oxeye_core::model::input::on_clipboard_input;
use oxeye_core::model::ModelState;
use oxeye_core::preferences::{MainViewType, Preferences};
use oxeye_input::parse_clipboard;
use oxeye_services::i18n::I18n;
use oxeye_services::theme::ThemeRegistry;

const THROWS: [&str; 2] = [
    "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31",
    "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64",
];

fn window_size(preferences: Preferences, inputs: &[&str]) -> egui::Vec2 {
    let mut model = ModelState::new(preferences);
    for input in inputs {
        on_clipboard_input(&mut model, parse_clipboard(input).unwrap().into());
    }
    let i18n = I18n::english();
    let themes = ThemeRegistry::load("", "");
    let view = build_view(&model, &ViewContext { i18n: &i18n, theme: themes.get(1) });
    let mut size = egui::Vec2::ZERO;
    let mut icons: Option<Icons> = None;
    let mut harness = Harness::new_ui(|ui| {
        let icons = icons.get_or_insert_with(|| Icons::load(ui.ctx()));
        let params = FrameParams {
            view: &view,
            i18n: &i18n,
            icons,
            update_available: true,
            opacity: 1.0,
            time_secs: 0.3,
            interactive: true,
        };
        size = draw_main_window(ui, &params).size;
    });
    harness.run();
    drop(harness);
    size
}

#[test]
fn the_small_basic_window_has_javas_width_and_a_stable_height() {
    let idle = window_size(Preferences::default(), &[]);
    assert_eq!(idle.x, 320.0);
    let measured = window_size(Preferences::default(), &THROWS);
    assert_eq!(measured.x, 320.0);
    // The throw list never shows fewer than three rows, so two throws do not change the height.
    assert_eq!(idle.y, measured.y);
}

#[test]
fn the_detailed_view_with_angles_is_wider_and_taller() {
    let basic = window_size(Preferences::default(), &THROWS);
    let detailed = Preferences { view: MainViewType::Detailed, ..Preferences::default() };
    let size = window_size(Preferences { show_angle_updates: true, ..detailed }, &THROWS);
    assert_eq!(size.x, 420.0);
    assert!(size.y > basic.y);
}
