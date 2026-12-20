use super::{Action, ActionContext};
use crate::endereye::EnderEyeThrow;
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
}

impl ChangeLastAngleAction {
    pub fn new(correction_increments: i32) -> Self {
        Self { correction_increments }
    }
}

impl Action for ChangeLastAngleAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        change_last_angle(&mut ctx.state.throw_set, ctx.preferences, self.correction_increments);
    }
}

/// The body of `ChangeLastAngleAction` without the lock check, shared with the calibrator.
pub fn change_last_angle(
    throws: &mut ListComponent<EnderEyeThrow>,
    preferences: &Preferences,
    correction_increments: i32,
) {
    let Some(&last_throw) = throws.last() else { return };
    let new_correction = last_throw.correction
        + angle_correction_amount_in_degrees(preferences, last_throw.vertical_angle, correction_increments);
    let new_throw =
        last_throw.with_correction(new_correction, last_throw.correction_increments + correction_increments);
    let last = throws.len() - 1;
    throws.replace_at(last, new_throw);
}

fn angle_correction_amount_in_degrees(preferences: &Preferences, beta: f64, correction_increments: i32) -> f64 {
    let change = match preferences.angle_adjustment_type {
        AngleAdjustmentType::Tall => {
            let to_rad = std::f64::consts::PI / 180.0;
            math::atan(2.0 * math::tan(15.0 * to_rad) / f64::from(preferences.resolution_height))
                / math::cos(beta * to_rad)
                / to_rad
        }
        AngleAdjustmentType::Custom => preferences.custom_adjustment,
        AngleAdjustmentType::Subpixel => 0.01,
    };
    change * f64::from(correction_increments)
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
