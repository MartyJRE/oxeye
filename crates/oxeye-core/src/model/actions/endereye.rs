use super::{Action, ActionContext};
use crate::calibration::FALLBACK_TALL_HEIGHT;
use crate::endereye::{EnderEyeThrow, ThrowTrust};
use crate::math;
use crate::model::domainmodel::ListComponent;
use crate::preferences::{AngleAdjustmentType, Preferences};

pub struct AddEnderEyeThrowAction {
    pub throw_to_add: EnderEyeThrow,
}

impl AddEnderEyeThrowAction {
    pub fn new(throw_to_add: EnderEyeThrow) -> Self {
        Self { throw_to_add }
    }
}

impl Action for AddEnderEyeThrowAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.throw_set.add(self.throw_to_add);
    }
}

/// Removes the throw at `index` in the throw list (the UI row that was clicked); out of range is a no-op.
pub struct RemoveEnderEyeThrowAction {
    pub index: usize,
}

impl RemoveEnderEyeThrowAction {
    pub fn new(index: usize) -> Self {
        Self { index }
    }
}

impl Action for RemoveEnderEyeThrowAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if self.index < ctx.state.throw_set.len() {
            ctx.state.throw_set.remove_at(self.index);
        }
    }
}

pub struct ChangeLastAngleAction {
    pub correction_increments: i32,
    /// Added on top, counted in halves of a step.
    pub half_steps: i32,
}

impl ChangeLastAngleAction {
    pub fn new(correction_increments: i32) -> Self {
        Self { correction_increments, half_steps: 0 }
    }

    pub fn half_steps(half_steps: i32) -> Self {
        Self { correction_increments: 0, half_steps }
    }
}

impl Action for ChangeLastAngleAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        change_last_angle_by(&mut ctx.state.throw_set, ctx.preferences, self.correction_increments, self.half_steps);
    }
}

/// Removes every throw but the last. Does nothing with fewer than two throws.
pub struct KeepOnlyMostRecentThrowAction;

impl Action for KeepOnlyMostRecentThrowAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        let Some(&last) = ctx.state.throw_set.last() else { return };
        if ctx.state.throw_set.len() > 1 {
            let _ = ctx.state.throw_set.set(&[last]);
        }
    }
}

/// The body of `ChangeLastAngleAction` without the lock check, shared with the calibrator.
pub fn change_last_angle(
    throws: &mut ListComponent<EnderEyeThrow>,
    preferences: &Preferences,
    correction_increments: i32,
) {
    change_last_angle_by(throws, preferences, correction_increments, 0);
}

/// Adjusts the last throw by whole steps and half steps; the step is the one of the adjustment type, including
/// the tall resolution step from the throw's own game view.
pub fn change_last_angle_by(
    throws: &mut ListComponent<EnderEyeThrow>,
    preferences: &Preferences,
    correction_increments: i32,
    half_steps: i32,
) {
    let Some(&last_throw) = throws.last() else { return };
    let step = angle_step_in_degrees(preferences, &last_throw);
    let mut amount = step * f64::from(correction_increments);
    if half_steps != 0 {
        amount += step * 0.5 * f64::from(half_steps);
    }
    let new_throw = last_throw.with_half_step_correction(
        last_throw.correction + amount,
        last_throw.correction_increments + correction_increments,
        last_throw.correction_half_steps + half_steps,
    );
    let last = throws.len() - 1;
    throws.replace_at(last, new_throw);
}

/// The vertical FOV in degrees and the client height in pixels that the tall resolution step is based on: the
/// manual preferences when auto-detection is off, otherwise the values detected when the throw was measured,
/// each falling back to its manual preference. Only a tall window height counts: Toolscreen's EyeZoom renders the game
/// in a tall resolution inside a window that keeps its size, so a normal height says nothing about the measurement.
pub fn effective_game_view(preferences: &Preferences, throw: &EnderEyeThrow) -> (f64, f64) {
    let manual = (f64::from(preferences.game_fov), f64::from(preferences.resolution_height));
    if !preferences.auto_detect_game_view {
        return manual;
    }
    (
        throw.detected_fov.filter(|fov| *fov > 0.0 && *fov < 180.0).unwrap_or(manual.0),
        throw.detected_height.filter(|height| *height >= FALLBACK_TALL_HEIGHT).unwrap_or(manual.1),
    )
}

/// The angle that one pixel row spans at the crosshair, in degrees.
pub fn tall_step_degrees(fov_degrees: f64, height: f64, vertical_angle: f64) -> f64 {
    let to_rad = std::f64::consts::PI / 180.0;
    math::atan(2.0 * math::tan(fov_degrees / 2.0 * to_rad) / height) / math::cos(vertical_angle * to_rad) / to_rad
}

fn angle_step_in_degrees(preferences: &Preferences, throw: &EnderEyeThrow) -> f64 {
    match preferences.angle_adjustment_type {
        AngleAdjustmentType::Tall => {
            let (fov, height) = effective_game_view(preferences, throw);
            tall_step_degrees(fov, height, throw.vertical_angle)
        }
        AngleAdjustmentType::Custom => preferences.custom_adjustment,
        AngleAdjustmentType::Subpixel => 0.01,
    }
}

pub struct ToggleAltStdOnLastThrowAction;

impl Action for ToggleAltStdOnLastThrowAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() || ctx.state.throw_set.is_empty() {
            return;
        }
        if !ctx.preferences.use_alt_std {
            return;
        }
        let last = ctx.state.throw_set.len() - 1;
        let last_throw = ctx.state.throw_set.get()[last];
        let new_throw = last_throw.with_toggled_alt_std();
        if last_throw == new_throw {
            return;
        }
        ctx.state.throw_set.replace_at(last, new_throw);
    }
}

/// Toggles between the given override and automatic on one throw; out of range is a no-op.
pub struct ToggleThrowTrustAction {
    /// `None` for the last throw.
    pub index: Option<usize>,
    pub trust: ThrowTrust,
}

impl ToggleThrowTrustAction {
    pub fn ignore_last() -> Self {
        Self { index: None, trust: ThrowTrust::Ignored }
    }

    pub fn new(index: usize, trust: ThrowTrust) -> Self {
        Self { index: Some(index), trust }
    }
}

impl Action for ToggleThrowTrustAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        let len = ctx.state.throw_set.len();
        let Some(index) = self.index.or(len.checked_sub(1)).filter(|i| *i < len) else { return };
        let throw = ctx.state.throw_set.get()[index];
        let trust = if throw.trust == self.trust { ThrowTrust::Auto } else { self.trust };
        ctx.state.throw_set.replace_at(index, throw.with_trust(trust));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endereye::{DetectedGameView, EnderEyeThrowType};

    fn throw(vertical: f64, view: DetectedGameView) -> EnderEyeThrow {
        EnderEyeThrow::new(0.0, 0.0, 10.0, vertical, 0.0, 0, EnderEyeThrowType::Normal).with_detected_view(view)
    }

    fn old_formula(height: f64, beta: f64) -> f64 {
        let to_rad = std::f64::consts::PI / 180.0;
        math::atan(2.0 * math::tan(15.0 * to_rad) / height) / math::cos(beta * to_rad) / to_rad
    }

    #[test]
    fn thirty_degrees_matches_the_old_formula_exactly() {
        for (h, beta) in [(16384.0, -31.6), (16384.0, -80.0), (1080.0, -12.5)] {
            assert_eq!(tall_step_degrees(30.0, h, beta), old_formula(h, beta));
        }
    }

    #[test]
    fn precedence_manual_then_detected_then_preferences() {
        let detected = DetectedGameView { height: Some(8000.0), fov: Some(70.0) };
        let t = throw(-30.0, detected);
        let mut prefs = Preferences { resolution_height: 4000.0, game_fov: 30.0, ..Preferences::default() };

        prefs.auto_detect_game_view = false;
        assert_eq!(effective_game_view(&prefs, &t), (30.0, 4000.0));
        prefs.auto_detect_game_view = true;
        assert_eq!(effective_game_view(&prefs, &t), (70.0, 8000.0));

        let none = throw(-30.0, DetectedGameView::default());
        assert_eq!(effective_game_view(&prefs, &none), (30.0, 4000.0));
        let height_only = throw(-30.0, DetectedGameView { height: Some(500.0), fov: None });
        assert_eq!(effective_game_view(&prefs, &height_only), (30.0, 4000.0), "EyeZoom leaves the window at 500 px");
        let nonsense = throw(-30.0, DetectedGameView { height: Some(0.0), fov: Some(f64::NAN) });
        assert_eq!(effective_game_view(&prefs, &nonsense), (30.0, 4000.0));
    }

    #[test]
    fn wider_fov_and_smaller_height_give_bigger_steps() {
        assert!(tall_step_degrees(70.0, 16384.0, 0.0) > tall_step_degrees(30.0, 16384.0, 0.0));
        assert!(tall_step_degrees(30.0, 8192.0, 0.0) > tall_step_degrees(30.0, 16384.0, 0.0));
    }

    #[test]
    fn the_step_uses_the_values_stored_on_the_throw() {
        let prefs = Preferences { angle_adjustment_type: AngleAdjustmentType::Tall, ..Preferences::default() };
        let t = throw(-30.0, DetectedGameView { height: Some(8192.0), fov: Some(30.0) });
        let step = angle_step_in_degrees(&prefs, &t) * 2.0;
        assert_eq!(step, 2.0 * tall_step_degrees(30.0, 8192.0, -30.0));
    }
}
