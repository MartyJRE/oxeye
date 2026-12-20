use super::{Action, ActionContext};
use crate::math;
use crate::model::datastate::alladvancements::AllAdvancementsStructureType;
use crate::model::input_data::F3IData;
use crate::position::{Dimension, OverworldPosition, PlayerPosition, Position};
use crate::util::{java_max, java_min, java_round};

pub struct RemoveStructureAction {
    pub structure_type: AllAdvancementsStructureType,
}

impl RemoveStructureAction {
    pub fn new(structure_type: AllAdvancementsStructureType) -> Self {
        Self { structure_type }
    }
}

impl Action for RemoveStructureAction {
    // Java cannot remove the stronghold either (it throws); the stronghold follows the top prediction.
    fn execute(&self, ctx: &mut ActionContext) {
        if self.structure_type != AllAdvancementsStructureType::Stronghold {
            ctx.state.all_advancements.set_position(self.structure_type, None);
        }
    }
}

pub struct SetAllAdvancementsGeneralLocationAction {
    position: Position,
}

impl SetAllAdvancementsGeneralLocationAction {
    pub fn new(f3i_data: F3IData) -> Self {
        Self { position: Position { x: f64::from(f3i_data.x), z: f64::from(f3i_data.z) } }
    }
}

impl Action for SetAllAdvancementsGeneralLocationAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.all_advancements.set_position(AllAdvancementsStructureType::GeneralLocation, Some(self.position));
    }
}

pub struct SetHasEnteredEndAction {
    pub has_entered_end: bool,
}

impl SetHasEnteredEndAction {
    pub fn new(has_entered_end: bool) -> Self {
        Self { has_entered_end }
    }
}

impl Action for SetHasEnteredEndAction {
    fn execute(&self, ctx: &mut ActionContext) {
        ctx.state.all_advancements.has_entered_end.set(self.has_entered_end);
    }
}

pub struct TryAddAllAdvancementsStructureAction {
    player_position: PlayerPosition,
}

impl TryAddAllAdvancementsStructureAction {
    pub fn new(player_position: PlayerPosition) -> Self {
        Self { player_position }
    }
}

impl Action for TryAddAllAdvancementsStructureAction {
    fn execute(&self, ctx: &mut ActionContext) {
        let plus_120 = ctx.preferences.one_dot_twenty_plus_aa;
        let Some(structure_type) = structure_type_from_player_position(&self.player_position, plus_120) else {
            return;
        };
        let structure_position = structure_position(structure_type, &self.player_position);
        // Cities can be queried multiple times, so overwrite the position.
        if structure_type != AllAdvancementsStructureType::CityQuery
            && ctx.state.all_advancements.position(structure_type).is_some()
        {
            return;
        }
        ctx.state.all_advancements.set_position(structure_type, Some(structure_position));
    }
}

fn structure_type_from_player_position(t: &PlayerPosition, plus_120: bool) -> Option<AllAdvancementsStructureType> {
    use AllAdvancementsStructureType::*;
    let y = t.y_in_player_dimension.unwrap_or(0.0);
    let is_in_overworld = t.dimension == Dimension::Overworld;
    if t.is_in_nether() {
        return None;
    }
    if t.is_in_end() {
        return plus_120.then_some(ShulkerTransport);
    }
    if t.x_in_overworld().abs() <= 300.0
        && t.z_in_overworld().abs() <= 300.0
        && (java_round(y) as f64 - y).abs() < 0.001
    {
        return Some(Spawn);
    }
    if y < 63.0 {
        if plus_120 {
            if y > 30.0 && is_in_overworld {
                return Some(Monument);
            }
        } else {
            return Some(Monument);
        }
    }
    if plus_120 {
        if y <= 30.0 && is_in_overworld {
            return Some(DeepDark);
        }
        if y > 160.0 && is_in_overworld {
            return Some(CityQuery);
        }
    }
    Some(Outpost)
}

fn structure_position(structure_type: AllAdvancementsStructureType, t: &PlayerPosition) -> Position {
    match structure_type {
        AllAdvancementsStructureType::Outpost => outpost_position(t),
        AllAdvancementsStructureType::CityQuery => city_region_centre(t),
        _ => Position {
            x: f64::from(t.x_in_overworld().floor() as i32),
            z: f64::from(t.z_in_overworld().floor() as i32),
        },
    }
}

fn outpost_position(t: &PlayerPosition) -> Position {
    let average_outpost_y = 80.0;
    let y = t.y_in_player_dimension.unwrap_or(0.0);
    let vertical_angle = t.vertical_angle.unwrap_or(0.0);
    let delta_y = average_outpost_y - y;
    let horizontal_distance = delta_y / math::tan(-vertical_angle * std::f64::consts::PI / 180.0);
    let delta_x = horizontal_distance * math::sin(-t.horizontal_angle * std::f64::consts::PI / 180.0);
    let delta_z = horizontal_distance * math::cos(t.horizontal_angle * std::f64::consts::PI / 180.0);
    let delta_x = java_max(java_min(delta_x, 350.0), -350.0);
    let delta_z = java_max(java_min(delta_z, 350.0), -350.0);
    Position {
        x: f64::from((t.x_in_overworld() + delta_x) as i32),
        z: f64::from((t.z_in_overworld() + delta_z) as i32),
    }
}

// City region centres are at chunk positions 24m + 8, where m is an integer.
fn city_region_centre(t: &PlayerPosition) -> Position {
    let chunk_x = (t.x_in_overworld() / 16.0).floor() as i32;
    let chunk_z = (t.z_in_overworld() / 16.0).floor() as i32;
    let centre = |chunk: i32| 24i32.wrapping_mul(java_round(f64::from(chunk - 8) / 24.0) as i32).wrapping_add(8);
    Position {
        x: f64::from(centre(chunk_x).wrapping_mul(16).wrapping_add(8)),
        z: f64::from(centre(chunk_z).wrapping_mul(16).wrapping_add(8)),
    }
}
