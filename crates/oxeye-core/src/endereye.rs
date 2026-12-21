use crate::math;
use serde::{Deserialize, Serialize};

use crate::position::{OverworldPosition, OverworldRay, PlayerPosition};
use crate::settings::StandardDeviationSettings;
use crate::util::java_round;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EnderEyeThrowType {
    #[serde(rename = "NORMAL")]
    Normal,
    #[serde(rename = "NORMAL_WITH_ALT_STD")]
    NormalWithAltStd,
    #[serde(rename = "MANUAL")]
    Manual,
    #[serde(rename = "BOAT")]
    Boat,
}

/// The player's override of how the calculator treats a throw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThrowTrust {
    /// The model decides (the robust model may down-weight it).
    #[default]
    Auto,
    /// Never treated as botched.
    Trusted,
    /// Left out of the calculation.
    Ignored,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl ThrowTrust {
    fn is_auto(&self) -> bool {
        *self == ThrowTrust::Auto
    }
}

/// What was read from the game window and `options.txt` at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DetectedGameView {
    pub height: Option<f64>,
    pub fov: Option<f64>,
}

/// Vertical angle assumed for throws whose input carries none (manual and limited boat throws).
pub const DEFAULT_VERTICAL_ANGLE: f64 = -31.6;

/// Port of `EnderEyeThrow` and its subclasses; the subclass is `throw_type`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnderEyeThrow {
    pub x: f64,
    pub z: f64,
    /// Clamped to (-180, 180].
    pub horizontal_angle_without_correction: f64,
    pub vertical_angle: f64,
    pub correction: f64,
    pub correction_increments: i32,
    /// Adjustments by half a step, in halves, on top of `correction_increments`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub correction_half_steps: i32,
    pub throw_type: EnderEyeThrowType,
    /// Client height in pixels of the game window when the throw was measured, if it could be detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_height: Option<f64>,
    /// Vertical FOV in degrees from `options.txt` when the throw was measured, if it could be detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_fov: Option<f64>,
    #[serde(default, skip_serializing_if = "ThrowTrust::is_auto")]
    pub trust: ThrowTrust,
    /// Measured in a tall game view, decided when the throw was added: a normal throw then uses the zoomed σ.
    #[serde(default, skip_serializing_if = "is_false")]
    pub zoomed: bool,
}

impl EnderEyeThrow {
    pub fn new(
        x: f64,
        z: f64,
        horizontal_angle: f64,
        vertical_angle: f64,
        correction: f64,
        correction_increments: i32,
        throw_type: EnderEyeThrowType,
    ) -> Self {
        Self {
            x,
            z,
            horizontal_angle_without_correction: clamp_to_plus_minus_180_degrees(horizontal_angle),
            vertical_angle,
            correction,
            correction_increments,
            correction_half_steps: 0,
            throw_type,
            detected_height: None,
            detected_fov: None,
            trust: ThrowTrust::Auto,
            zoomed: false,
        }
    }

    pub fn with_detected_view(&self, view: DetectedGameView) -> Self {
        Self { detected_height: view.height, detected_fov: view.fov, ..*self }
    }

    /// `NormalEnderEyeThrow(IDetailedPlayerPosition, crosshairCorrection)`.
    pub fn normal(position: &PlayerPosition, crosshair_correction: f64) -> Self {
        Self::new(
            position.x_in_overworld(),
            position.z_in_overworld(),
            corrected_horizontal_angle(position.horizontal_angle, crosshair_correction),
            position.vertical_angle.unwrap_or(DEFAULT_VERTICAL_ANGLE),
            0.0,
            0,
            EnderEyeThrowType::Normal,
        )
    }

    /// `ManualEnderEyeThrow(ILimitedPlayerPosition, crosshairCorrection)`.
    pub fn manual(position: &PlayerPosition, crosshair_correction: f64) -> Self {
        Self::new(
            position.x_in_overworld(),
            position.z_in_overworld(),
            corrected_horizontal_angle(position.horizontal_angle, crosshair_correction),
            DEFAULT_VERTICAL_ANGLE,
            0.0,
            0,
            EnderEyeThrowType::Manual,
        )
    }

    /// `BoatEnderEyeThrow`; `sensitivity` is the automatic sensitivity for F3+C input and the
    /// manual one for limited input, as in the Java constructors.
    pub fn boat(position: &PlayerPosition, sensitivity: f64, crosshair_correction: f64, boat_angle: f32) -> Self {
        Self::new(
            position.x_in_overworld(),
            position.z_in_overworld(),
            precise_boat_horizontal_angle(position.horizontal_angle, sensitivity, crosshair_correction, boat_angle),
            position.vertical_angle.unwrap_or(DEFAULT_VERTICAL_ANGLE),
            0.0,
            0,
            EnderEyeThrowType::Boat,
        )
    }

    pub fn with_correction(&self, correction: f64, correction_increments: i32) -> Self {
        Self { correction, correction_increments, ..*self }
    }

    pub fn with_half_step_correction(&self, correction: f64, increments: i32, half_steps: i32) -> Self {
        Self { correction, correction_increments: increments, correction_half_steps: half_steps, ..*self }
    }

    /// The adjustment in steps, counting half steps as halves.
    pub fn correction_steps(&self) -> f64 {
        f64::from(self.correction_increments) + f64::from(self.correction_half_steps) / 2.0
    }

    pub fn with_zoomed(&self, zoomed: bool) -> Self {
        Self { zoomed, ..*self }
    }

    pub fn with_trust(&self, trust: ThrowTrust) -> Self {
        Self { trust, ..*self }
    }

    pub fn is_ignored(&self) -> bool {
        self.trust == ThrowTrust::Ignored
    }

    pub fn with_toggled_alt_std(&self) -> Self {
        let throw_type = match self.throw_type {
            EnderEyeThrowType::Normal => EnderEyeThrowType::NormalWithAltStd,
            EnderEyeThrowType::NormalWithAltStd => EnderEyeThrowType::Normal,
            other => other,
        };
        Self { throw_type, ..*self }
    }

    pub fn standard_deviation(&self, settings: &StandardDeviationSettings) -> f64 {
        match self.throw_type {
            EnderEyeThrowType::Normal if self.zoomed => settings.zoomed_std.unwrap_or(settings.std),
            EnderEyeThrowType::Normal => settings.std,
            EnderEyeThrowType::NormalWithAltStd => settings.alt_std,
            EnderEyeThrowType::Manual => settings.manual_std,
            EnderEyeThrowType::Boat => settings.boat_std,
        }
    }

    pub fn expected_standard_deviation_for_next_throw(&self, settings: &StandardDeviationSettings) -> f64 {
        match self.throw_type {
            EnderEyeThrowType::Normal | EnderEyeThrowType::NormalWithAltStd => settings.std,
            EnderEyeThrowType::Manual => settings.manual_std,
            EnderEyeThrowType::Boat => settings.boat_std,
        }
    }
}

impl OverworldPosition for EnderEyeThrow {
    fn x_in_overworld(&self) -> f64 {
        self.x
    }
    fn z_in_overworld(&self) -> f64 {
        self.z
    }
}

impl OverworldRay for EnderEyeThrow {
    fn horizontal_angle(&self) -> f64 {
        self.horizontal_angle_without_correction + self.correction
    }
}

fn clamp_to_plus_minus_180_degrees(angle: f64) -> f64 {
    // Rust's f64 `%` truncates like Java's, keeping the sign of the dividend.
    let angle = angle % 360.0;
    if angle < -180.0 {
        angle + 360.0
    } else if angle > 180.0 {
        angle - 360.0
    } else {
        angle
    }
}

pub fn corrected_horizontal_angle(alpha: f64, crosshair_correction: f64) -> f64 {
    let alpha = alpha + crosshair_correction;
    // Caused by rounding in client-bound move entity packets
    alpha - 0.000824 * math::sin((alpha + 45.0) * std::f64::consts::PI / 180.0)
}

fn precise_boat_horizontal_angle(alpha: f64, sensitivity: f64, crosshair_correction: f64, boat_angle: f32) -> f64 {
    let pre_multiplier = sensitivity * f64::from(0.6f32) + f64::from(0.2f32);
    let pre_multiplier = pre_multiplier * pre_multiplier * pre_multiplier * 8.0;
    let min_inc = pre_multiplier * 0.15;
    let boat_angle = f64::from(boat_angle);
    let snapped = (boat_angle + java_round((alpha - boat_angle) / min_inc) as f64 * min_inc) as f32;
    corrected_horizontal_angle(f64::from(snapped), crosshair_correction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_angles() {
        assert_eq!(clamp_to_plus_minus_180_degrees(190.0), -170.0);
        assert_eq!(clamp_to_plus_minus_180_degrees(-190.0), 170.0);
        assert_eq!(clamp_to_plus_minus_180_degrees(540.0), 180.0);
        assert_eq!(clamp_to_plus_minus_180_degrees(-45.0), -45.0);
    }
}
