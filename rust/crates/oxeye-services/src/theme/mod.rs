//! GUI-toolkit-neutral port of `gui/style/theme/` and `gui/themeeditor/ThemeSerializer`.
//!
//! Java wires colours together with observables; here a [`Theme`] is plain data and
//! [`CustomTheme`] recomputes the two derived colours when its header colour changes.

mod color;
mod color_map;
mod custom;
mod registry;
mod serializer;
mod standard;

pub use color::{rgb, Rgba};
pub use color_map::{hsb_to_rgb, rgb_to_hsb, ColorMap};
pub use custom::{ConfigurableColor, CustomTheme};
pub use registry::{ThemeRegistry, DARK_THEME_UID};
pub use serializer::{deserialize, deserialize_color, serialize, serialize_color, InvalidColorString};
pub use standard::standard_themes;

/// All colours of a theme. Field names drop the Java `COLOR_`/`TEXT_COLOR_` prefixes; `text_*` are the
/// `TEXT_COLOR_*` ones.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub uid: i32,
    pub name: String,
    /// Title bar.
    pub strongest: Rgba,
    /// Header background (`CurrentTheme.COLOR_HEADER`).
    pub strong: Rgba,
    pub slightly_strong: Rgba,
    pub neutral: Rgba,
    pub slightly_weak: Rgba,
    pub divider: Rgba,
    pub divider_dark: Rgba,
    pub exit_button_hover: Rgba,
    pub text_slightly_weak: Rgba,
    pub text_slightly_strong: Rgba,
    pub text_neutral: Rgba,
    pub text_weak: Rgba,
    pub text_header: Rgba,
    pub text_title: Rgba,
    pub saturated: Rgba,
    pub positive: Rgba,
    pub negative: Rgba,
    pub gradient_0: Rgba,
    pub gradient_50: Rgba,
    pub gradient_100: Rgba,
}

impl Theme {
    /// `CurrentTheme.CERTAINTY_COLOR_MAP`.
    pub fn certainty_color_map(&self) -> ColorMap {
        ColorMap::new(vec![self.gradient_0, self.gradient_50, self.gradient_100])
    }
}

#[cfg(test)]
mod tests;
