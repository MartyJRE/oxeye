use super::{Action, ActionContext};
use crate::divine::Fossil;
use crate::model::datastate::result_type::ResultType;
use crate::model::domainmodel::FundamentalComponents;
use crate::position::PlayerPosition;

pub struct ResetAction;

impl Action for ResetAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.reset();
    }
}

pub struct SetFossilAction {
    pub fossil: Option<Fossil>,
}

impl SetFossilAction {
    pub fn new(fossil: Option<Fossil>) -> Self {
        Self { fossil }
    }
}

impl Action for SetFossilAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.fossil.set(self.fossil);
    }
}

pub struct SetLockedAction {
    pub locked: bool,
}

impl SetLockedAction {
    pub fn new(locked: bool) -> Self {
        Self { locked }
    }
}

impl Action for SetLockedAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.locked.set(self.locked);
    }
}

pub struct ToggleLockedAction;

impl Action for ToggleLockedAction {
    fn execute(&self, ctx: &mut ActionContext) {
        let locked = *ctx.state.locked.get();
        if ctx.result_type == ResultType::None && !locked {
            return;
        }
        ctx.state.locked.set(!locked);
    }
}

pub struct SetPlayerPositionAction {
    pub new_player_position: Option<PlayerPosition>,
}

impl SetPlayerPositionAction {
    pub fn new(new_player_position: Option<PlayerPosition>) -> Self {
        Self { new_player_position }
    }
}

impl Action for SetPlayerPositionAction {
    fn execute(&self, ctx: &mut ActionContext) {
        if let (Some(current), Some(new)) = (ctx.state.player_position.get(), &self.new_player_position) {
            if current.x_in_player_dimension == new.x_in_player_dimension
                && current.z_in_player_dimension == new.z_in_player_dimension
                && current.dimension == new.dimension
                && current.horizontal_angle == new.horizontal_angle
            {
                return;
            }
        }
        ctx.state.player_position.set(self.new_player_position);
    }
}
