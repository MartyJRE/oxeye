//! Child windows must draw their contents when egui embeds them because the backend has no multi-viewport support.

use std::sync::{Arc, Mutex};

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use oxeye_app::assets::Icons;
use oxeye_app::core::{ClipboardOutcome, Core};
use oxeye_app::windows::{egui_context, ChildWindows};
use oxeye_core::preferences::Preferences;
use oxeye_input::parse_clipboard;
use oxeye_platform::savestate::SaveStateFile;

#[test]
fn embedded_settings_window_shows_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    let mut windows = ChildWindows::new(Arc::new(Mutex::new(core)));
    windows.open_settings();
    let mut icons: Option<Icons> = None;
    let mut harness = Harness::builder().with_size(egui::vec2(900.0, 900.0)).build_ui(|ui| {
        let icons = icons.get_or_insert_with(|| Icons::load(ui.ctx()));
        windows.show(ui.ctx(), icons);
    });
    harness.run();
    assert!(harness.ctx.embed_viewports(), "the headless harness should exercise the embedded path");
    for label in ["Basic", "Advanced"] {
        assert!(harness.query_all_by_label(label).count() > 0, "settings window shows no {label:?} text");
    }
}

#[test]
fn the_input_status_tells_what_became_of_an_f3c() {
    let dir = tempfile::tempdir().unwrap();
    let mut core =
        Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    assert_eq!(core.input_status().last_clipboard, None);
    let outcomes = ["-31.31", "20.00"].map(|pitch| {
        let f3c = format!("/execute in minecraft:overworld run tp @s 1477.68 70.00 -211.29 -103.76 {pitch}");
        core.on_clipboard(parse_clipboard(&f3c).unwrap());
        core.input_status().last_clipboard.unwrap().1
    });
    assert_eq!(outcomes, [ClipboardOutcome::ThrowAdded, ClipboardOutcome::NoThrow]);
}

#[test]
fn windows_open_outside_the_main_window() {
    assert!(!egui_context().embed_viewports());
}

/// Opens the settings, lets `act` use them, and returns whether they are still open.
fn settings_open_after(act: impl FnOnce(&mut Harness)) -> bool {
    let dir = tempfile::tempdir().unwrap();
    let core = Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("s.json")), Box::new(|| {}));
    let mut windows = ChildWindows::new(Arc::new(Mutex::new(core)));
    windows.open_settings();
    let mut icons: Option<Icons> = None;
    let mut harness = Harness::builder().with_size(egui::vec2(900.0, 900.0)).build_ui(|ui| {
        let icons = icons.get_or_insert_with(|| Icons::load(ui.ctx()));
        windows.show(ui.ctx(), icons);
    });
    harness.run_steps(3);
    act(&mut harness);
    harness.run_steps(3);
    drop(harness);
    windows.settings.is_some()
}

#[test]
fn the_settings_close_with_their_button_and_with_escape() {
    assert!(settings_open_after(|_| {}));
    assert!(!settings_open_after(|harness| harness.get_by_label("Close").click()));
    assert!(!settings_open_after(|harness| harness.key_press(egui::Key::Escape)));
    let dialog_first = settings_open_after(|harness| {
        harness.get_by_label("Reset all settings\u{2026}").click();
        harness.run_steps(3);
        harness.key_press(egui::Key::Escape);
    });
    assert!(dialog_first, "Escape must not close the settings under an open dialog");
}
