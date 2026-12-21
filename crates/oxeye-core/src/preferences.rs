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
    pub enable_http_server: bool,
    /// Lets HTTP clients run the action endpoints (reset, undo, ...), not only read the state.
    pub api_allow_control: bool,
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
            enable_http_server: false,
            api_allow_control: false,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Preferences that Java does not have.
    const OXEYE_ONLY_KEYS: [&str; 21] = [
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
    fn clamps_like_java() {
        let preferences =
            Preferences { sigma: 0.0, crosshair_correction: 5.0, boat_error_limit: 9.0, ..Default::default() };
        let clamped = preferences.clamped();
        assert_eq!(clamped.sigma, 0.001);
        assert_eq!(clamped.crosshair_correction, 1.0);
        assert_eq!(clamped.boat_error_limit, 0.7);
    }
}
