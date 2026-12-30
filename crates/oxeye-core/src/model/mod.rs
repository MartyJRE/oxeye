//! Port of `ninjabrainbot.model`: the stateful domain layer.
//!
//! # State changes without observables
//!
//! Java wires `ObservableField`s with subscriptions and coalesces events under a write lock. Here
//! [`ModelState`] owns everything and is mutated through `&mut self` only, which is what an immediate-mode UI needs:
//! the app calls an input method (clipboard, hotkey, button, preferences, world change) and then reads plain
//! getters on every frame. Each input runs as one write transaction:
//!
//! 1. an [`Action`](actions::Action) mutates the undoable [`FundamentalState`](datastate::FundamentalState),
//!    whose components record whether they changed;
//! 2. the derived state (calculator, blind, divine result, result type, all advancements mode) is recomputed
//!    from exactly the inputs that changed, the way Java's internal subscriptions did;
//! 3. when the transaction ends, a snapshot is saved for undo if the state is new, and the information
//!    messages are updated for the events a Java external subscriber would have seen (at most one per
//!    transaction, in Java's locker order).
//!
//! [`ModelState::revision`] increases whenever anything observable changed, so a UI can skip repainting.

pub mod actions;
pub mod datastate;
pub mod domainmodel;
pub mod environment;
pub mod information;
pub mod input;
pub mod input_data;

use crate::blind::{BlindPosition, BlindResult};
use crate::calculator::{self, CalculatorResult};
use crate::divine::{DivineContext, DivineResult, Fossil};
use crate::endereye::{DetectedGameView, EnderEyeThrow};
use crate::position::{PlayerPosition, Position};
use crate::preferences::Preferences;
use crate::stronghold::ChunkPrediction;
use crate::structure_information::StructureInformation;
use crate::version::McVersion;

use actions::common::ResetAction;
use actions::{Action, ActionContext};
use datastate::alladvancements::AllAdvancementsStructureType;
use datastate::boat::BoatDataState;
use datastate::result_type::{expected_result_type, ResultType, ResultTypeInputs};
use datastate::{Changes, DerivedState, FundamentalState};
use domainmodel::DomainModel;
use environment::EnvironmentState;
use information::{InformationContext, InformationMessage, InformationMessageList, InformationProvider};

/// Which external events a transaction produced (at most one of each, like Java's `EventLocker`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModelEvents {
    pub calculator_result: bool,
    pub result_type: bool,
    pub standard_deviation_settings: bool,
}

/// Port of `ModelState` with its `DomainModel`, `ActionExecutor`, `EnvironmentState` and `DataState`.
#[derive(Debug, Clone)]
pub struct ModelState {
    preferences: Preferences,
    /// [`Preferences::effective`] of `preferences`: what everything in the model acts on.
    effective: Preferences,
    domain_model: DomainModel<FundamentalState>,
    environment_state: EnvironmentState,
    divine_context: DivineContext,
    derived: DerivedState,
    information: InformationMessageList,
    active_instance_mc_version: Option<McVersion>,
    detected_game_view: DetectedGameView,
    display_height: Option<f64>,
    action_executor_disabled: bool,
    revision: u64,
    domain_modifications: u64,
    last_events: ModelEvents,
}

impl ModelState {
    pub fn new(preferences: Preferences) -> Self {
        let preferences = preferences.clamped();
        let effective = preferences.effective();
        let environment_state = EnvironmentState::from_preferences(&effective);
        let mut model = Self {
            domain_model: DomainModel::new(FundamentalState::new(effective.default_boat_type)),
            environment_state,
            divine_context: DivineContext::new(None),
            derived: DerivedState::default(),
            information: InformationMessageList::new(),
            active_instance_mc_version: None,
            detected_game_view: DetectedGameView::default(),
            display_height: None,
            action_executor_disabled: false,
            revision: 0,
            domain_modifications: 0,
            last_events: ModelEvents::default(),
            preferences,
            effective,
        };
        model.update_derived(Changes::default(), false, &mut ModelEvents::default());
        model.raise_all_information();
        model
    }

    // ---- reading -------------------------------------------------------------------------------

    /// The stored preferences, as the settings show and save them.
    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    /// The preferences in effect, with verified-run mode's overrides applied ([`Preferences::effective`]).
    pub fn effective_preferences(&self) -> &Preferences {
        &self.effective
    }

    pub fn verified_run_mode(&self) -> bool {
        self.preferences.verified_run_mode
    }

    pub fn environment_state(&self) -> &EnvironmentState {
        &self.environment_state
    }

    pub fn fundamental_state(&self) -> &FundamentalState {
        self.domain_model.state()
    }

    pub fn domain_model(&self) -> &DomainModel<FundamentalState> {
        &self.domain_model
    }

    pub fn divine_context(&self) -> &DivineContext {
        &self.divine_context
    }

    pub fn throws(&self) -> &[EnderEyeThrow] {
        self.fundamental_state().throw_set.get()
    }

    pub fn player_position(&self) -> Option<&PlayerPosition> {
        self.fundamental_state().player_position.get().as_ref()
    }

    pub fn locked(&self) -> bool {
        *self.fundamental_state().locked.get()
    }

    pub fn fossil(&self) -> Option<Fossil> {
        *self.fundamental_state().fossil.get()
    }

    pub fn boat_data_state(&self) -> &BoatDataState {
        &self.fundamental_state().boat
    }

    pub fn calculator_result(&self) -> Option<&CalculatorResult> {
        self.derived.calculator_result.as_ref()
    }

    pub fn top_prediction(&self) -> Option<&ChunkPrediction> {
        self.derived.top_prediction.as_ref()
    }

    /// Why the triangulation failed, when it did.
    pub fn failure_reason(&self) -> Option<calculator::FailureReason> {
        self.calculator_result().and_then(CalculatorResult::failure_reason)
    }

    pub fn blind_result(&self) -> Option<&BlindResult> {
        self.derived.blind_result.as_ref()
    }

    pub fn divine_result(&self) -> Option<&DivineResult> {
        self.derived.divine_result.as_ref()
    }

    pub fn result_type(&self) -> ResultType {
        self.derived.result_type
    }

    pub fn all_advancements_mode_enabled(&self) -> bool {
        self.derived.all_advancements_mode_enabled
    }

    pub fn has_entered_end(&self) -> bool {
        *self.fundamental_state().all_advancements.has_entered_end.get()
    }

    /// `IDataState.getBestCertainty`.
    pub fn best_certainty(&self) -> f64 {
        match self.calculator_result() {
            Some(result) if result.success() => result.best_prediction().chunk.weight,
            _ => 0.0,
        }
    }

    /// The stored (or, for the stronghold, predicted) position of a structure.
    pub fn all_advancements_position(&self, structure_type: AllAdvancementsStructureType) -> Option<Position> {
        if structure_type == AllAdvancementsStructureType::Stronghold {
            return self.top_prediction().map(ChunkPrediction::position);
        }
        self.fundamental_state().all_advancements.position(structure_type)
    }

    /// Distance and angles from the player to the structure; `None` without a position. Without a player
    /// (a general location from F3+I can come first) Java's never-updated zeros apply.
    pub fn all_advancements_structure_information(
        &self,
        structure_type: AllAdvancementsStructureType,
    ) -> Option<StructureInformation> {
        let position = self.all_advancements_position(structure_type)?;
        Some(match self.player_position() {
            Some(player) => StructureInformation::new(&position, player),
            None => StructureInformation {
                overworld_distance: 0,
                travel_angle: 0.0,
                travel_angle_difference: 0.0,
                player_is_in_nether: false,
            },
        })
    }

    pub fn information_messages(&self) -> impl Iterator<Item = &InformationMessage> {
        self.information.messages()
    }

    pub fn information_message_list(&self) -> &InformationMessageList {
        &self.information
    }

    /// Increases whenever anything a UI shows may have changed.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Counts the transactions that modified the undoable domain state, which is when Java's
    /// `IDomainModel.whenModified` fires. Unlike [`revision`](Self::revision) it ignores preference changes.
    pub fn domain_modifications(&self) -> u64 {
        self.domain_modifications
    }

    /// The events of the most recent transaction.
    pub fn last_events(&self) -> ModelEvents {
        self.last_events
    }

    // ---- writing -------------------------------------------------------------------------------

    /// `ActionExecutor.executeImmediately`: runs the actions as one undo step.
    pub fn execute_immediately(&mut self, actions: &[&dyn Action]) {
        if self.action_executor_disabled {
            return;
        }
        let mut events = ModelEvents::default();
        let mut any_change = false;
        let mut domain_modified = false;
        for action in actions {
            {
                let mut ctx = ActionContext {
                    state: self.domain_model.state_mut(),
                    preferences: &self.effective,
                    result_type: self.derived.result_type,
                };
                action.execute(&mut ctx);
            }
            let changes = self.domain_model.state_mut().take_changes();
            if changes.any() {
                self.domain_model.mark_modified();
                any_change = true;
                domain_modified = true;
            }
            any_change |= self.update_derived(changes, false, &mut events);
        }
        self.domain_model.release_write_lock();
        self.domain_modifications += u64::from(domain_modified);
        self.finish_transaction(events, any_change);
    }

    /// `ActionExecutor.disable`: ignore all actions until [`enable_actions`](Self::enable_actions).
    pub fn disable_actions(&mut self) {
        assert!(!self.action_executor_disabled);
        self.action_executor_disabled = true;
    }

    pub fn enable_actions(&mut self) {
        assert!(self.action_executor_disabled);
        self.action_executor_disabled = false;
    }

    /// `ResetAction` as an undo step.
    pub fn reset(&mut self) {
        self.execute_immediately(&[&ResetAction]);
    }

    pub fn undo(&mut self) {
        self.restore(|domain_model| domain_model.undo());
    }

    pub fn redo(&mut self) {
        self.restore(|domain_model| domain_model.redo());
    }

    pub fn can_undo(&self) -> bool {
        self.domain_model.history().has_previous_snapshot()
    }

    pub fn can_redo(&self) -> bool {
        self.domain_model.history().has_next_snapshot()
    }

    pub fn delete_history(&mut self) {
        self.domain_model.delete_history();
    }

    fn restore(&mut self, step: impl FnOnce(&mut DomainModel<FundamentalState>) -> bool) {
        if !step(&mut self.domain_model) {
            return;
        }
        let changes = self.domain_model.state_mut().take_changes();
        self.domain_modifications += u64::from(changes.any());
        let mut events = ModelEvents::default();
        let derived_changed = self.update_derived(changes, false, &mut events);
        self.finish_transaction(events, changes.any() || derived_changed);
    }

    /// Applies new preferences, with the same consequences as Java's preference subscriptions.
    pub fn update_preferences(&mut self, preferences: Preferences) {
        let stored = preferences.clamped();
        let stored_changed = stored != self.preferences;
        let verified_changed = stored.verified_run_mode != self.preferences.verified_run_mode;
        let new = stored.effective();
        self.preferences = stored;
        let old = std::mem::replace(&mut self.effective, new.clone());

        let std_changed = old.sigma != new.sigma
            || old.sigma_alt != new.sigma_alt
            || old.sigma_manual != new.sigma_manual
            || old.sigma_boat != new.sigma_boat
            || old.sigma_zoomed != new.sigma_zoomed
            || old.sigma_by_view != new.sigma_by_view;
        let calculator_settings_changed = old.use_adv_statistics != new.use_adv_statistics
            || old.mc_version != new.mc_version
            || old.stronghold_model != new.stronghold_model;
        let mut any_change = false;

        if std_changed || calculator_settings_changed || verified_changed {
            let environment = EnvironmentState::from_preferences(&new);
            self.environment_state.calculator_settings = environment.calculator_settings;
            self.environment_state.standard_deviation_settings = environment.standard_deviation_settings;
            if std_changed {
                self.last_events = ModelEvents { standard_deviation_settings: true, ..ModelEvents::default() };
                self.with_information(|info, ctx| info.on_standard_deviation_settings_changed(ctx));
                any_change = true;
            }
            self.environment_state.calculator = environment.calculator;
            let mut events = ModelEvents::default();
            any_change |= self.update_derived(Changes::default(), true, &mut events);
            self.finish_transaction(events, any_change);
        }
        if old.all_advancements != new.all_advancements {
            self.environment_state.all_advancements_mode_enabled = new.all_advancements;
            let mut events = ModelEvents::default();
            let derived_changed = self.update_derived(Changes::default(), false, &mut events);
            self.finish_transaction(events, derived_changed);
        }
        if old.default_boat_type != new.default_boat_type {
            self.domain_model.rewrite_all(|state| state.boat.set_default_type(new.default_boat_type));
            let state = self.domain_model.state_mut();
            let changes = state.take_changes();
            if changes.any() {
                self.domain_model.mark_modified();
                self.domain_model.release_write_lock();
                let mut events = ModelEvents::default();
                self.update_derived(changes, false, &mut events);
                self.finish_transaction(events, true);
            }
        }
        if old.use_precise_angle != new.use_precise_angle && !new.use_precise_angle {
            input::HotkeyInputHandler::reset_boat_state(self);
        }
        if old.information_mismeasure_enabled != new.information_mismeasure_enabled {
            self.raise_information(InformationProvider::MismeasureWarning);
        }
        if old.information_direction_help_enabled != new.information_direction_help_enabled {
            self.raise_information(InformationProvider::NextThrowDirection);
        }
        if old.information_combined_certainty_enabled != new.information_combined_certainty_enabled {
            self.raise_information(InformationProvider::CombinedCertainty);
        }
        if old.information_portal_linking_enabled != new.information_portal_linking_enabled {
            self.raise_information(InformationProvider::PortalLinkingWarning);
        }
        if old.mc_version != new.mc_version {
            self.raise_information(InformationProvider::McVersionWarning);
        }
        if old.sigma != new.sigma || old.sigma_manual != new.sigma_manual {
            self.raise_information(InformationProvider::NextThrowDirection);
        }
        if stored_changed {
            self.revision += 1;
        }
    }

    /// The Minecraft version of the active instance, used by the version mismatch warning.
    pub fn set_active_instance_mc_version(&mut self, mc_version: Option<McVersion>) {
        self.active_instance_mc_version = mc_version;
        self.raise_information(InformationProvider::McVersionWarning);
        self.revision += 1;
    }

    /// The game window height and FOV read just before the next input; copied onto new detailed throws.
    /// Not part of the undoable state and does not change the revision.
    pub fn set_detected_game_view(&mut self, view: DetectedGameView) {
        self.detected_game_view = view;
    }

    pub fn detected_game_view(&self) -> DetectedGameView {
        self.detected_game_view
    }

    /// Height in physical pixels of the display the game runs on, which tells a tall (zoomed) game window apart.
    /// Not part of the undoable state and does not change the revision.
    pub fn set_display_height(&mut self, height: Option<f64>) {
        self.display_height = height;
    }

    pub fn display_height(&self) -> Option<f64> {
        self.display_height
    }

    // ---- internals -----------------------------------------------------------------------------

    /// Recomputes what depends on the changed inputs. Returns whether any derived value changed.
    fn update_derived(&mut self, changes: Changes, calculator_changed: bool, events: &mut ModelEvents) -> bool {
        let mut derived_changed = false;
        if changes.fossil {
            self.divine_context.set_fossil(*self.domain_model.state().fossil.get());
        }
        let state = self.domain_model.state();
        let calculator = &self.environment_state.calculator;
        let calculator_dirty = changes.throws || changes.fossil || calculator_changed;
        if calculator_dirty {
            let throws = state.throw_set.get();
            let result = if self.preferences.verified_run_mode {
                calculator.triangulate(&verified_run_throws(throws), &self.divine_context)
            } else {
                calculator.triangulate(throws, &self.divine_context)
            };
            // A fresh Java result object is always a change, except null replacing null.
            if result.is_some() || self.derived.calculator_result.is_some() {
                events.calculator_result = true;
                derived_changed = true;
            }
            self.derived.top_prediction = result.as_ref().filter(|r| r.success()).map(|r| *r.best_prediction());
            self.derived.calculator_result = result;
        }
        if calculator_dirty || changes.player_position {
            let player = state.player_position.get().as_ref();
            let throws_empty = state.throw_set.is_empty();
            let player_in_nether = player.is_some_and(PlayerPosition::is_in_nether);
            self.derived.blind_result = match player {
                Some(player) if throws_empty && player_in_nether => {
                    Some(calculator.blind(BlindPosition::from_player_position(player), &self.divine_context))
                }
                _ => None,
            };
            self.derived.divine_result =
                if !throws_empty || player_in_nether { None } else { calculator.divine(&self.divine_context) };
            derived_changed = true;
        }
        let all_advancements_mode_enabled =
            self.environment_state.all_advancements_mode_enabled && *state.all_advancements.has_entered_end.get();
        derived_changed |= all_advancements_mode_enabled != self.derived.all_advancements_mode_enabled;
        self.derived.all_advancements_mode_enabled = all_advancements_mode_enabled;
        let result_type = expected_result_type(ResultTypeInputs {
            all_advancements_mode_enabled,
            calculator_result_success: self.derived.calculator_result.as_ref().map(CalculatorResult::success),
            player_is_in_nether: state.player_position.get().as_ref().is_some_and(PlayerPosition::is_in_nether),
            has_fossil: state.fossil.get().is_some(),
        });
        if result_type != self.derived.result_type {
            self.derived.result_type = result_type;
            events.result_type = true;
            derived_changed = true;
        }
        derived_changed
    }

    fn finish_transaction(&mut self, events: ModelEvents, changed: bool) {
        if !changed && events == ModelEvents::default() {
            return;
        }
        self.revision += 1;
        self.last_events = events;
        if events.calculator_result {
            self.with_information(|info, ctx| info.on_calculator_result_changed(ctx));
        }
        if events.result_type {
            self.with_information(|info, ctx| info.on_result_type_changed(ctx));
        }
    }

    fn with_information(&mut self, f: impl FnOnce(&mut InformationMessageList, &InformationContext)) {
        let ctx = InformationContext {
            throws: self.domain_model.state().throw_set.get(),
            calculator_result: self.derived.calculator_result.as_ref(),
            result_type: self.derived.result_type,
            standard_deviation_settings: &self.environment_state.standard_deviation_settings,
            preferences: &self.effective,
            active_instance_mc_version: self.active_instance_mc_version,
        };
        f(&mut self.information, &ctx);
    }

    fn raise_information(&mut self, provider: InformationProvider) {
        self.with_information(|info, ctx| info.raise(provider, ctx));
    }

    fn raise_all_information(&mut self) {
        self.with_information(|info, ctx| info.raise_all(ctx));
    }
}

/// Throws as Ninjabrain Bot 1.5.2 sees them: without oxeye's trust overrides and zoomed σ. Toggling verified-run mode
/// needs an empty throw list, so this only matters for state restored from a file written outside the mode.
fn verified_run_throws(throws: &[EnderEyeThrow]) -> Vec<EnderEyeThrow> {
    throws.iter().map(|t| t.with_trust(crate::endereye::ThrowTrust::Auto).with_zoomed(false)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::actions::endereye::{AddEnderEyeThrowAction, ChangeLastAngleAction};
    use crate::model::input::{HotkeyInputHandler, PlayerPositionInputHandler};
    use crate::model::input_data::Hotkey;
    use crate::position::Dimension;

    fn position(x: f64, z: f64, yaw: f64) -> PlayerPosition {
        PlayerPosition {
            x_in_player_dimension: x,
            z_in_player_dimension: z,
            y_in_player_dimension: Some(80.0),
            horizontal_angle: yaw,
            vertical_angle: Some(-31.0),
            dimension: Dimension::Overworld,
            correction_increments: 0,
        }
    }

    fn model_with_throws(n: usize) -> ModelState {
        let mut model = ModelState::new(Preferences::default());
        for i in 0..n {
            PlayerPositionInputHandler::on_new_detailed_player_position_inputted(
                &mut model,
                position(1000.0 + 50.0 * i as f64, 1000.0, 45.0 + i as f64),
            );
        }
        model
    }

    #[test]
    fn the_throw_list_holds_ten_throws() {
        let model = model_with_throws(12);
        assert_eq!(model.throws().len(), 10);
    }

    #[test]
    fn a_new_action_after_undo_discards_the_redo_history() {
        let mut model = model_with_throws(3);
        model.undo();
        assert_eq!(model.throws().len(), 2);
        assert!(model.can_redo());
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, position(2000.0, 10.0, 12.0));
        assert!(!model.can_redo());
        model.redo();
        assert_eq!(model.throws().len(), 3);
        assert_eq!(model.throws()[2].x, 2000.0);
    }

    #[test]
    fn joint_actions_are_one_undo_step() {
        let mut model = ModelState::new(Preferences::default());
        let throw = EnderEyeThrow::normal(&position(1000.0, 1000.0, 45.0), 0.0);
        model.execute_immediately(&[&AddEnderEyeThrowAction::new(throw), &ChangeLastAngleAction::new(2)]);
        assert_eq!(model.throws()[0].correction_increments, 2);
        model.undo();
        assert!(model.throws().is_empty());
    }

    #[test]
    fn locked_state_blocks_changes_but_not_the_lock_toggle() {
        let mut model = model_with_throws(1);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Lock);
        assert!(model.locked());
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Increment);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Reset);
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, position(5.0, 5.0, 5.0));
        assert_eq!(model.throws().len(), 1);
        assert_eq!(model.throws()[0].correction_increments, 0);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Lock);
        assert!(!model.locked());
    }

    #[test]
    fn disabled_executor_ignores_actions() {
        let mut model = ModelState::new(Preferences::default());
        model.disable_actions();
        model.execute_immediately(&[&actions::common::SetLockedAction::new(true)]);
        assert!(!model.locked());
        model.enable_actions();
        model.execute_immediately(&[&actions::common::SetLockedAction::new(true)]);
        assert!(model.locked());
    }

    #[test]
    fn preference_changes_recompute_and_bump_the_revision() {
        let mut model = model_with_throws(2);
        let before = model.revision();
        let sigma_before = model.calculator_result().unwrap().best_prediction().chunk.weight;
        let mut preferences = model.preferences().clone();
        preferences.sigma = 0.5;
        model.update_preferences(preferences);
        assert!(model.revision() > before);
        assert_ne!(model.calculator_result().unwrap().best_prediction().chunk.weight, sigma_before);
        assert_eq!(model.environment_state().standard_deviation_settings.std, 0.5);
    }

    #[test]
    fn turning_off_precise_angle_resets_the_boat_state() {
        use crate::model::datastate::boat::BoatState;
        let preferences = Preferences { use_precise_angle: true, ..Preferences::default() };
        let mut model = ModelState::new(preferences.clone());
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Boat);
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Measuring);
        model.update_preferences(Preferences { use_precise_angle: false, ..preferences });
        assert_eq!(model.boat_data_state().boat_state(), BoatState::None);
        assert!(!model.boat_data_state().entering_boat());
    }

    /// Yaw from (x, z) to chunk (100, 60) plus `error` degrees.
    fn aimed(x: f64, z: f64, error: f64) -> PlayerPosition {
        let coord = f64::from(McVersion::Pre119.stronghold_chunk_coord());
        let yaw = -crate::math::atan2(1600.0 + coord - x, 960.0 + coord - z).to_degrees();
        position(x, z, yaw + error)
    }

    fn robust_model_with_botched_first_throw() -> ModelState {
        use crate::preferences::StrongholdModelType;
        let preferences = Preferences {
            stronghold_model: StrongholdModelType::Robust,
            sigma: 0.01,
            information_mismeasure_enabled: true,
            ..Preferences::default()
        };
        let mut model = ModelState::new(preferences);
        for (x, z, error) in [(300.0, 200.0, 1.5), (500.0, -100.0, 0.004), (100.0, 500.0, -0.003)] {
            PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(x, z, error));
        }
        model
    }

    #[test]
    fn the_robust_model_reports_a_botched_throw_instead_of_a_mismeasure() {
        let model = robust_model_with_botched_first_throw();
        let best = model.top_prediction().unwrap().chunk;
        assert_eq!((best.x, best.z), (100, 60));
        assert_eq!(model.calculator_result().unwrap().suspected_throws(), vec![0]);
        let kinds: Vec<_> = model.information_messages().map(|m| m.kind).collect();
        assert!(kinds.contains(&information::InformationMessageKind::SuspectedThrow { eye: 1 }), "{kinds:?}");
        assert!(!kinds.contains(&information::InformationMessageKind::Mismeasure), "{kinds:?}");
    }

    #[test]
    fn ignoring_the_last_throw_is_an_undoable_toggle() {
        use crate::endereye::ThrowTrust;
        let mut model = robust_model_with_botched_first_throw();
        let weight = model.top_prediction().unwrap().chunk.weight;
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::ToggleIgnoreLastThrow);
        assert_eq!(model.throws()[2].trust, ThrowTrust::Ignored);
        assert_ne!(model.top_prediction().map(|p| p.chunk.weight), Some(weight));
        model.undo();
        assert_eq!(model.throws()[2].trust, ThrowTrust::Auto);
        assert_eq!(model.top_prediction().unwrap().chunk.weight, weight);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::ToggleIgnoreLastThrow);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::ToggleIgnoreLastThrow);
        assert_eq!(model.throws()[2].trust, ThrowTrust::Auto);
    }

    #[test]
    fn trusting_a_suspected_throw_puts_it_back_in() {
        use crate::endereye::ThrowTrust;
        use crate::model::input::ButtonInputHandler;
        let mut model = robust_model_with_botched_first_throw();
        ButtonInputHandler::on_toggle_trust_throw_button_pressed(&mut model, 0);
        assert_eq!(model.throws()[0].trust, ThrowTrust::Trusted);
        assert!(!model.calculator_result().unwrap().suspected_throws().contains(&0));
        ButtonInputHandler::on_toggle_ignore_throw_button_pressed(&mut model, 0);
        assert_eq!(model.throws()[0].trust, ThrowTrust::Ignored);
        let best = model.top_prediction().unwrap().chunk;
        assert_eq!((best.x, best.z), (100, 60));
    }

    #[test]
    fn the_classic_model_fails_on_a_botched_throw_until_it_is_ignored() {
        let mut model = robust_model_with_botched_first_throw();
        let preferences = Preferences {
            stronghold_model: crate::preferences::StrongholdModelType::Classic,
            ..model.preferences().clone()
        };
        model.update_preferences(preferences);
        let result = model.calculator_result().unwrap();
        assert!(result.throw_outliers().is_empty());
        assert!(!result.success());
        crate::model::input::ButtonInputHandler::on_toggle_ignore_throw_button_pressed(&mut model, 0);
        let best = model.top_prediction().unwrap().chunk;
        assert_eq!((best.x, best.z), (100, 60));
    }

    #[test]
    fn tall_adjustment_without_a_detected_view_falls_back_to_the_manual_settings() {
        use crate::preferences::{AngleAdjustmentType, StrongholdModelType};
        let preferences = Preferences {
            angle_adjustment_type: AngleAdjustmentType::Tall,
            stronghold_model: StrongholdModelType::Robust,
            ..Preferences::default()
        };
        let mut model = ModelState::new(preferences);
        model.set_detected_game_view(DetectedGameView::default());
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Increment);
        let expected = actions::endereye::tall_step_degrees(30.0, 16384.0, -31.0);
        assert!((model.throws()[0].correction - expected).abs() < 1e-12);
        assert!(model.calculator_result().is_some());
    }

    fn verified() -> Preferences {
        Preferences {
            verified_run_mode: true,
            stronghold_model: crate::preferences::StrongholdModelType::Robust,
            half_step_hotkeys: true,
            ..Preferences::default()
        }
    }

    #[test]
    fn verified_run_mode_uses_the_classic_model_without_changing_the_stored_choice() {
        use crate::preferences::StrongholdModelType;
        use crate::settings::StrongholdModel;
        let mut model = ModelState::new(verified());
        assert_eq!(model.environment_state().calculator_settings.stronghold_model, StrongholdModel::Classic);
        assert_eq!(model.preferences().stronghold_model, StrongholdModelType::Robust);
        let off = Preferences { verified_run_mode: false, ..model.preferences().clone() };
        model.update_preferences(off);
        assert!(matches!(model.environment_state().calculator_settings.stronghold_model, StrongholdModel::Robust(_)));
    }

    #[test]
    fn hotkeys_beyond_ninjabrain_1_5_2_do_nothing_in_verified_run_mode() {
        let mut model = ModelState::new(verified());
        for (x, z, error) in [(300.0, 200.0, 1.5), (500.0, -100.0, 0.004)] {
            PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(x, z, error));
        }
        let before = model.throws().to_vec();
        let revision = model.revision();
        for hotkey in crate::model::input_data::Hotkey::ALL.into_iter().filter(|h| !h.in_ninjabrain_1_5_2()) {
            HotkeyInputHandler::on_hotkey(&mut model, hotkey);
            assert_eq!(model.throws(), before.as_slice(), "{hotkey:?}");
        }
        assert_eq!(model.revision(), revision);
        HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Increment);
        assert_eq!(model.throws()[1].correction_increments, 1, "1.5.2's own hotkeys still work");
    }

    #[test]
    fn trust_and_ignore_clicks_do_nothing_in_verified_run_mode() {
        use crate::model::input::ButtonInputHandler;
        let mut model = ModelState::new(verified());
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
        let revision = model.revision();
        assert!(!ButtonInputHandler::trust_overrides_available(&model));
        ButtonInputHandler::on_toggle_ignore_throw_button_pressed(&mut model, 0);
        ButtonInputHandler::on_toggle_trust_throw_button_pressed(&mut model, 0);
        assert_eq!(model.throws()[0].trust, crate::endereye::ThrowTrust::Auto);
        assert_eq!(model.revision(), revision);
    }

    #[test]
    fn verified_run_mode_records_no_game_view_and_calculates_without_overrides() {
        use crate::endereye::ThrowTrust;
        let mut model = ModelState::new(verified());
        model.set_detected_game_view(DetectedGameView { height: Some(16384.0), fov: Some(70.0) });
        model.set_display_height(Some(1080.0));
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
        let throw = model.throws()[0];
        assert_eq!((throw.detected_height, throw.detected_fov, throw.zoomed), (None, None, false));

        // A state restored from a file written outside the mode: overrides are not applied.
        let classic = ModelState::new(Preferences { verified_run_mode: false, ..verified().effective() });
        let mut restored = ModelState::new(verified());
        let throws = [aimed(300.0, 200.0, 1.5), aimed(500.0, -100.0, 0.004), aimed(100.0, 500.0, -0.003)];
        let mut plain = classic.clone();
        for position in throws {
            let ignored = EnderEyeThrow::normal(&position, 0.0).with_trust(ThrowTrust::Ignored).with_zoomed(true);
            restored.execute_immediately(&[&AddEnderEyeThrowAction::new(ignored)]);
            plain.execute_immediately(&[&AddEnderEyeThrowAction::new(EnderEyeThrow::normal(&position, 0.0))]);
        }
        let weights =
            |m: &ModelState| m.calculator_result().unwrap().top_chunks().iter().map(|c| c.weight).collect::<Vec<_>>();
        assert_eq!(weights(&restored), weights(&plain));
    }

    fn zoomed_model() -> ModelState {
        let mut model = ModelState::new(Preferences { sigma: 0.1, sigma_zoomed: 0.005, ..Preferences::default() });
        model.set_display_height(Some(1080.0));
        model
    }

    #[test]
    fn a_throw_measured_in_a_tall_view_records_and_uses_the_zoomed_sigma() {
        let mut model = zoomed_model();
        model.set_detected_game_view(DetectedGameView { height: Some(1080.0), fov: Some(70.0) });
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
        model.set_detected_game_view(DetectedGameView { height: Some(16384.0), fov: Some(30.0) });
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(500.0, -100.0, 0.0));
        let std = model.environment_state().standard_deviation_settings;
        let zoomed: Vec<bool> = model.throws().iter().map(|t| t.zoomed).collect();
        assert_eq!(zoomed, [false, true]);
        assert_eq!(model.throws()[0].standard_deviation(&std), f64::from(0.1f32));
        assert_eq!(model.throws()[1].standard_deviation(&std), f64::from(0.005f32));

        // Recorded on the throw: a later display or window change does not reclassify it, and undo/redo keep it.
        model.set_display_height(Some(10000.0));
        model.undo();
        model.redo();
        assert_eq!(model.throws().iter().map(|t| t.zoomed).collect::<Vec<_>>(), [false, true]);
        let json = serde_json::to_string(&model.throws()[1]).unwrap();
        assert_eq!(serde_json::from_str::<EnderEyeThrow>(&json).unwrap(), model.throws()[1]);
        assert!(!serde_json::to_string(&model.throws()[0]).unwrap().contains("zoomed"), "additive: absent when off");

        // Switching the preference off gives recorded zoomed throws the normal σ again.
        let off = Preferences { sigma_by_view: false, ..model.preferences().clone() };
        model.update_preferences(off);
        let std = model.environment_state().standard_deviation_settings;
        assert_eq!(model.throws()[1].standard_deviation(&std), f64::from(0.1f32));
    }

    /// Toolscreen's EyeZoom renders 384x16384 while the window keeps the size of the display.
    #[test]
    fn eyezoom_in_a_window_of_normal_size_steps_by_one_zoomed_pixel() {
        use crate::model::actions::endereye::tall_step_degrees;
        use crate::preferences::AngleAdjustmentType;
        for auto_detect_game_view in [true, false] {
            let mut model = ModelState::new(Preferences {
                angle_adjustment_type: AngleAdjustmentType::Tall,
                auto_detect_game_view,
                ..Preferences::default()
            });
            model.set_display_height(Some(1440.0));
            model.set_detected_game_view(DetectedGameView { height: Some(1440.0), fov: Some(30.0) });
            PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
            assert!(model.throws()[0].zoomed);
            for _ in 0..3 {
                HotkeyInputHandler::on_hotkey(&mut model, Hotkey::Increment);
            }
            let throw = &model.throws()[0];
            let pixels = 3.0 * tall_step_degrees(30.0, 16384.0, throw.vertical_angle);
            assert!((throw.correction - pixels).abs() < 1e-12, "{} instead of {pixels}", throw.correction);
            assert!(pixels < 0.01);
        }
    }

    #[test]
    fn the_configured_tall_height_counts_as_zoomed_and_boat_throws_never_do() {
        let mut model = zoomed_model();
        model.set_display_height(None);
        model.set_detected_game_view(DetectedGameView { height: Some(16384.0), fov: None });
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(300.0, 200.0, 0.0));
        assert!(model.throws()[0].zoomed);
        let boat = EnderEyeThrow::new(0.0, 0.0, 10.0, -31.0, 0.0, 0, crate::endereye::EnderEyeThrowType::Boat)
            .with_detected_view(DetectedGameView { height: Some(16384.0), fov: None });
        assert!(!crate::model::input::EnderEyeThrowFactory::uses_zoomed_sigma(
            model.effective_preferences(),
            &boat,
            Some(1080.0)
        ));
        let without_detection = Preferences { auto_detect_game_view: false, ..model.preferences().clone() };
        model.update_preferences(without_detection);
        PlayerPositionInputHandler::on_new_detailed_player_position_inputted(&mut model, aimed(500.0, -100.0, 0.0));
        assert!(!model.throws()[1].zoomed, "nothing is classified without game view detection");
    }

    #[test]
    fn green_boat_starts_with_a_valid_zero_angle() {
        use crate::model::datastate::boat::BoatState;
        use crate::preferences::DefaultBoatType;
        let model =
            ModelState::new(Preferences { default_boat_type: DefaultBoatType::Green, ..Preferences::default() });
        assert_eq!(model.boat_data_state().boat_state(), BoatState::Valid);
        assert_eq!(model.boat_data_state().boat_angle(), Some(0.0));
        assert!(model.domain_model().is_reset());
    }
}
