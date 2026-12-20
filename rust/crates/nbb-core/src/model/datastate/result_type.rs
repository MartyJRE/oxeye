//! Port of `ResultType` and `ResultTypeProvider`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ResultType {
    #[default]
    None,
    Triangulation,
    Failed,
    Blind,
    Divine,
    AllAdvancements,
}

/// What `ResultTypeProvider` looks at.
#[derive(Debug, Clone, Copy)]
pub struct ResultTypeInputs {
    pub all_advancements_mode_enabled: bool,
    /// `None` when there is no calculator result, otherwise whether it succeeded.
    pub calculator_result_success: Option<bool>,
    pub player_is_in_nether: bool,
    pub has_fossil: bool,
}

pub fn expected_result_type(inputs: ResultTypeInputs) -> ResultType {
    if inputs.all_advancements_mode_enabled {
        return ResultType::AllAdvancements;
    }
    match inputs.calculator_result_success {
        Some(true) => return ResultType::Triangulation,
        Some(false) => return ResultType::Failed,
        None => {}
    }
    if inputs.player_is_in_nether {
        return ResultType::Blind;
    }
    if inputs.has_fossil {
        return ResultType::Divine;
    }
    ResultType::None
}
