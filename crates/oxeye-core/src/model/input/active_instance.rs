use crate::model::actions::alladvancements::SetHasEnteredEndAction;
use crate::model::actions::common::ResetAction;
use crate::model::input_data::MinecraftWorld;
use crate::model::ModelState;
use crate::preferences::AllAdvancementsToggleType;

/// Listens to active instance changes and decides if/how they affect the data state.
#[derive(Debug, Clone, Default)]
pub struct ActiveInstanceInputHandler {
    last_active_minecraft_world: Option<MinecraftWorld>,
}

impl ActiveInstanceInputHandler {
    pub fn new(active_minecraft_world: Option<MinecraftWorld>) -> Self {
        Self { last_active_minecraft_world: active_minecraft_world }
    }

    /// The whole of Java's sequence when the active world observable is set: the change, the modification
    /// notification, then the instance (for the version warning). Equal worlds are not a change.
    pub fn on_new_active_world(&mut self, model: &mut ModelState, world: Option<MinecraftWorld>) {
        if self.last_active_minecraft_world == world {
            return;
        }
        self.on_active_minecraft_world_changed(model, world.clone());
        self.on_active_minecraft_world_modified(model, world.as_ref());
        model.set_active_instance_mc_version(world.and_then(|w| w.mc_version));
    }

    pub fn on_active_minecraft_world_changed(&mut self, model: &mut ModelState, new_world: Option<MinecraftWorld>) {
        if self.should_reset(model) {
            model.execute_immediately(&[&ResetAction]);
        }
        self.last_active_minecraft_world = new_world;
    }

    fn should_reset(&self, model: &ModelState) -> bool {
        if model.locked() {
            return false;
        }
        if model.domain_model().is_reset() {
            return false;
        }
        if !model.effective_preferences().auto_reset_when_changing_instance {
            return false;
        }
        if self.last_active_minecraft_world.is_none() {
            return false;
        }
        // Alt-tabbing is frequent in AA mode, and an accidental reset would be costly.
        !model.all_advancements_mode_enabled()
    }

    /// The active world file was written to (for example after the player entered the end).
    pub fn on_active_minecraft_world_modified(&self, model: &mut ModelState, world: Option<&MinecraftWorld>) {
        if model.effective_preferences().all_advancements_toggle_type == AllAdvancementsToggleType::Automatic {
            // Never go from entered to not entered automatically.
            if world.is_some_and(|w| w.has_entered_end) {
                model.execute_immediately(&[&SetHasEnteredEndAction::new(true)]);
            }
        }
    }
}
