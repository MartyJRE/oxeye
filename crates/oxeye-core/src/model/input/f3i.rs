use crate::divine::Fossil;
use crate::model::actions::alladvancements::SetAllAdvancementsGeneralLocationAction;
use crate::model::actions::common::SetFossilAction;
use crate::model::input_data::F3IData;
use crate::model::ModelState;

/// Decides how F3+I inputs enter the data state.
pub struct F3ILocationInputHandler;

impl F3ILocationInputHandler {
    pub fn on_new_f3i_location(model: &mut ModelState, f3i_data: F3IData) {
        if model.locked() {
            return;
        }
        if model.all_advancements_mode_enabled() {
            // Only 1.20+ AA mode uses the general location.
            if model.effective_preferences().one_dot_twenty_plus_aa && model.effective_preferences().all_advancements {
                model.execute_immediately(&[&SetAllAdvancementsGeneralLocationAction::new(f3i_data)]);
            }
        } else {
            let fossil = Fossil::try_create_from_f3i(f3i_data.x, f3i_data.z);
            model.execute_immediately(&[&SetFossilAction::new(fossil)]);
        }
    }
}
