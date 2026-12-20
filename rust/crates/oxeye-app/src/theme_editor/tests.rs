use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use oxeye_services::i18n::I18n;
use oxeye_services::theme::ThemeRegistry;

use super::*;
use crate::assets::Icons;

#[derive(Default)]
struct FakeClipboard(Option<String>);

impl TextClipboard for FakeClipboard {
    fn get_text(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn set_text(&mut self, text: &str) {
        self.0 = Some(text.to_owned());
    }
}

fn custom_theme() -> (ThemeRegistry, i32) {
    let mut registry = ThemeRegistry::load("", "");
    let uid = registry.create_custom_theme();
    (registry, uid)
}

#[test]
fn hex_codes_are_forgiving_like_java() {
    assert_eq!(parse_hex("#ff8000"), Some(Rgba::rgb(255, 128, 0)));
    assert_eq!(parse_hex("FF8000"), Some(Rgba::rgb(255, 128, 0)));
    assert_eq!(parse_hex("#F"), Some(Rgba::rgb(0xF0, 0, 0)));
    assert_eq!(parse_hex("#GG0000"), None);
    assert_eq!(parse_hex("#1234567"), None);
}

#[test]
fn colours_edit_the_preview_until_saved() {
    let (registry, uid) = custom_theme();
    let mut editor = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    assert!(!editor.has_unsaved_changes());
    editor.set_selected_color(Rgba::rgb(255, 0, 0));
    assert_eq!(editor.preview().color(editor.selected()), Some(Rgba::rgb(255, 0, 0)));
    assert!(editor.has_unsaved_changes());
    assert!(!editor.close_requested());
    editor.reset_selected_color();
    assert!(!editor.has_unsaved_changes());
    editor.set_selected_color(Rgba::rgb(1, 2, 3));
    editor.save();
    assert!(!editor.has_unsaved_changes());
    assert!(editor.close_requested());
}

#[test]
fn the_name_is_limited() {
    let (registry, uid) = custom_theme();
    let mut editor = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    editor.set_name("A very long theme name indeed");
    assert_eq!(editor.preview().name().chars().count(), NAME_LIMIT);
}

#[test]
fn export_and_import_round_trip_through_the_clipboard() {
    let (registry, uid) = custom_theme();
    let mut first = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    first.set_selected_color(Rgba::rgb(0x12, 0x34, 0x56));
    let mut clipboard = FakeClipboard::default();
    first.export(&mut clipboard);
    assert_eq!(clipboard.0.as_deref(), Some(serialize(first.preview()).as_str()));

    let mut second = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    assert!(second.import(&mut clipboard));
    assert_eq!(second.preview().configurable_colors(), first.preview().configurable_colors());

    clipboard.0 = Some("not a theme".into());
    assert!(!second.import(&mut clipboard));
    assert_eq!(second.dialog, Some(Dialog::NotAThemeString));
}

#[test]
fn the_hex_field_and_the_save_button_work_in_the_window() {
    let (registry, uid) = custom_theme();
    let mut editor = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    let i18n = I18n::english();
    let mut clipboard = FakeClipboard::default();
    let mut saved = false;
    let mut harness = Harness::builder().with_size(Vec2::new(1000.0, 700.0)).build_ui(|ui| {
        let icons = Icons::load(ui.ctx());
        let env = EditorEnv { i18n: &i18n, standard_themes: registry.standard_themes(), icons: &icons };
        saved |= editor.show(ui, &env, &mut clipboard) == EditorOutcome::Saved;
    });
    harness.run();
    harness.get_by_label("Header background").click();
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, "Hex:").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_role_and_label(egui::accesskit::Role::TextInput, "Hex:").type_text("#00FF00");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.get_by_label("Save theme").click();
    harness.run();
    drop(harness);
    assert!(saved);
    assert_eq!(editor.preview().color('b'), Some(Rgba::rgb(0, 255, 0)));
    assert!(!editor.has_unsaved_changes());
}

#[test]
fn saving_reaches_the_core_and_survives_a_reload() {
    use oxeye_platform::savestate::SaveStateFile;

    use crate::core::Core;

    let dir = tempfile::tempdir().unwrap();
    let mut core =
        Core::new(Preferences::default(), None, SaveStateFile::at(dir.path().join("state.json")), Box::new(|| {}));
    let uid = core.create_custom_theme();
    let mut editor = ThemeEditor::new(uid, core.themes().get_custom(uid).unwrap());
    editor.set_name("Mine");
    editor.set_selected_color(Rgba::rgb(0xAB, 0xCD, 0xEF));
    editor.save();
    core.save_custom_theme(uid, editor.preview());

    let preferences = core.model().preferences().clone();
    let reloaded = ThemeRegistry::load(&preferences.custom_themes_names, &preferences.custom_themes_string);
    let theme = reloaded.custom_themes().last().unwrap();
    assert_eq!(theme.name(), "Mine");
    assert_eq!(theme.color('a'), Some(Rgba::rgb(0xAB, 0xCD, 0xEF)));

    core.update_preferences(Preferences { theme: uid, ..core.model().preferences().clone() });
    core.delete_custom_theme(uid);
    assert_eq!(core.model().preferences().theme, 1);
    assert!(core.themes().get_custom(uid).is_none());
}

#[test]
fn the_previews_use_the_edited_colours() {
    let (registry, uid) = custom_theme();
    let editor = ThemeEditor::new(uid, registry.get_custom(uid).unwrap());
    let i18n = I18n::english();
    let view = build_view(&editor.previews[0], &ViewContext { i18n: &i18n, theme: editor.preview().theme() });
    assert_eq!(view.overlay.theme, *editor.preview().theme());
    assert_eq!(view.overlay.throws.len(), 2);
}
