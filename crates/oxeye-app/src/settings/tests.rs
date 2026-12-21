use std::sync::atomic::AtomicBool;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use oxeye_input::listener::KeyEvent;
use oxeye_input::Key;
use oxeye_platform::prefs::PrefsStore;
use oxeye_platform::savestate::SaveStateFile;

use super::*;
use crate::core::Core;
use crate::input::lock;
use crate::windows::run_settings;
use egui_kittest::kittest::NodeT;

struct Fixture {
    core: crate::input::SharedCore,
    listener: Arc<Mutex<KeyboardListener>>,
    store: PrefsStore,
    _dir: tempfile::TempDir,
}

fn fixture(hotkeys: bool) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let store = PrefsStore::at(dir.path().join("preferences.json"));
    let mut core = Core::new(
        Preferences::default(),
        Some(PrefsStore::at(dir.path().join("preferences.json"))),
        SaveStateFile::at(dir.path().join("state.json")),
        Box::new(|| {}),
    );
    let listener = Arc::new(Mutex::new(KeyboardListener::new(
        Platform::current(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    )));
    if hotkeys {
        core.set_keyboard(listener.clone());
    }
    Fixture { core: Arc::new(Mutex::new(core)), listener, store, _dir: dir }
}

fn harness<'a>(
    fixture: &'a Fixture,
    window: &'a mut SettingsWindow,
    events: &'a mut Vec<SettingsEvent>,
) -> Harness<'a> {
    Harness::builder().with_size(egui::vec2(640.0, 700.0)).build_ui(move |ui| {
        events.extend(run_settings(ui, window, &fixture.core));
    })
}

fn preferences(fixture: &Fixture) -> Preferences {
    lock(&fixture.core).model().preferences().clone()
}

fn set_text(harness: &mut Harness, label: &str, text: &str) {
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, label).focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, label).type_text(text);
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
}

#[test]
fn a_checkbox_reaches_the_model_and_the_store() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow::default(), vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    assert!(preferences(&fixture).always_on_top);
    harness.get_by_label("Always on top").click();
    harness.run();
    drop(harness);
    assert!(!preferences(&fixture).always_on_top);
    assert!(!fixture.store.load::<Preferences>().unwrap().always_on_top);
}

#[test]
fn radio_buttons_change_the_choice() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow::default(), vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Detailed").click();
    harness.get_by_label("1.19+").click();
    harness.run();
    drop(harness);
    let p = preferences(&fixture);
    assert_eq!(p.view, MainViewType::Detailed);
    assert_eq!(p.mc_version, McVersion::Post119);
}

#[test]
fn numbers_are_clamped_like_java() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Advanced, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    set_text(&mut harness, "Standard deviation (1.13+):", "0.25");
    assert_eq!(preferences(&fixture).sigma, 0.25);
    set_text(&mut harness, "Standard deviation (1.13+):", "5");
    assert_eq!(preferences(&fixture).sigma, 1.0);
    set_text(&mut harness, "Crosshair correction:", "-3");
    assert_eq!(preferences(&fixture).crosshair_correction, -1.0);
    set_text(&mut harness, "Standard deviation (1.13+):", "nonsense");
    assert_eq!(preferences(&fixture).sigma, 1.0);
}

#[test]
fn dependent_settings_follow_their_checkbox() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Advanced, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    let alt = |h: &Harness| {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Alt. standard deviation:")
            .accesskit_node()
            .is_disabled()
    };
    assert!(alt(&harness));
    harness.get_by_label("Enable standard deviation toggle").click();
    harness.run();
    assert!(!alt(&harness));
}

#[test]
fn calibration_and_theme_buttons_become_events() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Advanced, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Calibrate standard deviation (1.13+)").click();
    harness.run();
    harness.get_by_label("Calibrate standard deviation (1.9-1.12)").click();
    harness.run();
    drop(harness);
    assert_eq!(events, [SettingsEvent::Calibrate { manual: false }, SettingsEvent::Calibrate { manual: true }]);
}

#[test]
fn hotkeys_are_captured_and_cleared() {
    let fixture = fixture(true);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Hotkeys, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_all_by_label("Not in use").next().unwrap().click();
    harness.run();
    assert!(fixture.listener.lock().unwrap().is_capturing());
    fixture.listener.lock().unwrap().on_key_event(KeyEvent { pressed: true, key: Key::F5, modifiers: 0 });
    harness.run();
    let binding = hotkey_binding(&preferences(&fixture), HotkeyAction::Increment);
    assert_eq!(binding.display_text(Platform::current()).as_deref(), Some("F5"));
    harness.get_by_label("F5").click();
    harness.run();
    fixture.listener.lock().unwrap().on_key_event(KeyEvent { pressed: true, key: Key::Escape, modifiers: 0 });
    harness.run();
    drop(harness);
    assert!(!hotkey_binding(&preferences(&fixture), HotkeyAction::Increment).is_bound());
    assert!(!fixture.listener.lock().unwrap().is_capturing());
}

#[test]
fn the_hotkey_rows_depend_on_their_settings() {
    let fixture = fixture(true);
    let (mut window, mut events) = (
        SettingsWindow { tab: Tab::Optional, optional_tab: OptionalTab::AllAdvancements, ..Default::default() },
        vec![],
    );
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    let button_disabled = |h: &Harness| {
        h.get_by_role_and_label(egui::accesskit::Role::Button, "Not in use").accesskit_node().is_disabled()
    };
    assert!(button_disabled(&harness));
    harness.get_by_label("Enable all advancements mode").click();
    harness.run();
    assert!(button_disabled(&harness));
    harness.get_by_label("Pressing hotkey").click();
    harness.run();
    assert!(!button_disabled(&harness));
}

#[test]
fn hotkeys_are_hidden_without_a_keyboard_hook() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Hotkeys, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    assert!(harness.query_by_label("Not in use").is_none());
}

#[test]
fn the_language_applies_at_once() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Language, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Czech (Czechia)").click();
    harness.run();
    drop(harness);
    assert_eq!(events, [SettingsEvent::SetLanguage("cs-CZ".into())]);
    let mut children = crate::windows::ChildWindows::new(fixture.core.clone());
    for event in events {
        children.apply(&egui::Context::default(), event);
    }
    let core = lock(&fixture.core);
    assert_eq!(core.i18n().language().tag, "cs-CZ");
    assert_eq!(core.model().preferences().language, "cs-CZ");
    assert_eq!(core.language_revision(), 1);
}

#[test]
fn themes_are_chosen_created_and_deleted_through_the_core() {
    let fixture = fixture(false);
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Theme, ..Default::default() }, vec![]);
    let name = lock(&fixture.core).themes().standard_themes()[2].name.clone();
    let uid = lock(&fixture.core).themes().standard_themes()[2].uid;
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label(&name).click();
    harness.run();
    harness.get_by_label("Create new theme").click();
    harness.run();
    drop(harness);
    assert_eq!(preferences(&fixture).theme, uid);
    assert_eq!(events, [SettingsEvent::CreateTheme]);
    let before = lock(&fixture.core).themes().custom_themes().len();
    let mut children = crate::windows::ChildWindows::new(fixture.core.clone());
    children.apply(&egui::Context::default(), SettingsEvent::CreateTheme);
    assert_eq!(lock(&fixture.core).themes().custom_themes().len(), before + 1);
    assert!(!preferences(&fixture).custom_themes_string.is_empty());
}

#[test]
fn deleting_a_theme_asks_first() {
    let fixture = fixture(false);
    let uid = lock(&fixture.core).create_custom_theme();
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Theme, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_all_by_label("Delete").last().unwrap().click();
    harness.run();
    harness.get_by_label("No").click();
    harness.run();
    assert!(harness.query_by_label("Yes").is_none());
    harness.get_all_by_label("Delete").last().unwrap().click();
    harness.run();
    harness.get_by_label("Yes").click();
    harness.run();
    drop(harness);
    assert_eq!(events, [SettingsEvent::DeleteTheme(uid)]);
}

#[test]
fn api_errors_are_shown_next_to_the_option() {
    struct Failing;
    impl crate::publish::StatePublisher for Failing {
        fn publish(&mut self, _: &oxeye_core::model::ModelState) {}
        fn error(&self, _: &oxeye_services::i18n::I18n) -> Option<String> {
            Some("The HTTP API could not start: address in use".into())
        }
    }
    let fixture = fixture(false);
    lock(&fixture.core).add_publisher(Box::new(Failing));
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Advanced, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label_contains("address in use");
}

#[test]
fn every_tab_uses_only_known_translations() {
    let fixture = fixture(true);
    let tabs = [Tab::Basic, Tab::Advanced, Tab::Theme, Tab::Hotkeys, Tab::Overlay, Tab::Language];
    let optional =
        [OptionalTab::General, OptionalTab::AllAdvancements, OptionalTab::AngleAdjustment, OptionalTab::Boat];
    let mut windows: Vec<SettingsWindow> =
        tabs.iter().map(|&tab| SettingsWindow { tab, ..Default::default() }).collect();
    windows.extend(optional.iter().map(|&o| SettingsWindow {
        tab: Tab::Optional,
        optional_tab: o,
        ..Default::default()
    }));
    for mut window in windows {
        let mut events = vec![];
        let mut harness = harness(&fixture, &mut window, &mut events);
        harness.run();
        for prefix in ["settings", "calibrator", "notificationsframe"] {
            assert!(harness.query_all_by_label_contains(&format!("{prefix}.")).next().is_none(), "{prefix}");
        }
    }
}

#[test]
fn a_section_can_be_reset_after_confirming() {
    let fixture = fixture(false);
    let mut changed = preferences(&fixture);
    changed.show_nether_coords = false;
    changed.sigma = 0.5;
    lock(&fixture.core).update_preferences(changed);
    let (mut window, mut events) = (SettingsWindow::default(), vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Reset this section to defaults").click();
    harness.run();
    assert!(!preferences(&fixture).show_nether_coords, "nothing happens before the confirmation");
    harness.get_by_label("Reset").click();
    harness.run();
    drop(harness);
    let p = preferences(&fixture);
    assert!(p.show_nether_coords);
    assert_eq!(p.sigma, 0.5, "the other tabs are untouched");
}

#[test]
fn cancelling_a_reset_changes_nothing() {
    let fixture = fixture(false);
    let mut changed = preferences(&fixture);
    changed.show_nether_coords = false;
    lock(&fixture.core).update_preferences(changed);
    let (mut window, mut events) = (SettingsWindow::default(), vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Reset this section to defaults").click();
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    drop(harness);
    assert!(!preferences(&fixture).show_nether_coords);
}

#[test]
fn reset_all_keeps_the_hotkeys_unless_chosen() {
    for also_hotkeys in [false, true] {
        let fixture = fixture(false);
        let mut changed = preferences(&fixture);
        changed.sigma = 0.5;
        changed.hotkey_reset_code = 70;
        changed.custom_themes_names = "mine".into();
        lock(&fixture.core).update_preferences(changed);
        let (mut window, mut events) = (SettingsWindow::default(), vec![]);
        let mut harness = harness(&fixture, &mut window, &mut events);
        harness.run();
        harness.get_by_label("Reset all settings…").click();
        harness.run();
        if also_hotkeys {
            harness.get_by_label("Also reset the hotkeys").click();
            harness.run();
        }
        harness.get_by_label("Reset").click();
        harness.run();
        drop(harness);
        let p = preferences(&fixture);
        assert_eq!(p.sigma, 0.1);
        assert_eq!(p.hotkey_reset_code, if also_hotkeys { -1 } else { 70 });
        assert_eq!(p.custom_themes_names, "mine");
    }
}

#[test]
fn the_calibration_history_lists_each_calibration_with_a_restore() {
    use crate::calibration::history::CalibrationRecord;
    let fixture = fixture(false);
    {
        let mut core = lock(&fixture.core);
        for sigma in [0.0123, 0.02] {
            core.save_calibration(crate::calibration::SaveRequest {
                target: SigmaTarget::Sigma,
                sigma,
                crosshair_correction: Some(0.002),
                record: CalibrationRecord {
                    timestamp: 1_797_811_200,
                    method: "zoomed".into(),
                    manual: false,
                    target: "sigma".into(),
                    sigma,
                    throws: 20,
                    ci_lower: 0.01,
                    ci_upper: 0.03,
                    crosshair_correction: Some(0.002),
                    previous_sigma: None,
                    previous_crosshair_correction: None,
                },
            });
        }
    }
    let (mut window, mut events) = (SettingsWindow { tab: Tab::Advanced, ..Default::default() }, vec![]);
    let mut harness = harness(&fixture, &mut window, &mut events);
    harness.run();
    harness.get_by_label("Standard deviation (1.13+)").click();
    harness.run();
    harness.get_by_label_contains("0.0200 (was 0.0123)").hover();
    let restores: Vec<_> = harness.get_all_by_label("Restore").collect();
    assert_eq!(restores.len(), 2);
    restores[0].click();
    harness.run();
    drop(harness);
    assert_eq!(events, [SettingsEvent::RestoreCalibration(1)], "the newest entry is listed first");
}
