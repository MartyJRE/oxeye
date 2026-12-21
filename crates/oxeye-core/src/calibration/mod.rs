//! The statistics of the guided standard deviation calibration, on top of the errors the Java-compatible
//! [`Calibrator`](crate::model::datastate::calibrator::Calibrator) measures.
//!
//! These choices decide whether the certainty shown in a run means what it says:
//! - The posterior treats an eye's angle error as zero-mean Gaussian with standard deviation σ. For Gaussian errors
//!   the root mean square is the efficient (maximum likelihood) estimator, so σ is the classic RMS of the accepted
//!   errors. Gross mismeasurements are not Gaussian and inflate the RMS badly, so they are flagged with a robust
//!   two-stage rule and left out by default; the robust estimate (scaled MAD) is reported beside the classic one, and a
//!   disagreement beyond sampling noise is called out. The MAD itself is not used as σ because it is only 37%
//!   efficient, which would need almost three times as many throws for the same precision.
//! - Without a bias correction σ is the RMS about zero: if errors are N(b, s²), the zero-mean Gaussian closest to
//!   them (in KL divergence) has variance s² + b², so an uncorrected bias belongs in σ. Once the crosshair
//!   correction is shifted by the mean error, future errors are centred, and σ is the spread about the mean.
//! - Save is gated on at least [`MIN_THROWS`] accepted throws and a relative width of the 75% interval (the one
//!   Java shows) of at most [`MAX_RELATIVE_CI_WIDTH`]. The relative width depends only on the number of throws, so
//!   the gate is a throw count; it is phrased as precision because that is what it buys: σ to within about ±15%.

pub mod stats;

use crate::calculator::Calculator;
use crate::divine::DivineContext;
use crate::endereye::{EnderEyeThrow, EnderEyeThrowType};
use crate::math;
use crate::preferences::Preferences;
use crate::settings::{CalculatorSettings, StandardDeviationSettings};
pub use stats::{BiasTest, SigmaEstimate};

/// The interval level Java's calibration dialog shows.
pub const CONFIDENCE_LEVEL: f64 = 0.75;
/// Below this the scaled MAD, the outlier rule and the bias test are too noisy to act on, and σ itself is only
/// known to about ±16% (relative standard error 1/√(2N)).
pub const MIN_THROWS: usize = 20;
pub const MAX_RELATIVE_CI_WIDTH: f64 = 0.35;
/// The outlier rule (see [`stats::outlier_flags`]): screen at 3 robust σ, flag beyond 4 σ of the rest. Simulated
/// with 25 Gaussian throws it flags about 3% of clean sessions, and catches a 6σ mismeasurement 99.8% of the time.
pub const OUTLIER_SCREEN_K: f64 = 3.0;
pub const OUTLIER_K: f64 = 4.0;
pub const MIN_THROWS_FOR_OUTLIERS: usize = 8;
pub const MIN_THROWS_FOR_BIAS: usize = 10;
pub const BIAS_SIGNIFICANCE: f64 = 0.01;
/// The standard error of ln(robust / classic) for Gaussian errors is about 0.95/√N (measured by simulation); a
/// disagreement beyond 2.58 of those (1% two-sided) is reported.
const DISAGREEMENT_Z: f64 = 2.58 * 0.95;

/// How the player measures the eye, which decides the expected accuracy and which σ the result is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CalibrationMethod {
    /// F3+C in the normal game view, with 0.01° subpixel adjustments if any.
    Normal,
    /// A tall resolution zoom (such as EyeZoom) with one-pixel adjustment hotkeys.
    Zoomed,
    /// Boat eye: the angle snaps to the sensitivity grid.
    Boat,
}

impl CalibrationMethod {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Zoomed, Self::Boat];

    pub fn id(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Zoomed => "zoomed",
            Self::Boat => "boat",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.id() == id)
    }

    /// Plausible σ for the method; values outside need the player's confirmation. Boat starts below the 0.001
    /// default because the sensitivity grid makes good boat measurements more precise than that.
    pub fn sane_range(self, manual: bool) -> (f64, f64) {
        match (self, manual) {
            (Self::Boat, _) => (0.0003, 0.02),
            (Self::Zoomed, _) => (0.003, 0.03),
            (Self::Normal, true) => (0.005, 0.2),
            (Self::Normal, false) => (0.02, 0.3),
        }
    }

    /// A throw this far off the determined stronghold is a mistake rather than an imprecise measurement.
    pub fn implausible_error_degrees(self) -> f64 {
        match self {
            Self::Normal => 3.0,
            Self::Zoomed => 1.0,
            Self::Boat => 1.0,
        }
    }

    /// The game view a throw of this method is measured in, when it can be told apart.
    pub fn expected_view(self) -> Option<ViewClass> {
        match self {
            Self::Normal => Some(ViewClass::Normal),
            Self::Zoomed => Some(ViewClass::Tall),
            Self::Boat => None,
        }
    }

    /// How far apart the eyes of the before/after example are; precise methods get a shorter baseline, otherwise
    /// both certainties would read 100%.
    pub fn example_baseline(self, manual: bool) -> f64 {
        match (self, manual) {
            (Self::Boat, _) => 2.0,
            (Self::Zoomed, _) => 10.0,
            (Self::Normal, true) => 30.0,
            (Self::Normal, false) => 120.0,
        }
    }

    pub fn decimals(self) -> usize {
        if self == Self::Boat {
            5
        } else {
            4
        }
    }
}

/// The σ preference a calibration writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SigmaTarget {
    Sigma,
    SigmaAlt,
    SigmaManual,
    SigmaBoat,
    SigmaZoomed,
}

impl SigmaTarget {
    pub const ALL: [Self; 5] = [Self::Sigma, Self::SigmaAlt, Self::SigmaManual, Self::SigmaBoat, Self::SigmaZoomed];

    /// `zoomed_sigma_in_use`: the effective `sigma_by_view`; without it zoomed throws use, and calibrate, `sigma`.
    pub fn of(method: CalibrationMethod, manual: bool, alternative: bool, zoomed_sigma_in_use: bool) -> Self {
        match (method, manual) {
            (CalibrationMethod::Boat, _) => Self::SigmaBoat,
            (_, true) => Self::SigmaManual,
            _ if alternative => Self::SigmaAlt,
            (CalibrationMethod::Zoomed, _) if zoomed_sigma_in_use => Self::SigmaZoomed,
            _ => Self::Sigma,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Sigma => "sigma",
            Self::SigmaAlt => "sigma_alt",
            Self::SigmaManual => "sigma_manual",
            Self::SigmaBoat => "sigma_boat",
            Self::SigmaZoomed => "sigma_zoomed",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.key() == key)
    }

    pub fn get(self, preferences: &Preferences) -> f64 {
        f64::from(match self {
            Self::Sigma => preferences.sigma,
            Self::SigmaAlt => preferences.sigma_alt,
            Self::SigmaManual => preferences.sigma_manual,
            Self::SigmaBoat => preferences.sigma_boat,
            Self::SigmaZoomed => preferences.sigma_zoomed,
        })
    }

    pub fn set(self, preferences: &mut Preferences, sigma: f64) {
        let sigma = sigma as f32;
        match self {
            Self::Sigma => preferences.sigma = sigma,
            Self::SigmaAlt => preferences.sigma_alt = sigma,
            Self::SigmaManual => preferences.sigma_manual = sigma,
            Self::SigmaBoat => preferences.sigma_boat = sigma,
            Self::SigmaZoomed => preferences.sigma_zoomed = sigma,
        }
    }
}

/// Whether a game window is in a tall (zoomed) resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewClass {
    Tall,
    Normal,
    Unknown,
}

/// Assumed when the display height is unknown: four times a 1080p display.
pub const FALLBACK_TALL_HEIGHT: f64 = 4320.0;

/// A window at least four times the display height, or exactly the configured tall height, is a tall resolution.
pub fn classify_game_height(
    height: Option<f64>,
    display_height: Option<f64>,
    configured_tall_height: f64,
) -> ViewClass {
    let Some(height) = height.filter(|h| *h >= 1.0) else { return ViewClass::Unknown };
    if configured_tall_height >= 2000.0 && (height - configured_tall_height).abs() < 0.5 {
        return ViewClass::Tall;
    }
    let threshold = display_height.filter(|d| *d >= 1.0).map_or(FALLBACK_TALL_HEIGHT, |d| 4.0 * d);
    if height >= threshold {
        ViewClass::Tall
    } else {
        ViewClass::Normal
    }
}

/// How one measured throw enters the estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrowStatus {
    Accepted,
    /// Flagged by the outlier rule and left out.
    Outlier,
    /// Left out by the player.
    Excluded,
    /// Flagged, but kept by the player.
    IncludedOutlier,
}

impl ThrowStatus {
    pub fn counts(self) -> bool {
        matches!(self, Self::Accepted | Self::IncludedOutlier)
    }
}

/// Whether σ is the spread about zero or about the mean error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Center {
    Zero,
    Mean,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    pub statuses: Vec<ThrowStatus>,
    pub accepted: usize,
    pub center: Center,
    pub estimate: Option<SigmaEstimate>,
    pub robust: Option<f64>,
    pub estimators_disagree: bool,
    pub bias: Option<BiasTest>,
    pub bias_significant: bool,
    pub required_throws: usize,
}

impl Analysis {
    pub fn throws_needed(&self) -> usize {
        self.required_throws.saturating_sub(self.accepted)
    }

    pub fn precise_enough(&self) -> bool {
        self.throws_needed() == 0 && self.estimate.is_some()
    }

    pub fn progress(&self) -> f32 {
        (self.accepted as f32 / self.required_throws as f32).min(1.0)
    }
}

/// The 75% interval's relative width with `n` accepted throws.
pub fn relative_ci_width(n: usize, center: Center) -> f64 {
    let estimate = match center {
        Center::Zero if n >= 2 => stats::sigma_about_zero(&vec![1.0; n], CONFIDENCE_LEVEL),
        Center::Mean if n >= 3 => {
            // Any sample with a non-zero spread gives the same relative width.
            let sample: Vec<f64> = (0..n).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
            stats::sigma_about_mean(&sample, CONFIDENCE_LEVEL)
        }
        _ => None,
    };
    estimate.map_or(f64::INFINITY, |e| e.relative_width())
}

pub fn required_throws(center: Center) -> usize {
    (MIN_THROWS..1000).find(|n| relative_ci_width(*n, center) <= MAX_RELATIVE_CI_WIDTH).unwrap_or(1000)
}

/// `overrides[i]` is the player's choice for throw `i`: `Some(true)` to keep it, `Some(false)` to leave it out,
/// `None` to follow the outlier rule.
pub fn analyze(errors: &[f64], overrides: &[Option<bool>], bias_corrected: bool) -> Analysis {
    let flags = stats::outlier_flags(errors, OUTLIER_SCREEN_K, OUTLIER_K, MIN_THROWS_FOR_OUTLIERS);
    let statuses: Vec<ThrowStatus> = flags
        .iter()
        .enumerate()
        .map(|(i, flagged)| match (overrides.get(i).copied().flatten(), flagged) {
            (Some(false), _) => ThrowStatus::Excluded,
            (Some(true), true) => ThrowStatus::IncludedOutlier,
            (Some(true), false) | (None, false) => ThrowStatus::Accepted,
            (None, true) => ThrowStatus::Outlier,
        })
        .collect();
    let accepted_errors: Vec<f64> = errors.iter().zip(&statuses).filter(|(_, s)| s.counts()).map(|(e, _)| *e).collect();
    let n = accepted_errors.len();
    let center = if bias_corrected { Center::Mean } else { Center::Zero };
    let (estimate, robust) = match center {
        Center::Zero => (
            stats::sigma_about_zero(&accepted_errors, CONFIDENCE_LEVEL),
            stats::robust_sigma_about(&accepted_errors, 0.0),
        ),
        Center::Mean => (
            stats::sigma_about_mean(&accepted_errors, CONFIDENCE_LEVEL),
            stats::median(&accepted_errors).and_then(|m| stats::robust_sigma_about(&accepted_errors, m)),
        ),
    };
    let estimators_disagree = match (estimate, robust) {
        (Some(e), Some(r)) if n >= MIN_THROWS_FOR_OUTLIERS && e.sigma > 0.0 && r > 0.0 => {
            math::ln(r / e.sigma).abs() > DISAGREEMENT_Z / (n as f64).sqrt()
        }
        _ => false,
    };
    let bias = stats::bias_test(&accepted_errors);
    let bias_significant = n >= MIN_THROWS_FOR_BIAS && bias.is_some_and(|b| b.p_value < BIAS_SIGNIFICANCE);
    Analysis {
        statuses,
        accepted: n,
        center,
        estimate,
        robust,
        estimators_disagree,
        bias,
        bias_significant,
        required_throws: required_throws(center),
    }
}

/// The crosshair correction that centres the errors: a positive mean error means the angles read too large.
pub fn corrected_crosshair(current: f64, mean_error: f64) -> f64 {
    (current - mean_error).clamp(-1.0, 1.0)
}

/// The certainty of the top chunk for a fixed example: two error-free eyes thrown
/// [`example_baseline`](CalibrationMethod::example_baseline) blocks apart, about 1300 blocks from the stronghold,
/// measured with `method` and calculated with `sigma`.
pub fn example_certainty(method: CalibrationMethod, manual: bool, sigma: f64, preferences: &Preferences) -> f64 {
    let version = preferences.mc_version;
    let settings = CalculatorSettings::new(preferences.use_adv_statistics, version);
    let calculator = Calculator::new(
        settings,
        StandardDeviationSettings { std: sigma, alt_std: sigma, manual_std: sigma, boat_std: sigma, zoomed_std: None },
    );
    let offset = f64::from(version.stronghold_chunk_coord());
    let (target_x, target_z) = (f64::from(75 * 16) + offset, f64::from(30 * 16) + offset);
    let throw_type = match (method, manual) {
        (CalibrationMethod::Boat, _) => EnderEyeThrowType::Boat,
        (_, true) => EnderEyeThrowType::Manual,
        _ => EnderEyeThrowType::Normal,
    };
    let throw = |x: f64, z: f64| {
        let angle = -math::atan2(target_x - x, target_z - z).to_degrees();
        EnderEyeThrow::new(x, z, angle, -31.2, 0.0, 0, throw_type)
    };
    let baseline = method.example_baseline(manual);
    let throws = [throw(0.0, 0.0), throw(-baseline / 3.0, baseline * 0.943)];
    calculator
        .triangulate(&throws, &DivineContext::new(None))
        .map_or(0.0, |result| result.best_prediction().chunk.weight)
}

#[cfg(test)]
mod tests;
