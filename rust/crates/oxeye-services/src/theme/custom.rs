use super::{rgb, serializer, Rgba, Theme};

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigurableColor {
    pub uid: char,
    pub name: &'static str,
    pub color: Rgba,
}

/// `(uid, display name)` in `CustomTheme` declaration order, which is also the serialization order.
const CONFIGURABLE: [(char, &str); 17] = [
    ('a', "Title bar"),
    ('b', "Header background"),
    ('c', "Result background"),
    ('d', "Throws background"),
    ('e', "Dividers"),
    ('f', "Header Dividers"),
    ('h', "Text"),
    ('n', "Title text"),
    ('k', "Throws text"),
    ('i', "Divine text"),
    ('j', "Version text"),
    ('o', "Header text"),
    ('l', "Subpixel +"),
    ('m', "Subpixel -"),
    ('r', "Certainty 100%"),
    ('q', "Certainty 50%"),
    ('p', "Certainty 0%"),
];

const DEFAULT_STRONG: Rgba = rgb(0x2D3238);
const DEFAULT_SLIGHTLY_STRONG: Rgba = rgb(0x31353A);
const DEFAULT_SATURATED: Rgba = rgb(0x57EBA3);

/// A user-editable theme. `slightly_strong` and `saturated` follow the header colour (`b`) by a fixed offset.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomTheme {
    theme: Theme,
    theme_string: String,
}

fn clamp_channel(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

fn offset(base: Rgba, default: Rgba, default_base: Rgba) -> Rgba {
    let shift = |b: u8, d: u8, db: u8| clamp_channel(b as i32 + (d as i32 - db as i32));
    Rgba::rgb(
        shift(base.r, default.r, default_base.r),
        shift(base.g, default.g, default_base.g),
        shift(base.b, default.b, default_base.b),
    )
}

impl CustomTheme {
    /// `new CustomTheme()`.
    pub fn temporary() -> Self {
        Self::unloaded("temp".to_owned(), String::new(), 0)
    }

    /// `new CustomTheme(name, themeString, uid)` followed by Java's lazy `loadTheme`: an unparsable
    /// string leaves the default colours and keeps the string as it was.
    pub fn new(name: &str, theme_string: &str, uid: i32) -> Self {
        let mut theme = Self::unloaded(name.to_owned(), theme_string.to_owned(), uid);
        if let Some(parsed) = serializer::deserialize(theme_string) {
            theme.set_from_theme(&parsed.theme, false);
        }
        theme
    }

    pub(crate) fn unloaded(name: String, theme_string: String, uid: i32) -> Self {
        let theme = Theme {
            uid,
            name,
            strongest: rgb(0x1C1C27),
            strong: DEFAULT_STRONG,
            slightly_weak: rgb(0x2B2D44),
            neutral: rgb(0x28293D),
            divider: rgb(0x212130),
            divider_dark: rgb(0x1C1C27),
            text_slightly_weak: Rgba::WHITE,
            text_title: Rgba::WHITE,
            text_neutral: rgb(0xC0C0C0),
            text_slightly_strong: rgb(0xE5E5E5),
            text_weak: rgb(0x808080),
            text_header: rgb(0xE5E5E5),
            positive: rgb(0x75CC6C),
            negative: rgb(0xCC6E72),
            gradient_100: rgb(0x00CE29),
            gradient_50: rgb(0xFFFF00),
            gradient_0: rgb(0xFF0000),
            slightly_strong: DEFAULT_SLIGHTLY_STRONG,
            saturated: DEFAULT_SATURATED,
            exit_button_hover: rgb(0xF04747),
        };
        Self { theme, theme_string }
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn uid(&self) -> i32 {
        self.theme.uid
    }

    pub fn name(&self) -> &str {
        &self.theme.name
    }

    pub fn set_name(&mut self, name: &str) {
        self.theme.name = name.to_owned();
    }

    pub fn theme_string(&self) -> &str {
        &self.theme_string
    }

    pub fn configurable_colors(&self) -> Vec<ConfigurableColor> {
        CONFIGURABLE
            .iter()
            .map(|&(uid, name)| ConfigurableColor { uid, name, color: self.color(uid).expect("configurable uid") })
            .collect()
    }

    pub fn color(&self, uid: char) -> Option<Rgba> {
        let t = &self.theme;
        Some(match uid {
            'a' => t.strongest,
            'b' => t.strong,
            'c' => t.slightly_weak,
            'd' => t.neutral,
            'e' => t.divider,
            'f' => t.divider_dark,
            'h' => t.text_slightly_weak,
            'n' => t.text_title,
            'k' => t.text_neutral,
            'i' => t.text_slightly_strong,
            'j' => t.text_weak,
            'o' => t.text_header,
            'l' => t.positive,
            'm' => t.negative,
            'r' => t.gradient_100,
            'q' => t.gradient_50,
            'p' => t.gradient_0,
            _ => return None,
        })
    }

    /// Sets one configurable colour without touching the stored theme string; returns false for unknown uids.
    pub(crate) fn set_color_raw(&mut self, uid: char, c: Rgba) -> bool {
        let t = &mut self.theme;
        match uid {
            'a' => t.strongest = c,
            'b' => {
                t.strong = c;
                t.slightly_strong = offset(c, DEFAULT_SLIGHTLY_STRONG, DEFAULT_STRONG);
                t.saturated = offset(c, DEFAULT_SATURATED, DEFAULT_STRONG);
            }
            'c' => t.slightly_weak = c,
            'd' => t.neutral = c,
            'e' => t.divider = c,
            'f' => t.divider_dark = c,
            'h' => t.text_slightly_weak = c,
            'n' => t.text_title = c,
            'k' => t.text_neutral = c,
            'i' => t.text_slightly_strong = c,
            'j' => t.text_weak = c,
            'o' => t.text_header = c,
            'l' => t.positive = c,
            'm' => t.negative = c,
            'r' => t.gradient_100 = c,
            'q' => t.gradient_50 = c,
            'p' => t.gradient_0 = c,
            _ => return false,
        }
        true
    }

    /// Edits one colour as the theme editor does and refreshes the stored string.
    pub fn set_color(&mut self, uid: char, color: Rgba) -> bool {
        let known = self.set_color_raw(uid, color);
        if known {
            self.refresh_theme_string();
        }
        known
    }

    fn refresh_theme_string(&mut self) {
        let serialized = serializer::serialize(self);
        if self.theme_string != serialized {
            self.theme_string = serialized;
        }
    }

    pub fn set_from_theme(&mut self, other: &Theme, copy_name: bool) {
        let t = &mut self.theme;
        t.strongest = other.strongest;
        t.slightly_weak = other.slightly_weak;
        t.neutral = other.neutral;
        t.divider = other.divider;
        t.divider_dark = other.divider_dark;
        t.exit_button_hover = other.exit_button_hover;
        t.text_slightly_weak = other.text_slightly_weak;
        t.text_slightly_strong = other.text_slightly_strong;
        t.text_weak = other.text_weak;
        t.text_neutral = other.text_neutral;
        t.text_header = other.text_header;
        t.positive = other.positive;
        t.negative = other.negative;
        t.text_title = other.text_title;
        t.gradient_100 = other.gradient_100;
        t.gradient_50 = other.gradient_50;
        t.gradient_0 = other.gradient_0;
        self.set_color_raw('b', other.strong);
        self.refresh_theme_string();
        if copy_name {
            self.theme.name = other.name.clone();
        }
    }

    /// Same configurable colours and name (ignores uid and derived colours).
    pub fn is_equivalent_to(&self, other: &CustomTheme) -> bool {
        self.theme.name == other.theme.name && self.configurable_colors() == other.configurable_colors()
    }
}
