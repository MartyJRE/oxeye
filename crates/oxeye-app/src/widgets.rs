//! The building blocks of the preference windows: the Swing `CheckboxPanel`, `RadioButtonPanel`,
//! `FloatPreferencePanel` and `TitledDivider` equivalents.

use eframe::egui::{self, Align, Align2, Id, Key, Label, Layout, RichText, TextEdit, Ui};

/// Min, max and the way a number is shown. The arrow keys step by `step`: the minimum like Java's spinner, or the
/// last shown digit when the minimum is not a usable step.
#[derive(Debug, Clone, Copy)]
pub struct NumberSpec {
    pub min: f64,
    pub max: f64,
    pub decimals: usize,
    pub step: f64,
    pub width: f32,
}

impl NumberSpec {
    pub fn new(min: f64, max: f64, decimals: usize) -> Self {
        let step = if min > 0.0 { min } else { 10f64.powi(-(decimals as i32)) };
        Self { min, max, decimals, step, width: 80.0 }
    }

    /// A whole number, stepped by one.
    pub fn whole(min: i32, max: i32) -> Self {
        Self { step: 1.0, ..Self::new(f64::from(min), f64::from(max), 0) }
    }

    pub fn wide(mut self) -> Self {
        self.width = 130.0;
        self
    }

    pub fn clamp(&self, value: f64) -> f64 {
        round_to(value.clamp(self.min, self.max), self.decimals)
    }
}

/// `new DecimalFormat("#.##")`: no trailing zeros.
pub fn format_number(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text };
    if text == "-0" {
        "0".to_owned()
    } else {
        text
    }
}

pub fn round_to(value: f64, decimals: usize) -> f64 {
    format!("{value:.decimals$}").parse().unwrap_or(value)
}

pub fn parse_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// A number the user types. It commits on Enter or when focus leaves, clamped like Java's `DecimalTextField`;
/// the arrow keys step it while it has focus. Returns whether `value` changed.
pub fn number_field(ui: &mut Ui, id: Id, label: Id, value: &mut f64, spec: NumberSpec) -> bool {
    let buffer_id = id.with("buffer");
    let focused_before = ui.memory(|m| m.has_focus(id));
    let mut text = if focused_before {
        ui.data(|d| d.get_temp::<String>(buffer_id)).unwrap_or_else(|| format_number(*value, spec.decimals))
    } else {
        format_number(*value, spec.decimals)
    };
    let response = ui
        .add(TextEdit::singleline(&mut text).id(id).desired_width(spec.width).align(Align2::RIGHT_CENTER))
        .labelled_by(label);
    let mut changed = false;
    if response.has_focus() {
        let step = ui.input(|i| i.key_pressed(Key::ArrowUp) as i8 - i.key_pressed(Key::ArrowDown) as i8);
        if step != 0 {
            let current = parse_number(&text).unwrap_or(*value);
            let stepped = spec.clamp(current + f64::from(step) * spec.step);
            text = format_number(stepped, spec.decimals);
            changed |= commit(value, stepped);
        }
        ui.data_mut(|d| d.insert_temp(buffer_id, text.clone()));
    }
    if response.lost_focus() {
        if let Some(parsed) = parse_number(&text) {
            changed |= commit(value, spec.clamp(parsed));
        }
        ui.data_mut(|d| d.remove::<String>(buffer_id));
    }
    changed
}

fn commit(value: &mut f64, new: f64) -> bool {
    let differs = *value != new;
    *value = new;
    differs
}

/// [`number_field`] for `f32` preferences, which Java stores as floats.
pub fn number_field_f32(ui: &mut Ui, id: Id, label: Id, value: &mut f32, spec: NumberSpec) -> bool {
    let mut wide = f64::from(*value);
    if number_field(ui, id, label, &mut wide, spec) && wide as f32 != *value {
        *value = wide as f32;
        return true;
    }
    false
}

const ROW_HEIGHT: f32 = 26.0;
/// Rows stop growing here, so a control stays near its description in a wide window.
const MAX_ROW_WIDTH: f32 = 470.0;

/// A wrapping description on the left and a control of known width on the right.
pub fn labeled(ui: &mut Ui, text: &str, enabled: bool, control_width: f32, control: impl FnOnce(&mut Ui, Id)) {
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            let row_width = ui.available_width().min(MAX_ROW_WIDTH);
            let label_width = (row_width - control_width - ui.spacing().item_spacing.x).max(60.0);
            let label = ui
                .allocate_ui_with_layout(
                    egui::vec2(label_width, ROW_HEIGHT),
                    Layout::left_to_right(Align::Center).with_main_wrap(true),
                    |ui| {
                        ui.set_width(label_width);
                        ui.add(Label::new(text).wrap()).id
                    },
                )
                .inner;
            ui.allocate_ui_with_layout(
                egui::vec2(control_width, ROW_HEIGHT),
                Layout::right_to_left(Align::Center),
                |ui| control(ui, label),
            );
        });
    });
}

pub fn float_row(ui: &mut Ui, text: &str, value: &mut f32, spec: NumberSpec, enabled: bool) -> bool {
    let id = ui.make_persistent_id(text);
    let mut changed = false;
    labeled(ui, text, enabled, spec.width + 12.0, |ui, label| changed = number_field_f32(ui, id, label, value, spec));
    changed
}

pub fn double_row(ui: &mut Ui, text: &str, value: &mut f64, spec: NumberSpec, enabled: bool) -> bool {
    let id = ui.make_persistent_id(text);
    let mut changed = false;
    labeled(ui, text, enabled, spec.width + 12.0, |ui, label| changed = number_field(ui, id, label, value, spec));
    changed
}

/// A whole-number preference between `min` and `max`.
pub fn int_row(ui: &mut Ui, text: &str, value: &mut i32, min: i32, max: i32, enabled: bool) -> bool {
    let id = ui.make_persistent_id(text);
    let spec = NumberSpec::whole(min, max);
    let mut changed = false;
    labeled(ui, text, enabled, spec.width + 12.0, |ui, label| {
        let mut wide = f64::from(*value);
        if number_field(ui, id, label, &mut wide, spec) && wide as i32 != *value {
            *value = wide as i32;
            changed = true;
        }
    });
    changed
}

pub fn checkbox_row(ui: &mut Ui, text: &str, value: &mut bool, enabled: bool, wiki: Option<&str>) {
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(value, text);
            if let Some(url) = wiki {
                ui.hyperlink_to("?", url);
            }
        });
    });
}

/// A "?" that explains the control before it while the mouse is over it.
pub fn hint(ui: &mut Ui, text: &str) {
    let mark = RichText::new("?").color(ui.visuals().hyperlink_color).strong();
    ui.add(Label::new(mark).selectable(false).sense(egui::Sense::hover()))
        .on_hover_ui(|ui| {
            ui.set_max_width(360.0);
            ui.label(text);
        })
        .on_hover_cursor(egui::CursorIcon::Help);
}

pub fn checkbox_with_hint(ui: &mut Ui, text: &str, value: &mut bool, enabled: bool, explanation: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(enabled, |ui| ui.checkbox(value, text));
        hint(ui, explanation);
    });
}

/// `RadioButtonPanel`: a description over a group of choices, side by side unless `vertical`.
pub fn radio_row<T: PartialEq + Copy>(
    ui: &mut Ui,
    title: &str,
    value: &mut T,
    choices: &[(T, String)],
    vertical: bool,
    enabled: bool,
) {
    ui.add_enabled_ui(enabled, |ui| {
        ui.vertical(|ui| {
            ui.add(Label::new(title).wrap());
            let mut show = |ui: &mut Ui| {
                for (choice, label) in choices {
                    ui.radio_value(value, *choice, label);
                }
            };
            if vertical {
                show(ui);
            } else {
                ui.horizontal_wrapped(show);
            }
        });
    });
}

/// A heading with a line running to the right edge, over a group of settings.
pub fn titled_divider(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong().size(14.0));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().hline(rect.x_range(), rect.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
    });
}

/// An explanation in the small text of the Swing panels.
pub fn explanation(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(Label::new(RichText::new(text).size(12.0).weak()).wrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_shown_like_a_decimal_format() {
        assert_eq!(format_number(0.1, 4), "0.1");
        assert_eq!(format_number(16384.0, 0), "16384");
        assert_eq!(format_number(0.012727597, 10), "0.012727597");
        assert_eq!(format_number(-0.00001, 4), "0");
        assert_eq!(format_number(30.0, 4), "30");
    }

    #[test]
    fn the_arrow_keys_step_by_a_positive_amount() {
        assert_eq!(NumberSpec::whole(1024, 65535).step, 1.0);
        assert_eq!(NumberSpec::whole(2, 100).step, 1.0);
        assert_eq!(NumberSpec::new(0.001, 1.0, 4).step, 0.001);
        assert_eq!(NumberSpec::new(-1.0, 1.0, 4).step, 0.0001);
        assert_eq!(NumberSpec::new(0.0, 0.7, 2).step, 0.01);
    }

    #[test]
    fn committed_values_are_clamped_and_rounded() {
        let spec = NumberSpec::new(0.001, 1.0, 4);
        assert_eq!(spec.clamp(5.0), 1.0);
        assert_eq!(spec.clamp(0.0), 0.001);
        assert_eq!(spec.clamp(0.123456), 0.1235);
        assert_eq!(parse_number(" 0,5 "), Some(0.5));
        assert_eq!(parse_number("abc"), None);
    }
}
