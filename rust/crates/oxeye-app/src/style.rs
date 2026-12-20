//! Gives the secondary windows the colours of the active theme, like Java's themed frames.

use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};
use oxeye_services::theme::Theme;

use crate::ui::color;

pub fn apply_theme(style: &mut egui::Style, theme: &Theme) {
    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = color(theme.neutral);
    v.window_fill = color(theme.neutral);
    v.extreme_bg_color = color(theme.strong);
    v.faint_bg_color = color(theme.slightly_weak);
    v.override_text_color = Some(color(theme.text_neutral));
    v.hyperlink_color = color(theme.saturated);
    v.selection.bg_fill = color(theme.saturated).gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, color(theme.text_title));
    v.window_stroke = Stroke::new(1.0, color(theme.divider_dark));

    let widgets = &mut v.widgets;
    widgets.noninteractive.bg_fill = color(theme.neutral);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, color(theme.divider));
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, color(theme.text_neutral));
    for (state, fill) in [
        (&mut widgets.inactive, theme.strongest),
        (&mut widgets.hovered, theme.divider),
        (&mut widgets.active, theme.slightly_strong),
        (&mut widgets.open, theme.slightly_strong),
    ] {
        state.bg_fill = color(fill);
        state.weak_bg_fill = color(fill);
        state.bg_stroke = Stroke::new(1.0, color(theme.divider_dark));
        state.fg_stroke = Stroke::new(1.0, color(theme.text_title));
    }
    widgets.hovered.fg_stroke = Stroke::new(1.5, color(theme.text_title));

    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(16.0));
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
}

pub fn weak_text(theme: &Theme) -> Color32 {
    color(theme.text_weak)
}
