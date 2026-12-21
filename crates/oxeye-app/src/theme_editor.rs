//! The theme editor, a port of `ThemeEditorDialog` and `gui/themeeditor/`: pick a colour of a custom theme with the
//! HSB chooser or a hex code, see the result on two live previews of the main window, and save, export or import it.

use eframe::egui::epaint::Mesh;
use eframe::egui::{self, Color32, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, TextEdit, Ui, UiBuilder, Vec2};
use oxeye_core::divine::Fossil;
use oxeye_core::endereye::EnderEyeThrow;
use oxeye_core::model::actions::common::{SetFossilAction, SetLockedAction};
use oxeye_core::model::actions::endereye::AddEnderEyeThrowAction;
use oxeye_core::model::ModelState;
use oxeye_core::position::{Dimension, PlayerPosition};
use oxeye_core::preferences::{MainViewType, Preferences};
use oxeye_services::i18n::I18n;
use oxeye_services::theme::{deserialize, hsb_to_rgb, rgb_to_hsb, serialize, CustomTheme, Rgba, Theme};

use crate::assets::Icons;
use crate::ui::{color, draw_main_window, FrameParams};
use crate::view::{build_view, ViewContext};
use crate::widgets::titled_divider;

const CHOOSER_SIZE: f32 = 256.0;
const BAR_WIDTH: f32 = 20.0;
const NAME_LIMIT: usize = 16;

/// Where export and import go; the system clipboard in the app.
pub trait TextClipboard {
    fn get_text(&mut self) -> Option<String>;
    fn set_text(&mut self, text: &str);
}

pub struct SystemClipboard;

impl TextClipboard for SystemClipboard {
    fn get_text(&mut self) -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }

    fn set_text(&mut self, text: &str) {
        if let Some(Err(e)) = arboard::Clipboard::new().ok().map(|mut c| c.set_text(text)) {
            log::warn!("Could not copy to the clipboard: {e}");
        }
    }
}

pub struct EditorEnv<'a> {
    pub i18n: &'a I18n,
    pub standard_themes: &'a [Theme],
    pub icons: &'a Icons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorOutcome {
    None,
    /// The edited theme was saved, see [`ThemeEditor::preview`].
    Saved,
    /// Closed without saving (the unsaved changes dialog's "No").
    Close,
    /// Saved and closed (the dialog's "Yes").
    SavedAndClose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Dialog {
    Preset(usize),
    NotAThemeString,
    UnsavedChanges,
}

pub struct ThemeEditor {
    uid: i32,
    saved: CustomTheme,
    preview: CustomTheme,
    selected: char,
    name: String,
    hex: String,
    hsb: [f32; 3],
    dialog: Option<Dialog>,
    previews: [ModelState; 2],
}

fn throw(x: f64, z: f64, angle: f64, correction: f64, increments: i32) -> EnderEyeThrow {
    let position = PlayerPosition {
        x_in_player_dimension: x,
        z_in_player_dimension: z,
        y_in_player_dimension: Some(80.0),
        horizontal_angle: angle,
        vertical_angle: Some(-31.75),
        dimension: Dimension::Overworld,
        correction_increments: 0,
    };
    EnderEyeThrow::normal(&position, 0.0).with_correction(correction, increments)
}

/// The two throws and fossil `ThemeEditorDialog` previews: the basic view with a fossil, and the detailed view
/// locked and with angle errors.
fn preview_model(detailed: bool) -> ModelState {
    let preferences = Preferences {
        view: if detailed { MainViewType::Detailed } else { MainViewType::Basic },
        show_angle_errors: detailed,
        ..Preferences::default()
    };
    let mut model = ModelState::new(preferences);
    let first = throw(659.70, 1950.30, -253.82, 0.01, 1);
    let second = throw(-3.75, 2002.63, -184.67, -0.01, -1).with_toggled_alt_std();
    model.execute_immediately(&[&AddEnderEyeThrowAction::new(first), &AddEnderEyeThrowAction::new(second)]);
    if detailed {
        model.execute_immediately(&[&SetLockedAction::new(true)]);
    } else {
        model.execute_immediately(&[&SetFossilAction::new(Some(Fossil::new(3)))]);
    }
    model
}

fn hex_text(c: Rgba) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// `HexThemedTextField`: `#` is optional and short input is padded with zeros.
pub fn parse_hex(text: &str) -> Option<Rgba> {
    let mut text = text.trim().to_uppercase();
    if !text.starts_with('#') {
        text.insert(0, '#');
    }
    while text.len() < 7 {
        text.push('0');
    }
    if text.len() != 7 || !text[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(&text[1..], 16).ok().map(Rgba::from_rgb_int)
}

impl ThemeEditor {
    pub fn new(uid: i32, theme: &CustomTheme) -> Self {
        let mut preview = CustomTheme::temporary();
        preview.set_from_theme(theme.theme(), true);
        let selected = preview.configurable_colors()[0].uid;
        let mut editor = Self {
            uid,
            saved: theme.clone(),
            name: preview.name().to_owned(),
            preview,
            selected,
            hex: String::new(),
            hsb: [0.0; 3],
            dialog: None,
            previews: [preview_model(false), preview_model(true)],
        };
        editor.sync_picker();
        editor
    }

    pub fn uid(&self) -> i32 {
        self.uid
    }

    /// The theme as edited so far.
    pub fn preview(&self) -> &CustomTheme {
        &self.preview
    }

    pub fn selected(&self) -> char {
        self.selected
    }

    pub fn has_unsaved_changes(&self) -> bool {
        !self.saved.is_equivalent_to(&self.preview)
    }

    /// The window's close button. Returns whether the window may close; otherwise asks about the changes.
    pub fn close_requested(&mut self) -> bool {
        if self.has_unsaved_changes() {
            self.dialog = Some(Dialog::UnsavedChanges);
            false
        } else {
            true
        }
    }

    fn selected_color(&self) -> Rgba {
        self.preview.color(self.selected).unwrap_or(Rgba::WHITE)
    }

    fn sync_picker(&mut self) {
        let c = self.selected_color();
        self.hsb = rgb_to_hsb(c);
        self.hex = hex_text(c);
    }

    fn set_selected_color(&mut self, c: Rgba) {
        self.preview.set_color(self.selected, c);
        self.hex = hex_text(c);
    }

    pub fn save(&mut self) {
        self.saved.set_from_theme(self.preview.theme(), true);
    }

    fn reset_selected_color(&mut self) {
        if let Some(c) = self.saved.color(self.selected) {
            self.preview.set_color(self.selected, c);
            self.sync_picker();
        }
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.chars().take(NAME_LIMIT).collect();
        self.preview.set_name(&self.name);
    }

    pub fn export(&self, clipboard: &mut dyn TextClipboard) {
        clipboard.set_text(&serialize(&self.preview));
    }

    /// Returns false when the clipboard holds no theme string.
    pub fn import(&mut self, clipboard: &mut dyn TextClipboard) -> bool {
        let Some(imported) = clipboard.get_text().and_then(|text| deserialize(&text)) else {
            self.dialog = Some(Dialog::NotAThemeString);
            return false;
        };
        self.preview.set_from_theme(imported.theme(), false);
        self.sync_picker();
        true
    }

    pub fn show(&mut self, ui: &mut Ui, env: &EditorEnv, clipboard: &mut dyn TextClipboard) -> EditorOutcome {
        let t = |key: &str| env.i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned());
        let mut outcome = EditorOutcome::None;
        ui.columns(3, |cols| {
            self.color_list(&mut cols[0], &t("settings.themeeditor.selectedcolor"));
            outcome = self.tools(&mut cols[1], env, clipboard);
            self.previews(&mut cols[2], env, &t("settings.themeeditor.preview"));
        });
        outcome = self.dialogs(ui, env).max_outcome(outcome);
        outcome
    }

    fn color_list(&mut self, ui: &mut Ui, title: &str) {
        titled_divider(ui, title);
        let mut selected = self.selected;
        for configurable in self.preview.configurable_colors() {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, color(configurable.color));
                ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Inside);
                let is_selected = configurable.uid == self.selected;
                if ui.selectable_label(is_selected, configurable.name).clicked() {
                    selected = configurable.uid;
                }
            });
        }
        if selected != self.selected {
            self.selected = selected;
            self.sync_picker();
        }
    }

    fn tools(&mut self, ui: &mut Ui, env: &EditorEnv, clipboard: &mut dyn TextClipboard) -> EditorOutcome {
        let t = |key: &str| env.i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned());
        let mut outcome = EditorOutcome::None;
        titled_divider(ui, &t("settings.themeeditor.tools"));
        ui.horizontal(|ui| {
            let label = ui.label(t("settings.themeeditor.name_colon"));
            let mut name = self.name.clone();
            let response = ui.add(TextEdit::singleline(&mut name).char_limit(NAME_LIMIT)).labelled_by(label.id);
            if response.changed() {
                self.set_name(&name);
            }
        });
        let width = ui.available_width();
        let button = |ui: &mut Ui, text: String| ui.add_sized([width, 24.0], egui::Button::new(text)).clicked();
        if button(ui, t("settings.themeeditor.selectpreset")) {
            self.dialog = Some(Dialog::Preset(0));
        }
        if button(ui, t("settings.themeeditor.save")) {
            self.save();
            outcome = EditorOutcome::Saved;
        }
        if button(ui, t("settings.themeeditor.copy_theme_string")) {
            self.export(clipboard);
        }
        if button(ui, t("settings.themeeditor.paste_theme_string")) {
            self.import(clipboard);
        }
        titled_divider(ui, &t("settings.themeeditor.color"));
        if button(ui, t("settings.themeeditor.reset_color")) {
            self.reset_selected_color();
        }
        self.picker(ui, &t("settings.themeeditor.hex_colon"));
        outcome
    }

    fn picker(&mut self, ui: &mut Ui, hex_label: &str) {
        ui.horizontal(|ui| {
            let label = ui.label(hex_label);
            let id = ui.make_persistent_id("hex-field");
            let focused = ui.memory(|m| m.has_focus(id));
            if !focused {
                self.hex = hex_text(self.selected_color());
            }
            let response = ui.add(TextEdit::singleline(&mut self.hex).id(id).desired_width(80.0)).labelled_by(label.id);
            if response.lost_focus() {
                match parse_hex(&self.hex) {
                    Some(c) if c != self.selected_color() => {
                        self.set_selected_color(c);
                        self.hsb = rgb_to_hsb(c);
                    }
                    _ => self.hex = hex_text(self.selected_color()),
                }
            }
        });
        let [hue, saturation, brightness] = self.hsb;
        let mut changed = None;
        ui.horizontal(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(CHOOSER_SIZE), Sense::click_and_drag());
            paint_square(ui, rect, hue);
            if let Some(p) = response.interact_pointer_pos() {
                let s = ((p.x - rect.min.x) / (CHOOSER_SIZE - 1.0)).clamp(0.0, 1.0);
                let b = (1.0 - (p.y - rect.min.y) / (CHOOSER_SIZE - 1.0)).clamp(0.0, 1.0);
                changed = Some([hue, s, b]);
            }
            let cursor = Pos2::new(
                rect.min.x + saturation * (CHOOSER_SIZE - 1.0),
                rect.min.y + (1.0 - brightness) * (CHOOSER_SIZE - 1.0),
            );
            let stroke = Stroke::new(1.0, Color32::WHITE);
            ui.painter().line_segment([cursor - Vec2::new(8.0, 0.0), cursor + Vec2::new(8.0, 0.0)], stroke);
            ui.painter().line_segment([cursor - Vec2::new(0.0, 8.0), cursor + Vec2::new(0.0, 8.0)], stroke);

            let (bar, response) = ui.allocate_exact_size(Vec2::new(BAR_WIDTH, CHOOSER_SIZE), Sense::click_and_drag());
            paint_hue_bar(ui, bar);
            if let Some(p) = response.interact_pointer_pos() {
                let h = (1.0 - (p.y - bar.min.y) / CHOOSER_SIZE).clamp(0.0, 1.0);
                changed = Some([h, saturation, brightness]);
            }
            let y = bar.min.y + CHOOSER_SIZE * (1.0 - hue);
            ui.painter()
                .line_segment([Pos2::new(bar.min.x, y), Pos2::new(bar.max.x, y)], Stroke::new(1.0, Color32::WHITE));
        });
        if let Some([h, s, b]) = changed {
            self.hsb = [h, s, b];
            self.set_selected_color(hsb_to_rgb(h, s, b));
        }
    }

    fn previews(&mut self, ui: &mut Ui, env: &EditorEnv, title: &str) {
        titled_divider(ui, title);
        ScrollArea::vertical().id_salt("theme-previews").auto_shrink([false, false]).show(ui, |ui| {
            for (index, model) in self.previews.iter().enumerate() {
                let view = build_view(model, &ViewContext { i18n: env.i18n, theme: self.preview.theme() });
                let params = FrameParams {
                    view: &view,
                    i18n: env.i18n,
                    icons: env.icons,
                    update_available: false,
                    opacity: 1.0,
                    time_secs: 0.0,
                    interactive: false,
                };
                let origin = ui.cursor().min;
                let area = Rect::from_min_size(origin, Vec2::new(ui.available_width(), 1200.0));
                let mut child = ui.new_child(UiBuilder::new().id_salt(("preview", index)).max_rect(area));
                let size = draw_main_window(&mut child, &params).size;
                ui.allocate_space(size);
                ui.add_space(10.0);
            }
        });
    }

    fn dialogs(&mut self, ui: &mut Ui, env: &EditorEnv) -> DialogResult {
        let t = |key: &str| env.i18n.get(key, &[]).unwrap_or_else(|_| key.to_owned());
        let Some(dialog) = self.dialog.clone() else { return DialogResult::default() };
        let mut result = DialogResult::default();
        let mut close_dialog = false;
        egui::Modal::new(egui::Id::unique("theme-editor-dialog")).show(ui.ctx(), |ui| match dialog {
            Dialog::Preset(mut choice) => {
                ui.heading(t("settings.themeeditor.selectpreset"));
                ui.label(t("settings.themeeditor.any_unsaved_changes_will_be_lost"));
                for (i, theme) in env.standard_themes.iter().enumerate() {
                    if ui.selectable_label(choice == i, &theme.name).clicked() {
                        choice = i;
                    }
                }
                self.dialog = Some(Dialog::Preset(choice));
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        if let Some(theme) = env.standard_themes.get(choice) {
                            self.preview.set_from_theme(theme, false);
                            self.sync_picker();
                        }
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            }
            Dialog::NotAThemeString => {
                ui.label(t("settings.themeeditor.clipboard_does_not_contain_a_theme_string"));
                close_dialog = ui.button("OK").clicked();
            }
            Dialog::UnsavedChanges => {
                ui.heading(t("settings.themeeditor.unsaved_changes"));
                ui.label(t("settings.themeeditor.do_you_want_to_save"));
                ui.horizontal(|ui| {
                    if ui.button("Yes").clicked() {
                        self.save();
                        result = DialogResult { saved: true, close: true };
                        close_dialog = true;
                    }
                    if ui.button("No").clicked() {
                        result.close = true;
                        close_dialog = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_dialog = true;
                    }
                });
            }
        });
        if close_dialog {
            self.dialog = None;
        }
        result
    }
}

#[derive(Default)]
struct DialogResult {
    saved: bool,
    close: bool,
}

impl DialogResult {
    fn max_outcome(self, outcome: EditorOutcome) -> EditorOutcome {
        if self.close && self.saved {
            EditorOutcome::SavedAndClose
        } else if self.close {
            EditorOutcome::Close
        } else if self.saved {
            EditorOutcome::Saved
        } else {
            outcome
        }
    }
}

fn paint_square(ui: &Ui, rect: Rect, hue: f32) {
    let pure = color(hsb_to_rgb(hue, 1.0, 1.0));
    let mut mesh = Mesh::default();
    let corners = [
        (rect.left_top(), Color32::WHITE),
        (rect.right_top(), pure),
        (rect.right_bottom(), Color32::BLACK),
        (rect.left_bottom(), Color32::BLACK),
    ];
    for (pos, c) in corners {
        mesh.colored_vertex(pos, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(mesh));
}

fn paint_hue_bar(ui: &Ui, rect: Rect) {
    let mut mesh = Mesh::default();
    const STOPS: usize = 6;
    for i in 0..=STOPS {
        let t = i as f32 / STOPS as f32;
        let c = color(hsb_to_rgb(1.0 - t, 1.0, 1.0));
        let y = rect.min.y + t * rect.height();
        mesh.colored_vertex(Pos2::new(rect.min.x, y), c);
        mesh.colored_vertex(Pos2::new(rect.max.x, y), c);
        if i > 0 {
            let base = (i as u32 - 1) * 2;
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
}

/// Title bar text of the window.
pub fn title(i18n: &I18n) -> String {
    i18n.get("settings.themeeditor.themeeditor", &[]).unwrap_or_else(|_| "Theme editor".to_owned())
}

#[cfg(test)]
mod tests;
