//! Port of `NinjabrainBotPreferences`: a plain struct with the Java key names as serde names.
//! Multiple-choice preferences serialize as the integer id Java stores. Persistence lives elsewhere.

use serde::{Deserialize, Serialize};

use crate::version::McVersion;

macro_rules! choice_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $id:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "i32", into = "i32")]
        pub enum $name { $($variant),+ }

        impl From<$name> for i32 {
            fn from(value: $name) -> i32 {
                match value { $($name::$variant => $id),+ }
            }
        }

        impl TryFrom<i32> for $name {
            type Error = String;
            fn try_from(id: i32) -> Result<Self, String> {
                match id {
                    $($id => Ok($name::$variant),)+
                    _ => Err(format!(concat!("invalid ", stringify!($name), " id {}"), id)),
                }
            }
        }
    };
}

choice_enum!(SizeSetting { Small = 0, Medium = 1, Large = 2 });
choice_enum!(StrongholdDisplayType { FourFour = 0, EightEight = 1, Chunk = 2 });
choice_enum!(MainViewType { Basic = 0, Detailed = 1 });
choice_enum!(AllAdvancementsToggleType { Automatic = 0, Hotkey = 1 });
choice_enum!(DefaultBoatType { Gray = 0, Blue = 1, Green = 2 });
choice_enum!(AngleAdjustmentType { Subpixel = 0, Tall = 1, Custom = 2 });
choice_enum!(AngleAdjustmentDisplayType { AngleChange = 0, Increments = 1 });
choice_enum!(
    /// `Classic` is Java's model; `Robust` tolerates a botched throw.
    StrongholdModelType { Classic = 0, Robust = 1 }
);

/// `McVersion` is stored by id (0 = pre 1.19, 1 = 1.19+).
mod mc_version_id {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::version::McVersion;

    pub fn serialize<S: Serializer>(value: &McVersion, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(match value {
            McVersion::Pre119 => 0,
            McVersion::Post119 => 1,
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<McVersion, D::Error> {
        match i32::deserialize(deserializer)? {
            0 => Ok(McVersion::Pre119),
            1 => Ok(McVersion::Post119),
            id => Err(serde::de::Error::custom(format!("invalid McVersion id {id}"))),
        }
    }
}

pub const MIN_HTTP_PORT: i32 = 1024;
pub const MAX_HTTP_PORT: i32 = 65535;

fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// Every preference of `NinjabrainBotPreferences`. Float preferences are `f32` as in Java and widen to
/// `f64` where the model uses them. Missing keys deserialize to their default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub window_x: i32,
    pub window_y: i32,
    pub theme: i32,
    pub settings_version: i32,

    pub hotkey_increment_code: i32,
    pub hotkey_increment_modifier: i32,
    pub hotkey_decrement_code: i32,
    pub hotkey_decrement_modifier: i32,
    pub hotkey_reset_code: i32,
    pub hotkey_reset_modifier: i32,
    pub hotkey_undo_code: i32,
    pub hotkey_undo_modifier: i32,
    pub hotkey_redo_code: i32,
    pub hotkey_redo_modifier: i32,
    pub hotkey_minimize_code: i32,
    pub hotkey_minimize_modifier: i32,
    pub hotkey_alt_std_code: i32,
    pub hotkey_alt_std_modifier: i32,
    pub hotkey_lock_code: i32,
    pub hotkey_lock_modifier: i32,
    pub hotkey_boat_code: i32,
    pub hotkey_boat_modifier: i32,
    pub hotkey_mod_360_code: i32,
    pub hotkey_mod_360_modifier: i32,
    pub hotkey_toggle_aa_mode_code: i32,
    pub hotkey_toggle_aa_mode_modifier: i32,
    pub hotkey_toggle_ignore_code: i32,
    pub hotkey_toggle_ignore_modifier: i32,
    pub hotkey_keep_last_code: i32,
    pub hotkey_keep_last_modifier: i32,
    pub hotkey_increment_n_code: i32,
    pub hotkey_increment_n_modifier: i32,
    pub hotkey_decrement_n_code: i32,
    pub hotkey_decrement_n_modifier: i32,
    pub hotkey_half_increment_code: i32,
    pub hotkey_half_increment_modifier: i32,
    pub hotkey_half_decrement_code: i32,
    pub hotkey_half_decrement_modifier: i32,

    /// How many steps the "+N" and "-N" hotkeys adjust by.
    pub adjustment_multiple: i32,
    pub auto_reset_minutes: i32,
    /// TCP port of the HTTP API.
    pub http_port: i32,

    pub sensitivity_manual: f32,
    pub sigma: f32,
    pub sigma_alt: f32,
    pub sigma_manual: f32,
    pub sigma_boat: f32,
    /// σ of F3+C throws measured in a tall (zoomed) game view, used while `sigma_by_view` is on.
    pub sigma_zoomed: f32,
    pub resolution_height: f32,
    pub game_fov: f32,
    #[serde(rename = "boat_error")]
    pub boat_error_limit: f32,
    pub overlay_hide_delay: f32,

    #[serde(rename = "sensitivity")]
    pub sensitivity_automatic: f64,
    pub custom_adjustment: f64,
    pub crosshair_correction: f64,

    pub check_for_updates: bool,
    pub translucent: bool,
    pub always_on_top: bool,
    pub show_nether_coords: bool,
    pub show_angle_updates: bool,
    pub show_angle_errors: bool,
    pub auto_reset: bool,
    #[serde(rename = "auto_reset_on_instance_change")]
    pub auto_reset_when_changing_instance: bool,
    pub use_adv_statistics: bool,
    pub alt_clipboard_reader: bool,
    pub use_alt_std: bool,
    #[serde(rename = "color_negative_coords")]
    pub color_code_negative_coords: bool,
    pub use_precise_angle: bool,
    pub auto_detect_game_view: bool,
    #[serde(rename = "use_obs_overlay")]
    pub use_overlay: bool,
    pub save_state: bool,
    /// Logs every input, for bug reports.
    pub debug_mode: bool,
    pub enable_http_server: bool,
    /// Lets HTTP clients run the action endpoints (reset, undo, ...), not only read the state.
    pub api_allow_control: bool,
    /// Binds the HTTP API to 127.0.0.1 instead of every interface.
    pub api_local_only: bool,
    /// Gives each F3+C throw measured in a tall game view `sigma_zoomed` instead of `sigma`.
    pub sigma_by_view: bool,
    /// Limits oxeye to what Ninjabrain Bot 1.5.2 does, for verified speedruns; see [`Preferences::effective`].
    pub verified_run_mode: bool,
    /// Turns the half-step hotkeys on.
    pub half_step_hotkeys: bool,
    /// Writes a blank overlay image while there is nothing to show (no throws, no result). Off draws the idle text.
    pub overlay_hide_when_idle: bool,
    pub overlay_auto_hide: bool,
    #[serde(rename = "overlay_lock_hide")]
    pub overlay_hide_when_locked: bool,
    pub all_advancements: bool,
    pub one_dot_twenty_plus_aa: bool,
    #[serde(rename = "mismeasure_warning_enabled")]
    pub information_mismeasure_enabled: bool,
    #[serde(rename = "direction_help_enabled")]
    pub information_direction_help_enabled: bool,
    #[serde(rename = "combined_offset_information_enabled")]
    pub information_combined_certainty_enabled: bool,
    #[serde(rename = "portal_linking_warning_enabled")]
    pub information_portal_linking_enabled: bool,

    #[serde(rename = "custom_themes")]
    pub custom_themes_string: String,
    pub custom_themes_names: String,
    #[serde(rename = "language_v2")]
    pub language: String,

    pub size: SizeSetting,
    pub stronghold_display_type: StrongholdDisplayType,
    pub view: MainViewType,
    #[serde(with = "mc_version_id")]
    pub mc_version: McVersion,
    #[serde(rename = "aa_toggle_type")]
    pub all_advancements_toggle_type: AllAdvancementsToggleType,
    pub default_boat_type: DefaultBoatType,
    pub angle_adjustment_type: AngleAdjustmentType,
    pub angle_adjustment_display_type: AngleAdjustmentDisplayType,
    pub stronghold_model: StrongholdModelType,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            window_x: 100,
            window_y: 100,
            theme: 1,
            settings_version: 3,
            hotkey_increment_code: -1,
            hotkey_increment_modifier: -1,
            hotkey_decrement_code: -1,
            hotkey_decrement_modifier: -1,
            hotkey_reset_code: -1,
            hotkey_reset_modifier: -1,
            hotkey_undo_code: -1,
            hotkey_undo_modifier: -1,
            hotkey_redo_code: -1,
            hotkey_redo_modifier: -1,
            hotkey_minimize_code: -1,
            hotkey_minimize_modifier: -1,
            hotkey_alt_std_code: -1,
            hotkey_alt_std_modifier: -1,
            hotkey_lock_code: -1,
            hotkey_lock_modifier: -1,
            hotkey_boat_code: -1,
            hotkey_boat_modifier: -1,
            hotkey_mod_360_code: -1,
            hotkey_mod_360_modifier: -1,
            hotkey_toggle_aa_mode_code: -1,
            hotkey_toggle_aa_mode_modifier: -1,
            hotkey_toggle_ignore_code: -1,
            hotkey_toggle_ignore_modifier: -1,
            hotkey_keep_last_code: -1,
            hotkey_keep_last_modifier: -1,
            hotkey_increment_n_code: -1,
            hotkey_increment_n_modifier: -1,
            hotkey_decrement_n_code: -1,
            hotkey_decrement_n_modifier: -1,
            hotkey_half_increment_code: -1,
            hotkey_half_increment_modifier: -1,
            hotkey_half_decrement_code: -1,
            hotkey_half_decrement_modifier: -1,
            adjustment_multiple: 4,
            auto_reset_minutes: 15,
            http_port: 52533,
            sensitivity_manual: 0.4341732,
            sigma: 0.1,
            sigma_alt: 0.1,
            sigma_manual: 0.03,
            sigma_boat: 0.001,
            // Measuring in a tall resolution with one-pixel steps is about as precise as community guides quote for
            // EyeZoom (0.005-0.01); the audit research used 0.007.
            sigma_zoomed: 0.007,
            resolution_height: 16384.0,
            game_fov: 30.0,
            boat_error_limit: 0.03,
            overlay_hide_delay: 30.0,
            sensitivity_automatic: f64::from(0.012727597f32),
            custom_adjustment: 0.01,
            crosshair_correction: 0.0,
            check_for_updates: true,
            translucent: false,
            always_on_top: true,
            show_nether_coords: true,
            show_angle_updates: false,
            show_angle_errors: false,
            auto_reset: false,
            auto_reset_when_changing_instance: false,
            use_adv_statistics: true,
            alt_clipboard_reader: false,
            use_alt_std: false,
            color_code_negative_coords: false,
            use_precise_angle: false,
            auto_detect_game_view: true,
            use_overlay: false,
            save_state: true,
            debug_mode: false,
            enable_http_server: false,
            api_allow_control: false,
            api_local_only: false,
            sigma_by_view: true,
            verified_run_mode: false,
            half_step_hotkeys: false,
            overlay_hide_when_idle: true,
            overlay_auto_hide: false,
            overlay_hide_when_locked: false,
            all_advancements: false,
            one_dot_twenty_plus_aa: false,
            information_mismeasure_enabled: false,
            information_direction_help_enabled: false,
            information_combined_certainty_enabled: true,
            information_portal_linking_enabled: true,
            custom_themes_string: String::new(),
            custom_themes_names: String::new(),
            language: String::new(),
            size: SizeSetting::Small,
            stronghold_display_type: StrongholdDisplayType::FourFour,
            view: MainViewType::Basic,
            mc_version: McVersion::Pre119,
            all_advancements_toggle_type: AllAdvancementsToggleType::Automatic,
            default_boat_type: DefaultBoatType::Gray,
            angle_adjustment_type: AngleAdjustmentType::Subpixel,
            angle_adjustment_display_type: AngleAdjustmentDisplayType::AngleChange,
            stronghold_model: StrongholdModelType::Robust,
        }
    }
}

impl Preferences {
    /// Applies the min/max bounds Java's `FloatPreference` and `DoublePreference` enforce on every set.
    pub fn clamped(mut self) -> Self {
        self.sensitivity_manual = clamp_f32(self.sensitivity_manual, 0.0, 1.0);
        self.sigma = clamp_f32(self.sigma, 0.001, 1.0);
        self.sigma_alt = clamp_f32(self.sigma_alt, 0.001, 1.0);
        self.sigma_manual = clamp_f32(self.sigma_manual, 0.001, 1.0);
        self.sigma_boat = clamp_f32(self.sigma_boat, 0.0001, 1.0);
        self.sigma_zoomed = clamp_f32(self.sigma_zoomed, 0.001, 1.0);
        self.resolution_height = clamp_f32(self.resolution_height, 1.0, 16384.0);
        self.game_fov = clamp_f32(self.game_fov, 1.0, 170.0);
        self.boat_error_limit = clamp_f32(self.boat_error_limit, 0.0, 0.7);
        self.adjustment_multiple = self.adjustment_multiple.clamp(2, 100);
        self.auto_reset_minutes = self.auto_reset_minutes.clamp(1, 120);
        self.http_port = self.http_port.clamp(MIN_HTTP_PORT, MAX_HTTP_PORT);
        self.overlay_hide_delay = clamp_f32(self.overlay_hide_delay, 1.0, 3600.0);
        self.sensitivity_automatic = clamp_f64(self.sensitivity_automatic, 0.0, 1.0);
        self.custom_adjustment = clamp_f64(self.custom_adjustment, 0.0, 1.0);
        self.crosshair_correction = clamp_f64(self.crosshair_correction, -1.0, 1.0);
        self
    }
}

impl Preferences {
    /// For settings written before `sigma_zoomed` existed, where a tall-resolution throw used `sigma`: when `sigma` is
    /// already as small as a zoomed measurement (the zoomed calibration's plausible range), the player has evidently
    /// calibrated it for zoomed throws, so they keep that value. Returns whether it changed anything.
    pub fn adopt_sigma_for_zoomed_throws(&mut self) -> bool {
        let (_, zoomed_max) = crate::calibration::CalibrationMethod::Zoomed.sane_range(false);
        if f64::from(self.sigma) <= zoomed_max && self.sigma_zoomed != self.sigma {
            self.sigma_zoomed = self.sigma;
            return true;
        }
        false
    }
}

/// Hotkeys that Ninjabrain Bot 1.5.2 does not have, unbound while verified-run mode is on (key prefixes).
pub const VERIFIED_RUN_DISABLED_HOTKEYS: [&str; 6] = [
    "hotkey_keep_last",
    "hotkey_increment_n",
    "hotkey_decrement_n",
    "hotkey_half_increment",
    "hotkey_half_decrement",
    "hotkey_toggle_ignore",
];

/// The FOV Ninjabrain Bot 1.5.2 assumes for the tall resolution step (`tan(15°)`).
pub const NINJABRAIN_FOV: f32 = 30.0;

impl Preferences {
    /// The preferences the calculator, the input handlers and the API act on. Outside verified-run mode these are
    /// the stored ones. In verified-run mode everything oxeye adds to Ninjabrain Bot 1.5.2's inputs or results is
    /// switched off, without touching the stored values: the classic model, no game view detection and the fixed
    /// 30° FOV, one σ per throw type, no extra hotkeys and no control API.
    pub fn effective(&self) -> Preferences {
        if !self.verified_run_mode {
            return self.clone();
        }
        let mut effective = Preferences {
            stronghold_model: StrongholdModelType::Classic,
            auto_detect_game_view: false,
            game_fov: NINJABRAIN_FOV,
            sigma_by_view: false,
            half_step_hotkeys: false,
            api_allow_control: false,
            ..self.clone()
        };
        effective.unbind_verified_run_hotkeys();
        effective
    }

    /// Keep in step with [`VERIFIED_RUN_DISABLED_HOTKEYS`]; a test checks both.
    fn unbind_verified_run_hotkeys(&mut self) {
        for (code, modifier) in [
            (&mut self.hotkey_keep_last_code, &mut self.hotkey_keep_last_modifier),
            (&mut self.hotkey_increment_n_code, &mut self.hotkey_increment_n_modifier),
            (&mut self.hotkey_decrement_n_code, &mut self.hotkey_decrement_n_modifier),
            (&mut self.hotkey_half_increment_code, &mut self.hotkey_half_increment_modifier),
            (&mut self.hotkey_half_decrement_code, &mut self.hotkey_half_decrement_modifier),
            (&mut self.hotkey_toggle_ignore_code, &mut self.hotkey_toggle_ignore_modifier),
        ] {
            (*code, *modifier) = (-1, -1);
        }
    }
}

/// The groups of preferences that the settings window shows together; each can be reset on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PreferenceSection {
    Basic,
    Advanced,
    Theme,
    /// Every hotkey, wherever its row is shown, and the settings that only affect hotkeys.
    Hotkeys,
    Overlay,
    /// The optional features' general tab: angle updates and information messages.
    Information,
    AllAdvancements,
    AngleAdjustment,
    Boat,
}

impl PreferenceSection {
    pub const ALL: [PreferenceSection; 9] = [
        PreferenceSection::Basic,
        PreferenceSection::Advanced,
        PreferenceSection::Theme,
        PreferenceSection::Hotkeys,
        PreferenceSection::Overlay,
        PreferenceSection::Information,
        PreferenceSection::AllAdvancements,
        PreferenceSection::AngleAdjustment,
        PreferenceSection::Boat,
    ];

    /// Whether the preference with this serialized key belongs to the section.
    pub fn contains(self, key: &str) -> bool {
        let keys: &[&str] = match self {
            PreferenceSection::Basic => &[
                "show_nether_coords",
                "auto_reset",
                "auto_reset_minutes",
                "auto_reset_on_instance_change",
                "always_on_top",
                "translucent",
                "check_for_updates",
                "stronghold_display_type",
                "view",
                "size",
                "mc_version",
                "verified_run_mode",
            ],
            PreferenceSection::Advanced => &[
                "sigma",
                "sigma_manual",
                "use_alt_std",
                "sigma_alt",
                "sigma_zoomed",
                "sigma_by_view",
                "stronghold_model",
                "crosshair_correction",
                "show_angle_errors",
                "color_negative_coords",
                "use_adv_statistics",
                "alt_clipboard_reader",
                "enable_http_server",
                "http_port",
                "api_allow_control",
                "api_local_only",
                "save_state",
                "debug_mode",
            ],
            PreferenceSection::Theme => &["theme"],
            PreferenceSection::Hotkeys => {
                return key.starts_with("hotkey_") || matches!(key, "adjustment_multiple" | "half_step_hotkeys");
            }
            PreferenceSection::Overlay => &[
                "use_obs_overlay",
                "overlay_hide_when_idle",
                "overlay_lock_hide",
                "overlay_auto_hide",
                "overlay_hide_delay",
            ],
            PreferenceSection::Information => &[
                "show_angle_updates",
                "mismeasure_warning_enabled",
                "direction_help_enabled",
                "combined_offset_information_enabled",
                "portal_linking_warning_enabled",
            ],
            PreferenceSection::AllAdvancements => &["all_advancements", "one_dot_twenty_plus_aa", "aa_toggle_type"],
            PreferenceSection::AngleAdjustment => &[
                "angle_adjustment_display_type",
                "angle_adjustment_type",
                "custom_adjustment",
                "resolution_height",
                "game_fov",
                "auto_detect_game_view",
            ],
            PreferenceSection::Boat => &[
                "use_precise_angle",
                "sensitivity_manual",
                "sensitivity",
                "default_boat_type",
                "boat_error",
                "sigma_boat",
            ],
        };
        keys.contains(&key)
    }
}

/// What "reset all" leaves alone: where the window is, bookkeeping, the language and the user's own themes.
pub const NEVER_RESET: [&str; 6] =
    ["window_x", "window_y", "settings_version", "language_v2", "custom_themes", "custom_themes_names"];

impl Preferences {
    /// Puts back the defaults of the preferences that `include` selects, by serialized key.
    fn reset_where(&mut self, include: impl Fn(&str) -> bool) {
        let (Ok(mut current), Ok(defaults)) =
            (serde_json::to_value(&*self), serde_json::to_value(Preferences::default()))
        else {
            return;
        };
        let (Some(current_map), Some(default_map)) = (current.as_object_mut(), defaults.as_object()) else { return };
        for (key, value) in default_map {
            if include(key) {
                current_map.insert(key.clone(), value.clone());
            }
        }
        if let Ok(reset) = serde_json::from_value::<Preferences>(current) {
            *self = reset;
        }
    }

    pub fn reset_section(&mut self, section: PreferenceSection) {
        self.reset_where(|key| section.contains(key));
    }

    /// Every preference back to its default, except [`NEVER_RESET`] and, unless `include_hotkeys`, the hotkeys.
    pub fn reset_all(&mut self, include_hotkeys: bool) {
        self.reset_where(|key| {
            !NEVER_RESET.contains(&key) && (include_hotkeys || !PreferenceSection::Hotkeys.contains(key))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_keys() -> Vec<String> {
        let defaults = serde_json::to_value(Preferences::default()).unwrap();
        defaults.as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn every_preference_is_in_exactly_one_section_or_never_reset() {
        for key in default_keys() {
            let sections: Vec<_> = PreferenceSection::ALL.iter().filter(|s| s.contains(&key)).collect();
            if NEVER_RESET.contains(&key.as_str()) {
                assert!(sections.is_empty(), "{key} is in {sections:?} and never reset");
            } else {
                assert_eq!(sections.len(), 1, "{key} is in {sections:?}");
            }
        }
        for key in NEVER_RESET {
            assert!(default_keys().iter().any(|k| k == key), "{key} is not a preference");
        }
    }

    fn changed() -> Preferences {
        Preferences {
            window_x: 5,
            window_y: 6,
            language: "cs-CZ".into(),
            custom_themes_names: "mine".into(),
            custom_themes_string: "x".into(),
            theme: 3,
            sigma: 0.5,
            crosshair_correction: 0.25,
            http_port: 60000,
            auto_reset: true,
            auto_reset_minutes: 99,
            hotkey_reset_code: 70,
            hotkey_reset_modifier: 2,
            adjustment_multiple: 9,
            use_precise_angle: true,
            sigma_boat: 0.5,
            use_overlay: true,
            show_angle_updates: true,
            all_advancements: true,
            angle_adjustment_type: AngleAdjustmentType::Tall,
            ..Preferences::default()
        }
    }

    #[test]
    fn a_section_reset_touches_only_that_section() {
        let mut prefs = changed();
        prefs.reset_section(PreferenceSection::Advanced);
        let expected = Preferences { sigma: 0.1, crosshair_correction: 0.0, http_port: 52533, ..changed() };
        assert_eq!(prefs, expected);

        let mut prefs = changed();
        prefs.reset_section(PreferenceSection::Hotkeys);
        assert_eq!((prefs.hotkey_reset_code, prefs.adjustment_multiple), (-1, 4));
        assert_eq!(prefs.sigma, 0.5);
    }

    #[test]
    fn reset_all_keeps_hotkeys_unless_asked_and_always_keeps_the_user_data() {
        let mut prefs = changed();
        prefs.reset_all(false);
        let expected = Preferences {
            window_x: 5,
            window_y: 6,
            language: "cs-CZ".into(),
            custom_themes_names: "mine".into(),
            custom_themes_string: "x".into(),
            hotkey_reset_code: 70,
            hotkey_reset_modifier: 2,
            adjustment_multiple: 9,
            ..Preferences::default()
        };
        assert_eq!(prefs, expected);

        let mut prefs = changed();
        prefs.reset_all(true);
        assert_eq!(
            prefs,
            Preferences {
                window_x: 5,
                window_y: 6,
                language: "cs-CZ".into(),
                custom_themes_names: "mine".into(),
                custom_themes_string: "x".into(),
                ..Preferences::default()
            }
        );
    }

    /// Preferences that Java does not have.
    const OXEYE_ONLY_KEYS: [&str; 26] = [
        "debug_mode",
        "sigma_zoomed",
        "sigma_by_view",
        "api_local_only",
        "verified_run_mode",
        "auto_detect_game_view",
        "game_fov",
        "stronghold_model",
        "hotkey_toggle_ignore_code",
        "hotkey_toggle_ignore_modifier",
        "hotkey_keep_last_code",
        "hotkey_keep_last_modifier",
        "hotkey_increment_n_code",
        "hotkey_increment_n_modifier",
        "hotkey_decrement_n_code",
        "hotkey_decrement_n_modifier",
        "hotkey_half_increment_code",
        "hotkey_half_increment_modifier",
        "hotkey_half_decrement_code",
        "hotkey_half_decrement_modifier",
        "adjustment_multiple",
        "auto_reset_minutes",
        "http_port",
        "api_allow_control",
        "half_step_hotkeys",
        "overlay_hide_when_idle",
    ];

    fn fixture() -> serde_json::Value {
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/preferences.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn defaults_and_keys_match_java() {
        let defaults = serde_json::to_value(Preferences::default()).unwrap();
        let defaults = defaults.as_object().unwrap();
        let fixture = fixture();
        let mut checked = 0;
        for p in fixture["preferences"].as_array().unwrap() {
            let ty = p["type"].as_str().unwrap();
            if ty == "hotkey" {
                let prefix = p["key_prefix"].as_str().unwrap();
                assert_eq!(defaults[&format!("{prefix}_code")], p["default_code"], "{prefix}");
                assert_eq!(defaults[&format!("{prefix}_modifier")], p["default_modifier"], "{prefix}");
                checked += 2;
                continue;
            }
            let key = p["key"].as_str().unwrap();
            let actual = defaults.get(key).unwrap_or_else(|| panic!("missing key {key}"));
            match ty {
                "choice" => {
                    let name = p["default"].as_str().unwrap();
                    let id = p["choices"].as_array().unwrap().iter().find(|c| c[1] == name).unwrap()[0].clone();
                    assert_eq!(*actual, id, "{key}");
                }
                "f32" => {
                    // serde_json parses floats approximately, so compare as the f32 Java stores.
                    let expected = p["default"].as_f64().unwrap() as f32;
                    assert_eq!(actual.as_f64().unwrap() as f32, expected, "{key}");
                }
                "f64" => assert_eq!(actual.as_f64().unwrap(), p["default"].as_f64().unwrap(), "{key}"),
                _ => assert_eq!(*actual, p["default"], "{key}"),
            }
            checked += 1;
        }
        assert_eq!(checked + OXEYE_ONLY_KEYS.len(), defaults.len(), "the struct has keys the fixture lacks");
        for key in OXEYE_ONLY_KEYS {
            assert!(defaults.contains_key(key), "{key}");
        }
    }

    #[test]
    fn round_trips_and_fills_missing_keys() {
        let preferences = Preferences {
            mc_version: McVersion::Post119,
            angle_adjustment_type: AngleAdjustmentType::Tall,
            ..Preferences::default()
        };
        let json = serde_json::to_string(&preferences).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&json).unwrap(), preferences);
        let partial: Preferences = serde_json::from_str(r#"{"sigma": 0.5, "mc_version": 1}"#).unwrap();
        assert_eq!(partial.sigma, 0.5);
        assert_eq!(partial.mc_version, McVersion::Post119);
        assert!(partial.use_adv_statistics);
        assert!(serde_json::from_str::<Preferences>(r#"{"mc_version": 7}"#).is_err());
    }

    #[test]
    fn verified_run_mode_overrides_only_the_effective_preferences() {
        let mut stored = Preferences {
            stronghold_model: StrongholdModelType::Robust,
            auto_detect_game_view: true,
            game_fov: 70.0,
            sigma_by_view: true,
            half_step_hotkeys: true,
            api_allow_control: true,
            sigma: 0.05,
            ..Preferences::default()
        };
        let mut json = serde_json::to_value(&stored).unwrap();
        for prefix in VERIFIED_RUN_DISABLED_HOTKEYS {
            json[format!("{prefix}_code")] = 30.into();
            json[format!("{prefix}_modifier")] = 2.into();
        }
        stored = serde_json::from_value(json).unwrap();
        assert_eq!(stored.effective(), stored, "off: nothing is overridden");

        stored.verified_run_mode = true;
        let effective = stored.effective();
        assert_eq!(effective.stronghold_model, StrongholdModelType::Classic);
        assert!(!effective.auto_detect_game_view && !effective.sigma_by_view);
        assert!(!effective.half_step_hotkeys && !effective.api_allow_control);
        assert_eq!(effective.game_fov, NINJABRAIN_FOV);
        let json = serde_json::to_value(&effective).unwrap();
        for prefix in VERIFIED_RUN_DISABLED_HOTKEYS {
            assert_eq!(json[format!("{prefix}_code")], -1, "{prefix}");
            assert_eq!(json[format!("{prefix}_modifier")], -1, "{prefix}");
        }
        assert_eq!(effective.sigma, 0.05);
        assert_eq!(stored.stronghold_model, StrongholdModelType::Robust, "the stored value is kept");
        // Every other preference is passed through.
        let untouched = Preferences {
            stronghold_model: stored.stronghold_model,
            auto_detect_game_view: stored.auto_detect_game_view,
            game_fov: stored.game_fov,
            sigma_by_view: stored.sigma_by_view,
            half_step_hotkeys: stored.half_step_hotkeys,
            api_allow_control: stored.api_allow_control,
            ..effective.clone()
        };
        let mut untouched_json = serde_json::to_value(&untouched).unwrap();
        let stored_json = serde_json::to_value(&stored).unwrap();
        for prefix in VERIFIED_RUN_DISABLED_HOTKEYS {
            for suffix in ["_code", "_modifier"] {
                let key = format!("{prefix}{suffix}");
                untouched_json[&key] = stored_json[&key].clone();
            }
        }
        assert_eq!(untouched_json, stored_json);
    }

    #[test]
    fn a_zoomed_precise_sigma_is_adopted_for_zoomed_throws() {
        let mut eyezoom = Preferences { sigma: 0.005, ..Preferences::default() };
        assert!(eyezoom.adopt_sigma_for_zoomed_throws());
        assert_eq!(eyezoom.sigma_zoomed, 0.005);
        let mut quick = Preferences::default();
        assert!(!quick.adopt_sigma_for_zoomed_throws());
        assert_eq!(quick.sigma_zoomed, 0.007);
    }

    #[test]
    fn clamps_like_java() {
        let preferences =
            Preferences { sigma: 0.0, crosshair_correction: 5.0, boat_error_limit: 9.0, ..Default::default() };
        let clamped = preferences.clamped();
        assert_eq!(clamped.sigma, 0.001);
        assert_eq!(clamped.crosshair_correction, 1.0);
        assert_eq!(clamped.boat_error_limit, 0.7);
    }
}
