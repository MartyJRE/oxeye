//! Every window in every language and state: no text may be cut off, shortened or painted over other text.

mod support;

use std::sync::{Arc, Mutex};

use egui_kittest::Harness;
use oxeye_app::assets::{has_font_for, install_fonts, Icons};
use oxeye_app::core::Core;
use oxeye_app::input::lock;
use oxeye_app::settings::{OptionalTab, SettingsWindow, Tab};
use oxeye_app::theme_editor::{EditorEnv, SystemClipboard, ThemeEditor};
use oxeye_app::ui::{draw_main_window, FrameParams};
use oxeye_app::windows::{
    run_settings, ChildWindows, CALIBRATION_SIZE, SETTINGS_SIZE, SETTINGS_WIDTH_TRANSLATED, THEME_EDITOR_SIZE,
};
use oxeye_core::model::input_data::Hotkey;
use oxeye_core::preferences::{
    AngleAdjustmentDisplayType, AngleAdjustmentType, DefaultBoatType, MainViewType, Preferences, SizeSetting,
    StrongholdDisplayType, StrongholdModelType,
};
use oxeye_input::listener::KeyboardListener;
use oxeye_input::{hotkey_action, parse_clipboard, Platform};
use oxeye_platform::savestate::SaveStateFile;
use oxeye_services::i18n::{Language, SUPPORTED_LANGUAGES};
use support::layout::text_problems;

const TABS: [(Tab, OptionalTab); 11] = [
    (Tab::Setup, OptionalTab::General),
    (Tab::Basic, OptionalTab::General),
    (Tab::Advanced, OptionalTab::General),
    (Tab::Theme, OptionalTab::General),
    (Tab::Hotkeys, OptionalTab::General),
    (Tab::Overlay, OptionalTab::General),
    (Tab::Language, OptionalTab::General),
    (Tab::Optional, OptionalTab::General),
    (Tab::Optional, OptionalTab::AllAdvancements),
    (Tab::Optional, OptionalTab::AngleAdjustment),
    (Tab::Optional, OptionalTab::Boat),
];

fn new_core(preferences: Preferences) -> (Core, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let preferences = Preferences { check_for_updates: false, ..preferences };
    let mut core = Core::new(preferences, None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    core.set_keyboard(Arc::new(Mutex::new(KeyboardListener::new(Platform::current(), Arc::default(), Arc::default()))));
    (core, dir)
}

fn language(tag: &str) -> Preferences {
    Preferences { language: tag.to_owned(), ..Preferences::default() }
}

/// Everything switched on that adds rows to the settings.
fn everything_on(preferences: Preferences) -> Preferences {
    Preferences {
        auto_reset: true,
        use_alt_std: true,
        enable_http_server: false,
        half_step_hotkeys: true,
        use_precise_angle: true,
        all_advancements: true,
        angle_adjustment_type: AngleAdjustmentType::Tall,
        ..preferences
    }
}

fn report(problems: Vec<String>) {
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

/// Runs `check` for every language, a few at a time.
fn for_every_language(check: impl Fn(Language) -> Vec<String> + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let problems = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let Some(language) = SUPPORTED_LANGUAGES.get(i) else { return };
                if !has_font_for(language.tag) {
                    println!("skipped {}: no font on this computer", language.tag);
                    continue;
                }
                let found = check(*language).into_iter().map(|p| format!("{}: {p}", language.tag));
                problems.lock().unwrap().extend(found);
            });
        }
    });
    report(problems.into_inner().unwrap());
}

#[test]
fn settings_are_readable_in_every_language() {
    for_every_language(|lang| {
        let mut problems = Vec::new();
        let width = if lang.tag == "en-US" { SETTINGS_SIZE[0] } else { SETTINGS_WIDTH_TRANSLATED };
        for (name, preferences) in [("defaults", language(lang.tag)), ("all on", everything_on(language(lang.tag)))] {
            let (core, _dir) = new_core(preferences);
            let core = Arc::new(Mutex::new(core));
            for (tab, optional_tab) in TABS {
                let mut window = SettingsWindow::default();
                (window.tab, window.optional_tab) = (tab, optional_tab);
                // Tall enough to see the whole page at once.
                let size = egui::vec2(width, 2600.0);
                let mut fonts = false;
                let mut harness = Harness::builder().with_size(size).build_ui(|ui| {
                    if !fonts {
                        install_fonts(ui.ctx(), lang.tag);
                        fonts = true;
                    }
                    egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                        run_settings(ui, &mut window, &core);
                    });
                });
                harness.run_steps(4);
                let found = text_problems(&harness, &["nb-overlay.png"]);
                problems.extend(found.into_iter().map(|p| format!("{tab:?}/{optional_tab:?} ({name}): {p}")));
            }
        }
        problems
    });
}

const THROWS: [&str; 3] = [
    "/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 -31.31",
    "/execute in minecraft:overworld run tp @s 1478.10 70.00 -209.18 -103.92 -31.64",
    "/execute in minecraft:overworld run tp @s -12478.10 70.00 -20900.18 -3.92 -31.64",
];
const NETHER: &str = "/execute in minecraft:the_nether run tp @s 217.82 85.00 6.88 -133.52 80.86";
const FOSSIL: &str = "/setblock 7 65 0 minecraft:bone_block";

/// The states of the main window: a name, and what leads to it.
fn main_window_states() -> Vec<(&'static str, Preferences, Vec<&'static str>, Vec<Hotkey>)> {
    let p = Preferences::default;
    let detailed = || Preferences { view: MainViewType::Detailed, show_angle_updates: true, ..p() };
    vec![
        ("idle", p(), vec![], vec![]),
        ("one throw", p(), vec![THROWS[0]], vec![]),
        ("two throws", p(), THROWS[..2].to_vec(), vec![]),
        ("adjusted", p(), THROWS[..2].to_vec(), vec![Hotkey::Increment, Hotkey::Increment]),
        ("locked", p(), THROWS[..2].to_vec(), vec![Hotkey::Lock]),
        ("failed", Preferences { stronghold_model: StrongholdModelType::Classic, ..p() }, THROWS.to_vec(), vec![]),
        ("nether", p(), vec![NETHER], vec![]),
        ("divine", p(), vec![FOSSIL], vec![]),
        ("detailed", detailed(), THROWS[..2].to_vec(), vec![]),
        ("detailed far", Preferences { show_angle_errors: true, ..detailed() }, vec![THROWS[2]], vec![]),
        (
            "messages",
            Preferences {
                information_direction_help_enabled: true,
                information_mismeasure_enabled: true,
                ..detailed()
            },
            vec![THROWS[0]],
            vec![],
        ),
        (
            "chunk and increments",
            Preferences {
                stronghold_display_type: StrongholdDisplayType::Chunk,
                angle_adjustment_display_type: AngleAdjustmentDisplayType::Increments,
                ..detailed()
            },
            THROWS[..2].to_vec(),
            vec![Hotkey::Decrement],
        ),
        (
            "boat",
            Preferences { use_precise_angle: true, default_boat_type: DefaultBoatType::Green, ..p() },
            vec![THROWS[0]],
            vec![],
        ),
        (
            "all advancements",
            Preferences { all_advancements: true, ..p() },
            vec![THROWS[0]],
            vec![Hotkey::ToggleAllAdvancementsMode],
        ),
    ]
}

/// The size the main window asks for, and what is wrong with its text when it has `size`.
fn draw_main(core: &Core, lang: Language, size: egui::Vec2) -> (egui::Vec2, Vec<String>) {
    let view = core.view();
    let mut icons = None;
    let mut wanted = egui::Vec2::ZERO;
    let mut harness = Harness::builder().with_size(size).build_ui(|ui| {
        let icons = icons.get_or_insert_with(|| {
            install_fonts(ui.ctx(), lang.tag);
            Icons::load(ui.ctx())
        });
        let params = FrameParams {
            view: &view,
            i18n: core.i18n(),
            icons,
            update_available: true,
            opacity: 1.0,
            time_secs: 0.3,
            interactive: true,
        };
        egui::Area::new(egui::Id::unique("main")).fixed_pos(egui::Pos2::ZERO).show(ui.ctx(), |ui| {
            wanted = draw_main_window(ui, &params).size;
        });
    });
    harness.run_steps(3);
    let problems = text_problems(&harness, &[]);
    drop(harness);
    (wanted, problems)
}

#[test]
fn the_main_window_is_readable_in_every_state_and_language() {
    for_every_language(|lang| {
        let mut problems = Vec::new();
        for (name, preferences, inputs, hotkeys) in main_window_states() {
            for size in [SizeSetting::Small, SizeSetting::Large] {
                let preferences = Preferences { language: lang.tag.to_owned(), size, ..preferences.clone() };
                let (mut core, _dir) = new_core(preferences);
                for input in &inputs {
                    core.on_clipboard(parse_clipboard(input).unwrap());
                }
                for hotkey in &hotkeys {
                    core.on_hotkey(hotkey_action(*hotkey));
                }
                // The window takes the size its content asks for, so ask first.
                let (wanted, _) = draw_main(&core, lang, egui::vec2(1000.0, 1000.0));
                let (_, found) = draw_main(&core, lang, wanted);
                problems.extend(found.into_iter().map(|p| format!("{name} {size:?}: {p}")));
            }
        }
        problems
    });
}

#[test]
fn the_theme_editor_is_readable_in_every_language() {
    for_every_language(|lang| {
        let (mut core, _dir) = new_core(language(lang.tag));
        let uid = core.create_custom_theme();
        let mut editor = ThemeEditor::new(uid, core.themes().get_custom(uid).unwrap());
        let mut icons = None;
        let mut harness = Harness::builder().with_size(egui::Vec2::from(THEME_EDITOR_SIZE)).build_ui(|ui| {
            let icons = icons.get_or_insert_with(|| {
                install_fonts(ui.ctx(), lang.tag);
                Icons::load(ui.ctx())
            });
            egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                let env = EditorEnv { i18n: core.i18n(), standard_themes: core.themes().standard_themes(), icons };
                editor.show(ui, &env, &mut SystemClipboard);
            });
        });
        harness.run_steps(4);
        text_problems(&harness, &[])
    });
}

#[test]
fn the_calibration_is_readable_in_every_language() {
    for_every_language(|lang| {
        let mut problems = Vec::new();
        for manual in [false, true] {
            let (core, _dir) = new_core(language(lang.tag));
            let core = Arc::new(Mutex::new(core));
            let mut windows = ChildWindows::new(core.clone());
            windows.open_calibration(&egui::Context::default(), manual);
            assert!(lock(&core).is_calibrating());
            let mut fonts = false;
            let mut wizard = windows.calibration.take().unwrap();
            let detection = windows.detection();
            let mut harness = Harness::builder().with_size(egui::Vec2::from(CALIBRATION_SIZE)).build_ui(|ui| {
                if !fonts {
                    install_fonts(ui.ctx(), lang.tag);
                    fonts = true;
                }
                let core = lock(&core);
                let preferences = core.model().preferences().clone();
                let env = oxeye_app::calibration::WizardEnv {
                    i18n: core.i18n(),
                    theme: core.theme(),
                    preferences: &preferences,
                    detection,
                };
                egui::Frame::central_panel(ui.style()).show(ui, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        wizard.show(ui, &env);
                    });
                });
            });
            harness.run_steps(4);
            problems.extend(text_problems(&harness, &[]));
            use egui_kittest::kittest::Queryable;
            let next = lock(&core).i18n().get("calibrator.next", &[]).unwrap();
            harness.get_by_label(&next).click();
            harness.run_steps(4);
            problems.extend(text_problems(&harness, &[]).into_iter().map(|p| format!("checklist: {p}")));
        }
        problems
    });
}
