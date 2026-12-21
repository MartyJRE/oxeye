//! Port of `model.actions`. An action mutates the undoable state; [`ModelState::execute_immediately`]
//! (`ActionExecutor`) runs a batch of them as one undo step.
//!
//! [`ModelState::execute_immediately`]: crate::model::ModelState::execute_immediately

pub mod alladvancements;
pub mod boat;
pub mod common;
pub mod endereye;
pub mod util;

use crate::model::datastate::result_type::ResultType;
use crate::model::datastate::FundamentalState;
use crate::preferences::Preferences;

/// What an action may read and write.
pub struct ActionContext<'a> {
    pub state: &'a mut FundamentalState,
    pub preferences: &'a Preferences,
    /// The result type as of the last executed action.
    pub result_type: ResultType,
}

pub trait Action {
    fn execute(&self, ctx: &mut ActionContext);
}
