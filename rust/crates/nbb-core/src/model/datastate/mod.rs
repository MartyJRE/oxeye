//! Port of `model.datastate`: the undoable state (`FundamentalState`) and what is derived from it.

pub mod alladvancements;
pub mod boat;
pub mod calibrator;
pub mod result_type;

use crate::blind::BlindResult;
use crate::calculator::CalculatorResult;
use crate::divine::{DivineResult, Fossil};
use crate::endereye::EnderEyeThrow;
use crate::model::domainmodel::{DataComponent, FundamentalComponents, ListComponent};
use crate::position::PlayerPosition;
use crate::preferences::DefaultBoatType;
use crate::stronghold::ChunkPrediction;

use alladvancements::AllAdvancementsDataState;
use boat::BoatDataState;
use result_type::ResultType;

pub const MAX_THROWS: usize = 10;

/// Which fundamental components were modified; consumed once per executed action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    pub fossil: bool,
    pub throws: bool,
    pub player_position: bool,
    pub locked: bool,
    pub boat: bool,
    pub has_entered_end: bool,
    pub all_advancements_positions: bool,
}

impl Changes {
    pub fn any(self) -> bool {
        self != Changes::default()
    }

    pub fn merge(&mut self, other: Changes) {
        self.fossil |= other.fossil;
        self.throws |= other.throws;
        self.player_position |= other.player_position;
        self.locked |= other.locked;
        self.boat |= other.boat;
        self.has_entered_end |= other.has_entered_end;
        self.all_advancements_positions |= other.all_advancements_positions;
    }
}

/// All components that the domain model saves for undo (ids `fossil`, `throw_set`, `player_position`, `is_locked`,
/// `boat_*`, `aa_*` in Java).
#[derive(Debug, Clone, PartialEq)]
pub struct FundamentalState {
    pub fossil: DataComponent<Option<Fossil>>,
    pub throw_set: ListComponent<EnderEyeThrow>,
    pub player_position: DataComponent<Option<PlayerPosition>>,
    pub locked: DataComponent<bool>,
    pub boat: BoatDataState,
    pub all_advancements: AllAdvancementsDataState,
}

impl FundamentalState {
    pub fn new(default_boat_type: DefaultBoatType) -> Self {
        Self {
            fossil: DataComponent::new(None),
            throw_set: ListComponent::new(MAX_THROWS),
            player_position: DataComponent::new(None),
            locked: DataComponent::new(false),
            boat: BoatDataState::new(default_boat_type),
            all_advancements: AllAdvancementsDataState::new(),
        }
    }

    pub fn take_changes(&mut self) -> Changes {
        let (has_entered_end, all_advancements_positions) = self.all_advancements.take_modified();
        Changes {
            fossil: self.fossil.take_modified(),
            throws: self.throw_set.take_modified(),
            player_position: self.player_position.take_modified(),
            locked: self.locked.take_modified(),
            boat: self.boat.take_modified(),
            has_entered_end,
            all_advancements_positions,
        }
    }
}

impl FundamentalComponents for FundamentalState {
    fn reset(&mut self) {
        self.fossil.reset();
        self.throw_set.reset();
        self.player_position.reset();
        self.locked.reset();
        self.boat.reset();
        self.all_advancements.reset();
    }

    fn is_reset(&self) -> bool {
        self.fossil.is_reset()
            && self.throw_set.is_reset()
            && self.player_position.is_reset()
            && self.locked.is_reset()
            && self.boat.is_reset()
            && self.all_advancements.is_reset()
    }

    fn restore_from(&mut self, snapshot: &Self) {
        self.fossil.restore_from(&snapshot.fossil);
        self.throw_set.restore_from(&snapshot.throw_set);
        self.player_position.restore_from(&snapshot.player_position);
        self.locked.restore_from(&snapshot.locked);
        self.boat.restore_from(&snapshot.boat);
        self.all_advancements.restore_from(&snapshot.all_advancements);
    }

    fn take_modified(&mut self) -> bool {
        self.take_changes().any()
    }
}

/// The inferred components: recomputed from the fundamental state and the environment after every action.
#[derive(Debug, Clone, Default)]
pub struct DerivedState {
    pub calculator_result: Option<CalculatorResult>,
    pub top_prediction: Option<ChunkPrediction>,
    pub blind_result: Option<BlindResult>,
    pub divine_result: Option<DivineResult>,
    pub result_type: ResultType,
    pub all_advancements_mode_enabled: bool,
}
