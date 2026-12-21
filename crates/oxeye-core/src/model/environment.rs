//! Port of `model.environmentstate`: values derived from preferences that undo and reset do not touch.

use crate::calculator::Calculator;
use crate::preferences::{Preferences, StrongholdModelType};
use crate::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvironmentState {
    pub calculator_settings: CalculatorSettings,
    pub standard_deviation_settings: StandardDeviationSettings,
    pub calculator: Calculator,
    pub all_advancements_mode_enabled: bool,
}

impl EnvironmentState {
    pub fn from_preferences(preferences: &Preferences) -> Self {
        let calculator_settings = calculator_settings(preferences);
        let standard_deviation_settings = standard_deviation_settings(preferences);
        Self {
            calculator_settings,
            standard_deviation_settings,
            calculator: Calculator::new(calculator_settings, standard_deviation_settings),
            all_advancements_mode_enabled: preferences.all_advancements,
        }
    }
}

pub fn calculator_settings(preferences: &Preferences) -> CalculatorSettings {
    let model = match preferences.stronghold_model {
        StrongholdModelType::Classic => StrongholdModel::Classic,
        StrongholdModelType::Robust => StrongholdModel::Robust(RobustSettings::default()),
    };
    CalculatorSettings::new(preferences.use_adv_statistics, preferences.mc_version).with_stronghold_model(model)
}

/// The sigma preferences are `f32` in Java and widen to `f64`.
pub fn standard_deviation_settings(preferences: &Preferences) -> StandardDeviationSettings {
    StandardDeviationSettings {
        std: f64::from(preferences.sigma),
        alt_std: f64::from(preferences.sigma_alt),
        manual_std: f64::from(preferences.sigma_manual),
        boat_std: f64::from(preferences.sigma_boat),
        zoomed_std: preferences.sigma_by_view.then(|| f64::from(preferences.sigma_zoomed)),
    }
}
