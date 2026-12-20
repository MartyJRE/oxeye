use serde::{Deserialize, Serialize};

use crate::version::McVersion;

/// Standard deviations of the horizontal angle, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StandardDeviationSettings {
    pub std: f64,
    pub alt_std: f64,
    pub manual_std: f64,
    pub boat_std: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CalculatorSettings {
    pub number_of_returned_predictions: usize,
    pub use_advanced_statistics: bool,
    pub mc_version: McVersion,
}

impl CalculatorSettings {
    pub fn new(use_advanced_statistics: bool, mc_version: McVersion) -> Self {
        Self { number_of_returned_predictions: 5, use_advanced_statistics, mc_version }
    }
}

impl Default for CalculatorSettings {
    fn default() -> Self {
        Self::new(true, McVersion::Pre119)
    }
}
