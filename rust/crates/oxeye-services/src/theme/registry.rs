use super::{standard_themes, CustomTheme, Theme};

/// The fallback for unknown uids.
pub const DARK_THEME_UID: i32 = 1;

/// `Theme`'s static registry: standard themes plus the user's custom ones, which get uids -1, -2, ... in load order.
#[derive(Debug, Clone)]
pub struct ThemeRegistry {
    standard: Vec<Theme>,
    custom: Vec<CustomTheme>,
    next_custom_uid: i32,
}

/// `String.split(regex)` for a single-char separator: trailing empty strings are dropped, and `""` yields `[""]`.
fn java_split(s: &str, sep: char) -> Vec<&str> {
    let mut parts: Vec<&str> = s.split(sep).collect();
    while parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    if parts.len() == 1 && parts[0].is_empty() && !s.is_empty() {
        parts.clear();
    }
    parts
}

impl ThemeRegistry {
    /// `Theme.loadThemes` with the `custom_themes_names` and `custom_themes` preference values.
    ///
    /// Java splits `""` into `[""]`, so empty preferences still produce one custom theme with an empty
    /// name and an empty (default colours) theme string. That is kept here for compatibility.
    pub fn load(custom_names: &str, custom_theme_strings: &str) -> Self {
        let mut registry = Self { standard: standard_themes(), custom: Vec::new(), next_custom_uid: -1 };
        let names = java_split(custom_names, '.');
        for (i, theme_string) in java_split(custom_theme_strings, '.').into_iter().enumerate() {
            let name = names.get(i).copied().unwrap_or("Custom theme");
            registry.add_custom(CustomTheme::new(name, theme_string, registry.next_custom_uid));
        }
        registry
    }

    fn add_custom(&mut self, theme: CustomTheme) {
        self.next_custom_uid -= 1;
        self.custom.push(theme);
    }

    pub fn standard_themes(&self) -> &[Theme] {
        &self.standard
    }

    pub fn custom_themes(&self) -> &[CustomTheme] {
        &self.custom
    }

    fn dark(&self) -> &Theme {
        self.standard.iter().find(|t| t.uid == DARK_THEME_UID).expect("dark theme")
    }

    /// `Theme.get(uid)`.
    pub fn get(&self, uid: i32) -> &Theme {
        self.standard
            .iter()
            .find(|t| t.uid == uid)
            .or_else(|| self.custom.iter().map(CustomTheme::theme).find(|t| t.uid == uid))
            .unwrap_or_else(|| self.dark())
    }

    /// `Theme.getCustomTheme(uid)`: `None` for standard and unknown uids.
    pub fn get_custom(&self, uid: i32) -> Option<&CustomTheme> {
        self.custom.iter().find(|t| t.uid() == uid)
    }

    pub fn get_custom_mut(&mut self, uid: i32) -> Option<&mut CustomTheme> {
        self.custom.iter_mut().find(|t| t.uid() == uid)
    }

    /// `Theme.createCustomTheme`: a copy of the dark theme named "New theme". Returns its uid.
    pub fn create_custom_theme(&mut self) -> i32 {
        let mut theme = CustomTheme::new("New theme", "", self.next_custom_uid);
        let dark = self.dark().clone();
        theme.set_from_theme(&dark, false);
        let uid = theme.uid();
        self.add_custom(theme);
        uid
    }

    /// `Theme.deleteCustomTheme` without the style manager part: if the deleted theme is the active one the caller
    /// must switch to [`DARK_THEME_UID`].
    pub fn delete_custom_theme(&mut self, uid: i32) -> bool {
        let before = self.custom.len();
        self.custom.retain(|t| t.uid() != uid);
        self.custom.len() != before
    }

    /// Values for the `custom_themes_names` and `custom_themes` preferences. Dots are stripped from names
    /// because they separate entries.
    pub fn serialize_custom_themes(&self) -> (String, String) {
        let names: Vec<String> = self.custom.iter().map(|c| c.name().replace('.', "")).collect();
        let strings: Vec<&str> = self.custom.iter().map(CustomTheme::theme_string).collect();
        (names.join("."), strings.join("."))
    }
}
