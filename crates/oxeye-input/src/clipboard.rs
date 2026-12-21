//! Parsing of clipboard contents into player positions. Ports `F3CData`, `F3IData`, `InputData1_12`
//! and the dispatch order of `CoordinateInputSource`.

use oxeye_core::position::{Dimension, PlayerPosition};

use crate::java_parse::{java_split_space, parse_java_double, parse_java_int};

/// Java caps clipboard strings at this many UTF-16 code units before parsing.
pub const MAX_CLIPBOARD_LENGTH: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct F3CData {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub horizontal_angle: f64,
    pub vertical_angle: f64,
    /// `None` when the dimension name is not one of overworld, the_nether or the_end; Java keeps such input.
    pub dimension: Option<Dimension>,
}

impl F3CData {
    /// Java's null dimension is neither overworld nor nether; `Dimension::End` behaves identically for
    /// everything except `isInEnd()`, so unknown dimensions are mapped to it.
    pub fn player_position(&self) -> PlayerPosition {
        PlayerPosition {
            x_in_player_dimension: self.x,
            z_in_player_dimension: self.z,
            y_in_player_dimension: Some(self.y),
            horizontal_angle: self.horizontal_angle,
            vertical_angle: Some(self.vertical_angle),
            dimension: self.dimension.unwrap_or(Dimension::End),
            correction_increments: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct F3IData {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputData1_12 {
    pub x: f64,
    pub z: f64,
    pub horizontal_angle: f64,
    pub correction_increments: i32,
}

impl InputData1_12 {
    pub fn player_position(&self) -> PlayerPosition {
        PlayerPosition {
            x_in_player_dimension: self.x,
            z_in_player_dimension: self.z,
            y_in_player_dimension: None,
            horizontal_angle: self.horizontal_angle,
            vertical_angle: None,
            dimension: Dimension::Overworld,
            correction_increments: self.correction_increments,
        }
    }
}

/// What a clipboard string was recognised as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClipboardInput {
    /// F3+C, a detailed player position.
    Detailed(PlayerPosition),
    /// Manually inputted (1.12 style) limited player position.
    Limited(PlayerPosition),
    /// F3+I block location.
    F3I(F3IData),
}

/// How the world name of an F3+C maps to a dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorldNames {
    /// oxeye's default: custom world names resolve by suffix, see `parse_dimension`.
    #[default]
    Custom,
    /// Exactly as Ninjabrain Bot 1.5.2: only names ending in `overworld`, `the_nether` or `the_end` are known; any
    /// other world is an unknown dimension, which adds no throw. Used in verified-run mode.
    Ninjabrain152,
}

pub fn parse_f3c(string: &str) -> Option<F3CData> {
    parse_f3c_with(string, WorldNames::Custom)
}

pub fn parse_f3c_with(string: &str, world_names: WorldNames) -> Option<F3CData> {
    if !string.starts_with("/execute in ") {
        return None;
    }
    let substrings = java_split_space(string);
    if substrings.len() != 11 {
        return None;
    }
    let world = substrings[2];
    let data = F3CData {
        x: parse_java_double(substrings[6])?,
        y: parse_java_double(substrings[7])?,
        z: parse_java_double(substrings[8])?,
        horizontal_angle: parse_java_double(substrings[9])?,
        vertical_angle: parse_java_double(substrings[10])?,
        dimension: match world_names {
            WorldNames::Custom => parse_dimension(world),
            WorldNames::Ninjabrain152 => parse_dimension_like_ninjabrain(world),
        },
    };
    [data.x, data.y, data.z, data.horizontal_angle, data.vertical_angle].iter().all(|v| v.is_finite()).then_some(data)
}

/// Vanilla names are matched by suffix so that custom world names such as Multiverse's `<world>_nether` and
/// `<world>_the_end` work. A world with an unknown name is an overworld only in the `minecraft` namespace (which is
/// where Paper/Multiverse put custom worlds); any other namespace is a modded dimension and stays unknown.
/// Text that is not an F3+C command never reaches this, because the caller requires the `/execute in ` prefix and
/// exactly 11 tokens with numeric coordinates.
fn parse_dimension(world: &str) -> Option<Dimension> {
    if world.ends_with("_nether") {
        Some(Dimension::Nether)
    } else if world.ends_with("the_end") {
        Some(Dimension::End)
    } else if world.ends_with("overworld") || world.strip_prefix("minecraft:").is_some_and(|name| !name.contains(':')) {
        Some(Dimension::Overworld)
    } else {
        None
    }
}

/// `F3CData.getMCDimension` of Ninjabrain Bot 1.5.2.
fn parse_dimension_like_ninjabrain(world: &str) -> Option<Dimension> {
    if world.ends_with("overworld") {
        Some(Dimension::Overworld)
    } else if world.ends_with("the_nether") {
        Some(Dimension::Nether)
    } else if world.ends_with("the_end") {
        Some(Dimension::End)
    } else {
        None
    }
}

pub fn parse_f3i(string: &str) -> Option<F3IData> {
    if !string.starts_with("/setblock ") {
        return None;
    }
    let substrings = java_split_space(string);
    if substrings.len() != 5 {
        return None;
    }
    Some(F3IData {
        x: parse_java_int(substrings[1])?,
        y: parse_java_int(substrings[2])?,
        z: parse_java_int(substrings[3])?,
    })
}

/// Manual input: `x z angle [correction]`. Coordinates without a decimal point are block coordinates and get 0.5 added.
pub fn parse_input_1_12(string: &str) -> Option<InputData1_12> {
    let substrings = java_split_space(string);
    if substrings.len() < 3 || substrings.len() > 4 {
        return None;
    }
    let block_adjusted = |s: &str| -> Option<f64> {
        let v = parse_java_double(s)?;
        Some(if s.contains('.') { v } else { v + 0.5 })
    };
    let x = block_adjusted(substrings[0])?;
    let z = block_adjusted(substrings[1])?;
    let horizontal_angle = parse_java_double(substrings[2])?;
    if !(x.is_finite() && z.is_finite() && horizontal_angle.is_finite()) {
        return None;
    }
    let correction_increments = match substrings.get(3) {
        Some(s) => parse_java_int(s)?,
        None => 0,
    };
    Some(InputData1_12 { x, z, horizontal_angle, correction_increments })
}

/// Same precedence as Java's `CoordinateInputSource.onClipboardModified`.
pub fn parse_clipboard(string: &str) -> Option<ClipboardInput> {
    parse_clipboard_with(string, WorldNames::Custom)
}

pub fn parse_clipboard_with(string: &str, world_names: WorldNames) -> Option<ClipboardInput> {
    if let Some(f3c) = parse_f3c_with(string, world_names) {
        return Some(ClipboardInput::Detailed(f3c.player_position()));
    }
    if let Some(data) = parse_input_1_12(string) {
        return Some(ClipboardInput::Limited(data.player_position()));
    }
    parse_f3i(string).map(ClipboardInput::F3I)
}

/// Java's `substring(0, 1000)` counts UTF-16 code units. A surrogate pair split by the cut is dropped.
pub fn truncate_clipboard(s: &str) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > MAX_CLIPBOARD_LENGTH {
            return &s[..i];
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const F3C: &str = "/execute in minecraft:overworld run tp @s 1213.26 71.00 -318.63 -45.53 -31.39";

    #[test]
    fn parses_f3c() {
        let ClipboardInput::Detailed(p) = parse_clipboard(F3C).unwrap() else { panic!() };
        assert_eq!(p.x_in_player_dimension, 1213.26);
        assert_eq!(p.y_in_player_dimension, Some(71.0));
        assert_eq!(p.z_in_player_dimension, -318.63);
        assert_eq!(p.horizontal_angle, -45.53);
        assert_eq!(p.vertical_angle, Some(-31.39));
        assert_eq!(p.dimension, Dimension::Overworld);
    }

    #[test]
    fn parses_other_dimensions_and_unknown() {
        let nether = parse_f3c("/execute in minecraft:the_nether run tp @s -217.82 85.00 6.88 -133.68 81.14").unwrap();
        assert_eq!(nether.dimension, Some(Dimension::Nether));
        assert!(nether.player_position().looking_below_horizon());
        let end = parse_f3c("/execute in minecraft:the_end run tp @s 0 64 0 0 0").unwrap();
        assert_eq!(end.dimension, Some(Dimension::End));
        let modded = parse_f3c("/execute in mod:aether run tp @s 0 64 0 0 0").unwrap();
        assert_eq!(modded.dimension, None);
        assert!(!modded.player_position().is_in_overworld());
    }

    #[test]
    fn custom_world_names_resolve_by_suffix() {
        let dimension = |world: &str| {
            parse_f3c(&format!("/execute in {world} run tp @s 1 64 2 3 4")).map(|data| data.dimension).unwrap()
        };
        assert_eq!(dimension("minecraft:survival_nether"), Some(Dimension::Nether));
        assert_eq!(dimension("minecraft:survival_the_end"), Some(Dimension::End));
        assert_eq!(dimension("minecraft:survivalthe_end"), Some(Dimension::End));
        assert_eq!(dimension("minecraft:survival"), Some(Dimension::Overworld));
        assert_eq!(dimension("minecraft:world"), Some(Dimension::Overworld));
        // Another namespace with an unknown name is a modded dimension, not an overworld.
        assert_eq!(dimension("aether:the_aether"), None);
        assert_eq!(dimension("survival"), None);
        assert_eq!(dimension("a:b:c"), None);
    }

    #[test]
    fn ninjabrain_world_names_reject_custom_worlds_like_1_5_2() {
        let dimension = |world: &str| {
            parse_f3c_with(&format!("/execute in {world} run tp @s 1 64 2 3 4"), WorldNames::Ninjabrain152)
                .map(|data| data.dimension)
                .unwrap()
        };
        assert_eq!(dimension("minecraft:overworld"), Some(Dimension::Overworld));
        assert_eq!(dimension("minecraft:the_nether"), Some(Dimension::Nether));
        assert_eq!(dimension("minecraft:the_end"), Some(Dimension::End));
        assert_eq!(dimension("minecraft:survival_the_nether"), Some(Dimension::Nether));
        for custom in ["minecraft:survival", "minecraft:world", "minecraft:survival_nether", "aether:the_aether"] {
            assert_eq!(dimension(custom), None, "{custom}");
            let input =
                parse_clipboard_with(&format!("/execute in {custom} run tp @s 1 64 2 3 4"), WorldNames::Ninjabrain152);
            let Some(ClipboardInput::Detailed(position)) = input else { panic!("{custom}") };
            assert!(!position.is_in_overworld(), "{custom}: a custom world adds no throw");
        }
    }

    #[test]
    fn text_that_is_not_an_f3c_command_never_parses_as_a_position() {
        for s in [
            "/execute in survival_nether",
            "/execute in minecraft:world_nether run tp @s 1 2 3",
            "/execute in minecraft:world_nether run tp @s one 2 3 4 5",
            "hello world_nether 1 2 3 4 5 6 7 8 9",
            "in minecraft:world run tp @s 1 64 2 3 4",
            "minecraft:world_the_end",
        ] {
            assert_eq!(parse_clipboard(s), None, "{s:?}");
        }
    }

    #[test]
    fn f3c_rejections_match_java() {
        for s in [
            "",
            "/execute in minecraft:overworld run tp @s 1 2 3 4",
            "/execute in minecraft:overworld run tp @s 1 2 3 4 5 6",
            "/execute  in minecraft:overworld run tp @s 1 2 3 4 5",
            "execute in minecraft:overworld run tp @s 1 2 3 4 5",
            "/execute in minecraft:overworld run tp @s a 2 3 4 5",
            "/execute in minecraft:overworld run tp @s 1 2 3 4 5x",
            "/execute in minecraft:overworld run tp @s 1 2 3 4 nan",
        ] {
            assert_eq!(parse_f3c(s), None, "{s:?}");
        }
        // Java neither checks `run tp @s` nor trailing spaces.
        assert!(parse_f3c("/execute in minecraft:overworld x y z 1 2 3 4 5").is_some());
        assert!(parse_f3c("/execute in minecraft:overworld run tp @s 1 2 3 4 5 ").is_some());
    }

    #[test]
    fn f3c_numbers_independent_of_locale() {
        // Turkish dotless/dotted i must not affect parsing; commas as decimal separators are rejected.
        assert!(parse_f3c("/execute in minecraft:overworld run tp @s 1,5 2 3 4 5").is_none());
        assert!(parse_f3c("/execute in minecraft:overworld run tp @s 1.5 2 3 4 5").is_some());
        assert_eq!(parse_clipboard("İİİ"), None);
    }

    #[test]
    fn parses_1_12_input() {
        let d = parse_input_1_12("100 -200 45.5").unwrap();
        assert_eq!((d.x, d.z, d.horizontal_angle, d.correction_increments), (100.5, -199.5, 45.5, 0));
        let d = parse_input_1_12("100.25 -200.0 45 3").unwrap();
        assert_eq!((d.x, d.z, d.horizontal_angle, d.correction_increments), (100.25, -200.0, 45.0, 3));
        for s in ["", "1 2", "1 2 3 4 5", "1 2 3 4.5", "1 2 x", "1  2 3", "a b c"] {
            assert_eq!(parse_input_1_12(s), None, "{s:?}");
        }
    }

    #[test]
    fn parses_f3i() {
        assert_eq!(parse_f3i("/setblock 10 -20 30 minecraft:stone"), Some(F3IData { x: 10, y: -20, z: 30 }));
        for s in [
            "/setblock 1 2 3",
            "/setblock 1.5 2 3 x",
            "setblock 1 2 3 x",
            "/setblock 1 2 3 x y",
            "/setblock 99999999999 2 3 x",
        ] {
            assert_eq!(parse_f3i(s), None, "{s:?}");
        }
        assert!(matches!(parse_clipboard("/setblock 1 2 3 minecraft:stone"), Some(ClipboardInput::F3I(_))));
    }

    #[test]
    fn truncation_counts_utf16_units() {
        let long = "a".repeat(1500);
        assert_eq!(truncate_clipboard(&long).len(), 1000);
        let emoji = "😀".repeat(600);
        assert_eq!(truncate_clipboard(&emoji).chars().count(), 500);
        assert_eq!(truncate_clipboard("short"), "short");
    }
}
