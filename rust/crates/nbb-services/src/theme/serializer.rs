//! Port of `ThemeSerializer`: per configurable colour, its uid char followed by 4 chars that each carry
//! 6 bits of the RGB value (char = bits + 48).

use std::fmt;

use super::{CustomTheme, Rgba};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidColorString;

impl fmt::Display for InvalidColorString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("colour characters must be in 48..=111")
    }
}

impl std::error::Error for InvalidColorString {}

pub fn serialize(theme: &CustomTheme) -> String {
    let mut out = String::new();
    for cc in theme.configurable_colors() {
        out.push(cc.uid);
        out.push_str(&serialize_color(cc.color));
    }
    out
}

pub fn serialize_color(c: Rgba) -> String {
    let rgb = c.rgb_int();
    (0..4).rev().map(|i| char::from(((rgb >> (6 * i)) & 0b11_1111) as u8 + 48)).collect()
}

/// `Ok(None)` when the string is not exactly 4 UTF-16 units, as Java returns null there.
pub fn deserialize_color(s: &str) -> Result<Option<Rgba>, InvalidColorString> {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() != 4 {
        return Ok(None);
    }
    deserialize_units(&units).map(Some)
}

fn deserialize_units(units: &[u16]) -> Result<Rgba, InvalidColorString> {
    let mut value: u32 = 0;
    for &u in units {
        let v = u as i32 - 48;
        if !(0..64).contains(&v) {
            return Err(InvalidColorString);
        }
        value = (value << 6) + v as u32;
    }
    Ok(Rgba::from_rgb_int(value))
}

/// `None` where Java returns null (empty, wrong length, repeated uid or a bad colour char).
/// Unknown uids are skipped; colours not mentioned keep their defaults.
pub fn deserialize(s: &str) -> Option<CustomTheme> {
    let units: Vec<u16> = s.encode_utf16().collect();
    if !units.len().is_multiple_of(5) || units.is_empty() {
        return None;
    }
    let mut tags: Vec<u16> = Vec::new();
    let mut colors: Vec<Rgba> = Vec::new();
    for chunk in units.chunks(5) {
        if tags.contains(&chunk[0]) {
            return None;
        }
        tags.push(chunk[0]);
        colors.push(deserialize_units(&chunk[1..]).ok()?);
    }
    let mut theme = CustomTheme::unloaded("temp".to_owned(), String::new(), 0);
    for (tag, color) in tags.into_iter().zip(colors) {
        if let Some(uid) = char::from_u32(tag as u32) {
            theme.set_color_raw(uid, color);
        }
    }
    Some(theme)
}
