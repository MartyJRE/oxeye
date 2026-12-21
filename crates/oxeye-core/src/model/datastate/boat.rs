//! Port of `datastate.highprecision`: the state of the boat angle measurement. The throw itself is
//! [`EnderEyeThrow::boat`](crate::endereye::EnderEyeThrow::boat).

use serde::{Deserialize, Serialize};

use crate::model::domainmodel::DataComponent;
use crate::preferences::DefaultBoatType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BoatState {
    None,
    Error,
    Measuring,
    Valid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoatDataState {
    pub entering_boat: DataComponent<bool>,
    pub reducing_modulo_360: DataComponent<bool>,
    pub boat_angle: DataComponent<Option<f32>>,
    pub boat_state: DataComponent<BoatState>,
}

impl BoatDataState {
    pub fn new(default_boat_type: DefaultBoatType) -> Self {
        let (entering, angle, state) = match default_boat_type {
            DefaultBoatType::Green => (false, Some(0.0), BoatState::Valid),
            DefaultBoatType::Blue => (true, None, BoatState::Measuring),
            DefaultBoatType::Gray => (false, None, BoatState::None),
        };
        Self {
            entering_boat: DataComponent::new(entering),
            reducing_modulo_360: DataComponent::new(false),
            boat_angle: DataComponent::new(angle),
            boat_state: DataComponent::new(state),
        }
    }

    pub fn entering_boat(&self) -> bool {
        *self.entering_boat.get()
    }

    pub fn reducing_modulo_360(&self) -> bool {
        *self.reducing_modulo_360.get()
    }

    pub fn boat_angle(&self) -> Option<f32> {
        *self.boat_angle.get()
    }

    pub fn boat_state(&self) -> BoatState {
        *self.boat_state.get()
    }

    pub(crate) fn reset(&mut self) {
        self.entering_boat.reset();
        self.reducing_modulo_360.reset();
        self.boat_angle.reset();
        self.boat_state.reset();
    }

    pub(crate) fn is_reset(&self) -> bool {
        self.entering_boat.is_reset()
            && self.reducing_modulo_360.is_reset()
            && self.boat_angle.is_reset()
            && self.boat_state.is_reset()
    }

    pub(crate) fn restore_from(&mut self, snapshot: &Self) {
        self.entering_boat.restore_from(&snapshot.entering_boat);
        self.reducing_modulo_360.restore_from(&snapshot.reducing_modulo_360);
        self.boat_angle.restore_from(&snapshot.boat_angle);
        self.boat_state.restore_from(&snapshot.boat_state);
    }

    pub(crate) fn take_modified(&mut self) -> bool {
        let flags = [
            self.entering_boat.take_modified(),
            self.reducing_modulo_360.take_modified(),
            self.boat_angle.take_modified(),
            self.boat_state.take_modified(),
        ];
        flags.into_iter().any(|f| f)
    }
}
