use super::{Action, ActionContext};
use crate::model::datastate::boat::BoatState;
use crate::util::{java_round, java_round_f32};

pub struct ReduceBoatAngleMod360Action {
    pub angle: f64,
    pub sensitivity: f64,
}

impl ReduceBoatAngleMod360Action {
    pub fn new(player_angle: f64, sensitivity: f64) -> Self {
        Self { angle: player_angle, sensitivity }
    }
}

impl Action for ReduceBoatAngleMod360Action {
    fn execute(&self, ctx: &mut ActionContext) {
        let Some(boat_angle) = ctx.state.boat.boat_angle() else { return };
        let pre_multiplier = self.sensitivity * f64::from(0.6f32) + f64::from(0.2f32);
        let pre_multiplier = pre_multiplier * pre_multiplier * pre_multiplier * 8.0;
        let min_inc = pre_multiplier * 0.15;
        let boat_angle_d = f64::from(boat_angle);
        let true_angle = (boat_angle_d + java_round((self.angle - boat_angle_d) / min_inc) as f64 * min_inc) as f32;
        let change = true_angle - (true_angle % 360.0);
        ctx.state.boat.boat_angle.set(Some(boat_angle - change));
        ctx.state.boat.reducing_modulo_360.set(false);
    }
}

pub struct ResetBoatStateAction;

impl Action for ResetBoatStateAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        let boat = &mut ctx.state.boat;
        boat.entering_boat.reset();
        boat.reducing_modulo_360.reset();
        boat.boat_state.reset();
        boat.boat_angle.reset();
    }
}

pub struct SetBoatAngleAction {
    pub angle: f64,
    pub boat_error_limit: f64,
}

impl SetBoatAngleAction {
    pub fn new(boat_angle: f64, boat_error_limit: f32) -> Self {
        Self { angle: boat_angle, boat_error_limit: f64::from(boat_error_limit) }
    }
}

impl Action for SetBoatAngleAction {
    fn execute(&self, ctx: &mut ActionContext) {
        let boat = &mut ctx.state.boat;
        let angle = self.angle;
        if angle.abs() > 360.0 {
            boat.boat_state.set(BoatState::Error);
            return;
        }
        // Java multiplies a long by a float literal here, so the product is a float.
        let candidate: f32 = if angle >= 0.0 {
            java_round(angle / 1.40625) as f32 * 1.40625f32
        } else {
            java_round(angle / 0.140625) as f32 * 0.140625f32
        };
        let rounded = f64::from(java_round_f32(candidate * 100.0)) / 100.0;
        if (rounded - angle).abs() > self.boat_error_limit {
            boat.boat_state.set(BoatState::Error);
            return;
        }
        boat.boat_angle.set(Some(candidate));
        boat.entering_boat.set(false);
        boat.boat_state.set(BoatState::Valid);
    }
}

pub struct ToggleEnteringBoatAction;

impl Action for ToggleEnteringBoatAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        let boat = &mut ctx.state.boat;
        let entering = !boat.entering_boat();
        boat.entering_boat.set(entering);
        boat.boat_state.set(if entering { BoatState::Measuring } else { BoatState::None });
        boat.boat_angle.set(None);
    }
}

pub struct ToggleMod360IndicatorAction;

impl Action for ToggleMod360IndicatorAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if *ctx.state.locked.get() {
            return;
        }
        let boat = &mut ctx.state.boat;
        let reducing = !boat.reducing_modulo_360();
        boat.reducing_modulo_360.set(reducing);
    }
}
