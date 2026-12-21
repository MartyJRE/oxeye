//! Gives the secondary windows the colours of the active theme, like Java's themed frames.

use eframe::egui::{self, Color32, FontId, Stroke, TextStyle};
use oxeye_services::theme::Theme;

use crate::ui::color;

/// WCAG contrast ratio, from 1 (the same) to 21 (black on white).
fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |c: Color32| {
        let c = egui::Rgba::from(c);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
    };
    let (a, b) = (luminance(a), luminance(b));
    a.max(b) / a.min(b)
}

/// The least contrast text may have here. The themes are made for the main window, where every surface has its own text
/// colour, so not every combination these windows need is readable.
const READABLE: f32 = 3.5;

fn readable(preferred: Color32, fallback: Color32, against: Color32) -> Color32 {
    if contrast(preferred, against) >= READABLE {
        preferred
    } else {
        fallback
    }
}

pub fn apply_theme(style: &mut egui::Style, theme: &Theme) {
    let v = &mut style.visuals;
    let background = color(theme.neutral);
    let text = color(theme.text_neutral);
    // A surface that body text is readable on, or else the background slightly shaded towards the text.
    let surface = |preferred, shade| readable(color(preferred), background.lerp_to_gamma(text, shade), text);
    let title = readable(color(theme.text_title), text, background);
    v.dark_mode = true;
    v.panel_fill = color(theme.neutral);
    v.window_fill = color(theme.neutral);
    v.extreme_bg_color = surface(theme.strong, 0.06);
    v.faint_bg_color = color(theme.slightly_weak);
    v.override_text_color = Some(color(theme.text_neutral));
    v.hyperlink_color = readable(color(theme.saturated), text, background);
    v.weak_text_color = Some(color(theme.text_neutral).gamma_multiply(0.75));
    v.error_fg_color = Color32::from_rgb(0xCC, 0x6E, 0x72);
    v.selection.bg_fill = color(theme.saturated).gamma_multiply(0.45);
    v.selection.stroke = Stroke::new(1.0, title);
    v.window_stroke = Stroke::new(1.0, color(theme.divider_dark));

    let widgets = &mut v.widgets;
    widgets.noninteractive.bg_fill = color(theme.neutral);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, color(theme.divider));
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, color(theme.text_neutral));
    for (state, fill) in [
        (&mut widgets.inactive, surface(theme.strongest, 0.1)),
        (&mut widgets.hovered, surface(theme.divider, 0.18)),
        (&mut widgets.active, surface(theme.slightly_strong, 0.25)),
        (&mut widgets.open, surface(theme.slightly_strong, 0.25)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0, color(theme.divider_dark));
        state.fg_stroke = Stroke::new(1.0, readable(title, text, fill));
    }
    widgets.hovered.fg_stroke.width = 1.5;
    // Headings are drawn in the active colour, on the background.
    widgets.active.fg_stroke.color = title;
    // Some themes fill controls in nearly the background colour, so the outline has to show them.
    widgets.inactive.bg_stroke = Stroke::new(1.0, text.gamma_multiply(0.35));
    widgets.hovered.bg_stroke = Stroke::new(1.0, text.gamma_multiply(0.7));

    style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(16.0));
    style.spacing.item_spacing = egui::vec2(8.0, 5.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.button_padding = egui::vec2(10.0, 4.0);
}

pub fn weak_text(theme: &Theme) -> Color32 {
    color(theme.text_weak)
}

#[cfg(test)]
mod tests {
    use oxeye_services::theme::ThemeRegistry;

    use super::*;

    #[test]
    fn every_standard_theme_is_readable_in_the_windows() {
        for theme in ThemeRegistry::load("", "").standard_themes() {
            let mut style = egui::Style::default();
            apply_theme(&mut style, theme);
            let v = &style.visuals;
            let text = v.override_text_color.unwrap();
            for (what, foreground, background) in [
                ("text", text, v.panel_fill),
                ("heading", v.strong_text_color(), v.panel_fill),
                ("hint", v.hyperlink_color, v.panel_fill),
                ("text field", text, v.extreme_bg_color),
                ("button", text, v.widgets.inactive.weak_bg_fill),
                ("hovered button", text, v.widgets.hovered.weak_bg_fill),
                ("tick", v.widgets.inactive.fg_stroke.color, v.widgets.inactive.bg_fill),
            ] {
                let ratio = contrast(foreground, background);
                assert!(ratio >= 3.0, "{what} in {} has contrast {ratio:.1}", theme.name);
            }
        }
    }
}
