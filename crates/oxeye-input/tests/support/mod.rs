//! A Rust counterpart of Java's `IntegrationTestBuilder`: a model plus the input handlers, driven by clipboard
//! strings, hotkeys and world changes.
#![allow(dead_code)]

use oxeye_core::model::input::{
    on_clipboard_input, ActiveInstanceInputHandler, ButtonInputHandler, HotkeyInputHandler,
};
use oxeye_core::model::input_data::{F3IData, Hotkey, MinecraftWorld};
use oxeye_core::model::ModelState;
use oxeye_core::position::{Dimension, PlayerPosition};
use oxeye_core::preferences::{AllAdvancementsToggleType, AngleAdjustmentType, Preferences, StrongholdModelType};
use oxeye_core::version::McVersion;
use oxeye_input::{parse_clipboard_with, WorldNames};

pub struct Harness {
    pub model: ModelState,
    pub preferences: Preferences,
    active_instance: ActiveInstanceInputHandler,
    last_clipboard: Option<String>,
    world: Option<MinecraftWorld>,
}

impl Default for Harness {
    fn default() -> Self {
        Self::new()
    }
}

impl Harness {
    pub fn new() -> Self {
        // These tests mirror Java behaviour, so pin the Java-faithful model and σ rather than the app defaults.
        let preferences = Preferences {
            stronghold_model: StrongholdModelType::Classic,
            sigma_by_view: false,
            ..Preferences::default()
        };
        Self {
            model: ModelState::new(preferences.clone()),
            preferences,
            active_instance: ActiveInstanceInputHandler::new(None),
            last_clipboard: None,
            world: None,
        }
    }

    pub fn update_preferences(&mut self, f: impl FnOnce(&mut Preferences)) {
        f(&mut self.preferences);
        self.model.update_preferences(self.preferences.clone());
        // Java clamps on set; keep this copy in sync.
        self.preferences = self.model.preferences().clone();
    }

    pub fn with_pro_settings(mut self) -> Self {
        self.update_preferences(|p| {
            p.sigma = 0.005;
            p.use_alt_std = true;
        });
        self
    }

    pub fn with_all_information_messages_settings(mut self) -> Self {
        self.update_preferences(|p| {
            p.information_direction_help_enabled = true;
            p.information_mismeasure_enabled = true;
            p.information_combined_certainty_enabled = true;
        });
        self
    }

    pub fn with_all_advancements_settings(mut self) -> Self {
        self.update_preferences(|p| {
            p.all_advancements = true;
            p.all_advancements_toggle_type = AllAdvancementsToggleType::Automatic;
        });
        self
    }

    pub fn with_boat_settings(mut self) -> Self {
        self.update_preferences(|p| {
            p.sigma_boat = 0.001;
            p.sensitivity_automatic = 0.065292805;
            p.resolution_height = 16384.0;
            p.angle_adjustment_type = AngleAdjustmentType::Tall;
            p.use_precise_angle = true;
        });
        self
    }

    pub fn with_doogile_boat_settings(mut self) -> Self {
        self.update_preferences(|p| {
            p.sigma_boat = 0.0007;
            p.sensitivity_automatic = 0.00467673;
            p.resolution_height = 16384.0;
            p.use_precise_angle = true;
        });
        self
    }

    pub fn with_mc_version(mut self, mc_version: McVersion) -> Self {
        self.update_preferences(|p| p.mc_version = mc_version);
        self
    }

    /// Like Java's clipboard: a string equal to the previous one is ignored.
    pub fn set_clipboard(&mut self, text: &str) {
        if self.last_clipboard.as_deref() == Some(text) {
            return;
        }
        self.last_clipboard = Some(text.to_owned());
        let names = if self.model.verified_run_mode() { WorldNames::Ninjabrain152 } else { WorldNames::Custom };
        if let Some(input) = parse_clipboard_with(text, names) {
            on_clipboard_input(&mut self.model, input.into());
        }
    }

    pub fn trigger_hotkey(&mut self, hotkey: Hotkey) {
        HotkeyInputHandler::on_hotkey(&mut self.model, hotkey);
    }

    pub fn input_subpixel_corrections(&mut self, correction_count: i32) {
        for _ in 0..correction_count {
            self.trigger_hotkey(Hotkey::Increment);
        }
        for _ in 0..-correction_count {
            self.trigger_hotkey(Hotkey::Decrement);
        }
    }

    pub fn input_standard_deviation_toggle(&mut self) {
        self.trigger_hotkey(Hotkey::AltStd);
    }

    pub fn click_remove_fossil_button(&mut self) {
        ButtonInputHandler::on_remove_fossil_button_pressed(&mut self.model);
    }

    pub fn reset_calculator(&mut self) {
        ButtonInputHandler::on_reset_button_pressed(&mut self.model);
    }

    pub fn input_detailed_player_position(&mut self, position: PlayerPosition) {
        on_clipboard_input(&mut self.model, oxeye_core::model::input_data::ClipboardInput::Detailed(position));
    }

    pub fn input_f3i(&mut self, data: F3IData) {
        on_clipboard_input(&mut self.model, oxeye_core::model::input_data::ClipboardInput::F3I(data));
    }

    pub fn set_active_world(&mut self, world: Option<MinecraftWorld>) {
        self.world = world.clone();
        self.active_instance.on_new_active_world(&mut self.model, world);
    }

    pub fn enter_new_world(&mut self) {
        self.set_active_world(Some(MinecraftWorld {
            instance_name: "panda".into(),
            name: "gargamel".into(),
            mc_version: Some(McVersion::Pre119),
            has_entered_end: false,
        }));
    }

    pub fn enter_end(&mut self) {
        let world = self.world.clone().unwrap_or(MinecraftWorld {
            instance_name: "instance 1".into(),
            name: "world1".into(),
            mc_version: Some(McVersion::Pre119),
            has_entered_end: false,
        });
        self.set_active_world(Some(MinecraftWorld { has_entered_end: true, ..world }));
    }
}

/// `TestUtils.createPlayerPosition`.
pub fn player_position(x: f64, z: f64, alpha: f64) -> PlayerPosition {
    detailed(x, 80.0, z, alpha, -31.0, Dimension::Overworld)
}

pub fn player_position_look_down(x: f64, z: f64, alpha: f64) -> PlayerPosition {
    detailed(x, 80.0, z, alpha, 90.0, Dimension::Overworld)
}

pub fn player_position_in_nether(x: f64, z: f64, alpha: f64) -> PlayerPosition {
    detailed(x, 80.0, z, alpha, 0.0, Dimension::Nether)
}

pub fn detailed(x: f64, y: f64, z: f64, yaw: f64, pitch: f64, dimension: Dimension) -> PlayerPosition {
    PlayerPosition {
        x_in_player_dimension: x,
        z_in_player_dimension: z,
        y_in_player_dimension: Some(y),
        horizontal_angle: yaw,
        vertical_angle: Some(pitch),
        dimension,
        correction_increments: 0,
    }
}
