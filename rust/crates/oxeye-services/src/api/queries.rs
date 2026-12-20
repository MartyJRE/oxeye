//! The eight queries of `ninjabrainbot.io.api.queries`.

use serde::Serialize;

use super::json::{self, Object, Value};
use super::snapshot::{ApiSnapshot, BlindData, DivineData, StructureData};
use oxeye_core::model::datastate::alladvancements::AllAdvancementsStructureType;
use oxeye_core::model::datastate::result_type::ResultType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Query {
    Stronghold,
    AllAdvancements,
    Blind,
    Divine,
    Boat,
    InformationMessages,
    Version,
    Ping,
}

impl Query {
    pub fn from_path_segment(segment: &str) -> Option<Self> {
        Some(match segment {
            "stronghold" => Query::Stronghold,
            "all-advancements" => Query::AllAdvancements,
            "blind" => Query::Blind,
            "divine" => Query::Divine,
            "boat" => Query::Boat,
            "information-messages" => Query::InformationMessages,
            "version" => Query::Version,
            "ping" => Query::Ping,
            _ => return None,
        })
    }

    /// `IQuery.supportsSubscriptions`.
    pub fn supports_subscriptions(self) -> bool {
        !matches!(self, Query::Version | Query::Ping)
    }

    /// `IQuery.get`. `None` where Java would throw (a non-finite number).
    pub fn get(self, snapshot: &ApiSnapshot, version: &str) -> Option<String> {
        match self {
            Query::Ping => Some("Ninjabrain Bot HTTP server is active!".to_owned()),
            Query::Version => {
                let mut root = Object::new();
                root.put("version", version);
                json::to_string(&root.into())
            }
            Query::Stronghold => json::to_string(&stronghold(snapshot).into()),
            Query::AllAdvancements => json::to_string(&all_advancements(snapshot).into()),
            Query::Blind => json::to_string(&blind(snapshot).into()),
            Query::Divine => json::to_string(&divine(snapshot).into()),
            Query::Boat => json::to_string(&boat(snapshot).into()),
            Query::InformationMessages => json::to_string(&information_messages(snapshot).into()),
        }
    }
}

/// The name of a Java enum constant, from the serde rename of the Rust enum.
fn enum_name(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        other => panic!("not a string enum: {other:?}"),
    }
}

fn stronghold(s: &ApiSnapshot) -> Object {
    let predictions = s
        .predictions
        .iter()
        .map(|p| {
            let mut o = Object::new();
            o.put("certainty", p.certainty)
                .put("chunkX", p.chunk_x)
                .put("chunkZ", p.chunk_z)
                .put("overworldDistance", p.overworld_distance);
            Value::from(o)
        })
        .collect::<Vec<_>>();
    let eye_throws = s
        .eye_throws
        .iter()
        .map(|t| {
            let mut o = Object::new();
            o.put("xInOverworld", t.x_in_overworld)
                .put("zInOverworld", t.z_in_overworld)
                .put("angle", t.angle)
                .put("angleWithoutCorrection", t.angle_without_correction)
                .put("correction", t.correction)
                .put("correctionIncrements", t.correction_increments)
                .put("error", t.error)
                .put("type", enum_name(&t.throw_type));
            Value::from(o)
        })
        .collect::<Vec<_>>();
    let mut player = Object::new();
    if let Some(p) = &s.player_position {
        player
            .put("isInOverworld", p.is_in_overworld)
            .put("isInNether", p.is_in_nether)
            .put("xInOverworld", p.x_in_overworld)
            .put("zInOverworld", p.z_in_overworld)
            .put("horizontalAngle", p.horizontal_angle);
    }
    let mut root = Object::new();
    root.put("resultType", enum_name(&s.result_type))
        .put("predictions", predictions)
        .put("eyeThrows", eye_throws)
        .put("playerPosition", player);
    root
}

fn all_advancements(s: &ApiSnapshot) -> Object {
    let mut root = Object::new();
    root.put("isAllAdvancementsModeEnabled", s.all_advancements_mode_enabled);
    for (structure_type, data) in &s.structures {
        root.put(structure_key(*structure_type), structure(data.as_ref()));
    }
    root
}

fn structure_key(t: AllAdvancementsStructureType) -> &'static str {
    match t {
        AllAdvancementsStructureType::Spawn => "spawn",
        AllAdvancementsStructureType::Outpost => "outpost",
        AllAdvancementsStructureType::Monument => "monument",
        AllAdvancementsStructureType::Stronghold => "stronghold",
        AllAdvancementsStructureType::DeepDark => "deepDark",
        AllAdvancementsStructureType::CityQuery => "cityQuery",
        AllAdvancementsStructureType::ShulkerTransport => "shulkerTransport",
        AllAdvancementsStructureType::GeneralLocation => "generalLocation",
    }
}

fn structure(data: Option<&StructureData>) -> Object {
    let mut o = Object::new();
    if let Some(d) = data {
        o.put("xInOverworld", d.x_in_overworld)
            .put("zInOverworld", d.z_in_overworld)
            .put("overworldDistance", d.overworld_distance)
            .put("travelAngle", d.travel_angle);
    }
    o
}

fn blind(s: &ApiSnapshot) -> Object {
    let mut result = Object::new();
    if let Some(BlindData {
        x,
        z,
        highroll_probability,
        highroll_threshold,
        average_distance,
        improve_direction,
        improve_distance,
        evaluation,
    }) = &s.blind_result
    {
        result
            .put("xInNether", *x)
            .put("zInNether", *z)
            .put("highrollProbability", *highroll_probability)
            .put("highrollThreshold", *highroll_threshold)
            .put("averageDistance", *average_distance)
            .put("improveDirection", *improve_direction)
            .put("improveDistance", *improve_distance)
            .put("evaluation", enum_name(evaluation));
    }
    let mut root = Object::new();
    root.put("isBlindModeEnabled", s.result_type == ResultType::Blind)
        .put("hasDivine", s.has_divine)
        .put("blindResult", result);
    root
}

fn divine(s: &ApiSnapshot) -> Object {
    let mut result = Object::new();
    if let Some(DivineData { fossil_x, formatted_highroll_coords, formatted_safe_coords }) = &s.divine_result {
        result
            .put("fossilXCoordinate", *fossil_x)
            .put("formattedHighrollCoords", formatted_highroll_coords.as_str())
            .put("formattedSafeCoords", formatted_safe_coords.as_str());
    }
    let mut root = Object::new();
    root.put("isDivineModeEnabled", s.result_type == ResultType::Divine).put("divineResult", result);
    root
}

fn boat(s: &ApiSnapshot) -> Object {
    let mut root = Object::new();
    root.put("boatAngle", s.boat_angle).put("boatState", enum_name(&s.boat_state));
    root
}

fn information_messages(s: &ApiSnapshot) -> Object {
    let messages = s
        .information_messages
        .iter()
        .map(|m| {
            let mut o = Object::new();
            o.put("severity", enum_name(&m.severity))
                .put("type", enum_name(&m.message_type))
                .put("message", m.message.as_str());
            Value::from(o)
        })
        .collect::<Vec<_>>();
    let mut root = Object::new();
    root.put("informationMessages", messages);
    root
}
