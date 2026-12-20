//! Port of `datastate.alladvancements`. The stored part is [`AllAdvancementsDataState`]; the structure
//! information is computed from it on demand with [`StructureInformation`].

use serde::{Deserialize, Serialize};

use crate::model::domainmodel::DataComponent;
use crate::position::Position;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AllAdvancementsStructureType {
    Spawn,
    Outpost,
    Monument,
    Stronghold,
    DeepDark,
    CityQuery,
    ShulkerTransport,
    GeneralLocation,
}

impl AllAdvancementsStructureType {
    pub const ALL: [AllAdvancementsStructureType; 8] = [
        AllAdvancementsStructureType::Spawn,
        AllAdvancementsStructureType::Outpost,
        AllAdvancementsStructureType::Monument,
        AllAdvancementsStructureType::Stronghold,
        AllAdvancementsStructureType::DeepDark,
        AllAdvancementsStructureType::CityQuery,
        AllAdvancementsStructureType::ShulkerTransport,
        AllAdvancementsStructureType::GeneralLocation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AllAdvancementsStructureType::Spawn => "Spawn",
            AllAdvancementsStructureType::Outpost => "Outpost",
            AllAdvancementsStructureType::Monument => "Monument",
            AllAdvancementsStructureType::Stronghold => "Stronghold",
            AllAdvancementsStructureType::DeepDark => "DeepDark",
            AllAdvancementsStructureType::CityQuery => "CityQuery",
            AllAdvancementsStructureType::ShulkerTransport => "ShulkerTransport",
            AllAdvancementsStructureType::GeneralLocation => "GeneralLocation",
        }
    }
}

/// The undoable data of `AllAdvancementsDataState`. The stronghold has no stored position, it follows the
/// top prediction.
#[derive(Debug, Clone, PartialEq)]
pub struct AllAdvancementsDataState {
    pub has_entered_end: DataComponent<bool>,
    positions: [DataComponent<Option<Position>>; 8],
}

impl Default for AllAdvancementsDataState {
    fn default() -> Self {
        Self::new()
    }
}

impl AllAdvancementsDataState {
    pub fn new() -> Self {
        Self {
            has_entered_end: DataComponent::new(false),
            positions: std::array::from_fn(|_| DataComponent::new(None)),
        }
    }

    /// Panics for [`AllAdvancementsStructureType::Stronghold`], as Java throws.
    pub fn position(&self, structure_type: AllAdvancementsStructureType) -> Option<Position> {
        *self.component(structure_type).get()
    }

    pub fn set_position(&mut self, structure_type: AllAdvancementsStructureType, position: Option<Position>) {
        self.component_mut(structure_type).set(position);
    }

    fn component(&self, structure_type: AllAdvancementsStructureType) -> &DataComponent<Option<Position>> {
        assert!(
            structure_type != AllAdvancementsStructureType::Stronghold,
            "There is no IDataComponent for AllAdvancementsStructureType.Stronghold"
        );
        &self.positions[structure_type as usize]
    }

    fn component_mut(&mut self, structure_type: AllAdvancementsStructureType) -> &mut DataComponent<Option<Position>> {
        assert!(
            structure_type != AllAdvancementsStructureType::Stronghold,
            "There is no IDataComponent for AllAdvancementsStructureType.Stronghold"
        );
        &mut self.positions[structure_type as usize]
    }

    pub(crate) fn reset(&mut self) {
        self.has_entered_end.reset();
        self.positions.iter_mut().for_each(DataComponent::reset);
    }

    pub(crate) fn is_reset(&self) -> bool {
        self.has_entered_end.is_reset() && self.positions.iter().all(DataComponent::is_reset)
    }

    pub(crate) fn restore_from(&mut self, snapshot: &Self) {
        self.has_entered_end.restore_from(&snapshot.has_entered_end);
        for (mine, theirs) in self.positions.iter_mut().zip(&snapshot.positions) {
            mine.restore_from(theirs);
        }
    }

    pub(crate) fn take_modified(&mut self) -> (bool, bool) {
        let has_entered_end = self.has_entered_end.take_modified();
        let mut positions = false;
        for p in &mut self.positions {
            positions |= p.take_modified();
        }
        (has_entered_end, positions)
    }
}
