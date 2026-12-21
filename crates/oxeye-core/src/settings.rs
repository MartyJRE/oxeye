use serde::{Deserialize, Serialize};

use crate::version::McVersion;

/// Standard deviations of the horizontal angle, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StandardDeviationSettings {
    pub std: f64,
    pub alt_std: f64,
    pub manual_std: f64,
    pub boat_std: f64,
    /// σ of F3+C throws measured in a tall game view; `None` gives them `std`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoomed_std: Option<f64>,
}

/// Broad component of the robust likelihood: a mix of a wide Gaussian and a uniform density over angle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BroadComponent {
    /// Share of the wide Gaussian; the rest is uniform over 360 degrees.
    pub gaussian_weight: f64,
    /// The wide Gaussian's standard deviation is `max(sigma_multiple * sigma, min_degrees)`.
    pub sigma_multiple: f64,
    pub min_degrees: f64,
}

impl BroadComponent {
    pub const UNIFORM: BroadComponent = BroadComponent { gaussian_weight: 0.0, sigma_multiple: 10.0, min_degrees: 0.0 };

    pub fn gaussian(sigma_multiple: f64, min_degrees: f64) -> Self {
        Self { gaussian_weight: 1.0, sigma_multiple, min_degrees }
    }
}

/// Parameters of the mismeasure-tolerant model: each throw is botched with probability `outlier_probability`, and
/// then its error follows `broad` instead of the measurement Gaussian.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RobustSettings {
    pub outlier_probability: f64,
    pub broad: BroadComponent,
}

impl Default for RobustSettings {
    fn default() -> Self {
        Self {
            outlier_probability: 0.03,
            broad: BroadComponent { gaussian_weight: 0.5, sigma_multiple: 10.0, min_degrees: 1.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum StrongholdModel {
    /// Java's model: every throw has Gaussian angle error.
    #[default]
    Classic,
    Robust(RobustSettings),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CalculatorSettings {
    pub number_of_returned_predictions: usize,
    pub use_advanced_statistics: bool,
    pub mc_version: McVersion,
    #[serde(default)]
    pub stronghold_model: StrongholdModel,
}

impl CalculatorSettings {
    pub fn new(use_advanced_statistics: bool, mc_version: McVersion) -> Self {
        Self {
            number_of_returned_predictions: 5,
            use_advanced_statistics,
            mc_version,
            stronghold_model: StrongholdModel::Classic,
        }
    }

    pub fn with_stronghold_model(self, stronghold_model: StrongholdModel) -> Self {
        Self { stronghold_model, ..self }
    }
}

impl Default for CalculatorSettings {
    fn default() -> Self {
        Self::new(true, McVersion::Pre119)
    }
}
