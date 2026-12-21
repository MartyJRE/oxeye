use std::collections::BTreeMap;

use serde_json::Value;

use super::*;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../fixtures/theme.json")).unwrap()
}

fn misc() -> Value {
    serde_json::from_str(include_str!("../../tests/java_theme_misc.json")).unwrap()
}

/// Colours in the fixture's map layout: the configurable ones by uid plus the derived and fixed ones.
fn color_map(theme: &CustomTheme) -> BTreeMap<String, u32> {
    let mut map: BTreeMap<String, u32> =
        theme.configurable_colors().iter().map(|c| (c.uid.to_string(), c.color.rgb_int())).collect();
    map.insert("derived_slightly_strong".to_owned(), theme.theme().slightly_strong.rgb_int());
    map.insert("derived_saturated".to_owned(), theme.theme().saturated.rgb_int());
    map.insert("exit_button_hover".to_owned(), theme.theme().exit_button_hover.rgb_int());
    map
}

fn expected_map(v: &Value) -> BTreeMap<String, u32> {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_u64().unwrap() as u32)).collect()
}

#[test]
fn configurable_colors_and_defaults_match_java() {
    let f = fixture();
    let theme = CustomTheme::temporary();
    let colors = theme.configurable_colors();
    let expected = f["configurable_colors"].as_array().unwrap();
    assert_eq!(colors.len(), expected.len());
    for (actual, expected) in colors.iter().zip(expected) {
        assert_eq!(actual.uid.to_string(), expected["uid"].as_str().unwrap());
        assert_eq!(actual.name, expected["name"].as_str().unwrap());
        assert_eq!(actual.color.rgb_int() as u64, expected["default_rgb"].as_u64().unwrap());
    }
    assert_eq!(color_map(&theme), expected_map(&f["default_colors"]));
    assert_eq!(serialize(&theme), f["default_serialized"].as_str().unwrap());
}

#[test]
fn round_trips_match_java() {
    for case in fixture()["round_trips"].as_array().unwrap() {
        let mut theme = CustomTheme::temporary();
        for (uid, rgb) in case["colors"].as_object().unwrap() {
            if let Some(uid) = uid.chars().next().filter(|_| uid.len() == 1) {
                theme.set_color_raw(uid, Rgba::from_rgb_int(rgb.as_u64().unwrap() as u32));
            }
        }
        let serialized = case["serialized"].as_str().unwrap();
        assert_eq!(serialize(&theme), serialized);
        assert_eq!(color_map(&theme), expected_map(&case["colors"]));
        let back = deserialize(serialized).expect("round trip deserializes");
        assert_eq!(color_map(&back), expected_map(&case["deserialized_colors"]));
    }
}

#[test]
fn deserialize_cases_match_java() {
    let cases = fixture()["deserialize"].as_array().unwrap().clone();
    assert!(cases.len() > 20);
    for case in cases {
        let input = case["input"].as_str().unwrap();
        match deserialize(input) {
            None => assert!(case["colors"].is_null(), "{input:?} was rejected but Java accepted it"),
            Some(theme) => assert_eq!(color_map(&theme), expected_map(&case["colors"]), "{input:?}"),
        }
    }
}

// ThemeSerializerTests
#[test]
fn serialize_deserialize_default() {
    let serialized = serialize(&CustomTheme::temporary());
    assert_eq!(serialize(&deserialize(&serialized).unwrap()), serialized);
}

#[test]
fn serialize_color_known_values() {
    let c = |r, g, b| serialize_color(Rgba::rgb(r, g, b));
    assert_eq!(c(255, 255, 255), "oooo");
    assert_eq!(c(0, 0, 0), "0000");
    assert_eq!(c(255, 0, 0), "o`00");
    assert_eq!(c(0, 255, 0), "0?l0");
    assert_eq!(c(0, 0, 255), "003o");
}

#[test]
fn deserialize_color_known_values() {
    let d = |s| deserialize_color(s).unwrap().unwrap();
    assert_eq!(d("oooo"), Rgba::rgb(255, 255, 255));
    assert_eq!(d("0000"), Rgba::rgb(0, 0, 0));
    assert_eq!(d("o`00"), Rgba::rgb(255, 0, 0));
    assert_eq!(d("0?l0"), Rgba::rgb(0, 255, 0));
    assert_eq!(d("003o"), Rgba::rgb(0, 0, 255));
}

#[test]
fn deserialize_color_wrong_length_is_none() {
    for s in ["", "00000", "aaa"] {
        assert_eq!(deserialize_color(s), Ok(None), "{s:?}");
    }
}

#[test]
fn deserialize_color_bad_chars_error() {
    for s in ["000p", "0 00", "/asd"] {
        assert_eq!(deserialize_color(s), Err(InvalidColorString), "{s:?}");
    }
}

#[test]
fn deserialize_then_serialize_is_identity() {
    let s = "a71`Wb9BDhc:be4d:2Tme8B4`f71`Whoooonooook`<30iiNGUjP820oiNGUlMLa\\mc6ibr0<hYqool0po`00";
    assert_eq!(serialize(&deserialize(s).unwrap()), s);
}

#[test]
fn standard_themes_survive_a_round_trip() {
    for uid in [2, 3] {
        let registry = ThemeRegistry::load("", "");
        let mut a = CustomTheme::temporary();
        a.set_from_theme(registry.get(uid), false);
        let b = deserialize(&serialize(&a)).unwrap();
        assert_eq!(a.theme().slightly_strong, b.theme().slightly_strong);
        assert_eq!(color_map(&a), color_map(&b));
    }
}

#[test]
fn set_from_theme_updates_stored_string_and_derived_colors() {
    let registry = ThemeRegistry::load("", "");
    let light = registry.get(3);
    let mut custom = CustomTheme::new("x", "", -5);
    custom.set_from_theme(light, true);
    assert_eq!(custom.name(), "Light");
    assert_eq!(custom.theme_string(), serialize(&custom));
    // offsets from the header colour are (4, 3, 2) and (42, 185, 107), clamped to 255
    assert_eq!(custom.theme().slightly_strong, Rgba::rgb(0xE9, 0xE8, 0xE7));
    assert_eq!(custom.theme().saturated, Rgba::rgb(0xFF, 0xFF, 0xFF));
}

#[test]
fn invalid_theme_string_keeps_defaults_and_string() {
    let custom = CustomTheme::new("x", "garbage", -1);
    assert_eq!(custom.theme_string(), "garbage");
    assert_eq!(color_map(&custom), color_map(&CustomTheme::temporary()));
}

#[test]
fn equivalence_ignores_uid() {
    let a = CustomTheme::new("n", "", -1);
    let b = CustomTheme::new("n", "", -2);
    assert!(a.is_equivalent_to(&b));
    let mut c = b.clone();
    c.set_color('a', Rgba::rgb(1, 2, 3));
    assert!(!a.is_equivalent_to(&c));
}

#[test]
fn color_map_matches_java() {
    for case in misc()["color_maps"].as_array().unwrap() {
        let colors: Vec<Rgba> =
            case["colors"].as_array().unwrap().iter().map(|c| Rgba::from_rgb_int(c.as_u64().unwrap() as u32)).collect();
        let map = ColorMap::new(colors);
        for sample in case["samples"].as_array().unwrap() {
            let t: f64 = match sample[0].as_str().unwrap() {
                "NaN" => f64::NAN,
                s => s.parse().unwrap(),
            };
            assert_eq!(map.get(t).rgb_int() as u64, sample[1].as_u64().unwrap(), "{:?} at t={t}", case["colors"]);
        }
    }
}

#[test]
fn interpolate_matches_java() {
    let base = Rgba::rgb(10, 200, 255);
    let other = Rgba::rgb(255, 0, 100);
    for sample in misc()["interpolate"].as_array().unwrap() {
        let t: f32 = sample[0].as_str().unwrap().parse().unwrap();
        assert_eq!(base.interpolate(other, t).rgb_int() as u64, sample[1].as_u64().unwrap(), "t={t}");
    }
}

#[test]
fn hex_formats_uppercase() {
    assert_eq!(Rgba::rgb(0, 171, 255).hex(), "#00ABFF");
}

#[test]
fn standard_theme_table() {
    let registry = ThemeRegistry::load("a", "");
    let uids: Vec<i32> = registry.standard_themes().iter().map(|t| t.uid).collect();
    assert_eq!(uids, (1..=10).collect::<Vec<_>>());
    let names: Vec<&str> = registry.standard_themes().iter().map(|t| t.name.as_str()).collect();
    assert_eq!(&names[..3], ["Dark", "Blue", "Light"]);
    assert_eq!(registry.get(999).uid, DARK_THEME_UID);
    assert_eq!(registry.get(3).text_title, Rgba::rgb(0x37, 0x37, 0x37));
    assert_eq!(registry.get(3).text_slightly_weak, Rgba::rgb(0, 0, 0));
}

#[test]
fn java_split_matches() {
    for case in misc()["split"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let expected: Vec<&str> = case["parts"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()).collect();
        // Observable through how many custom themes load: a theme per name part would show the same count
        let registry = ThemeRegistry::load("", input);
        assert_eq!(registry.custom_themes().len(), expected.len(), "split of {input:?}");
    }
}

#[test]
fn registry_loads_and_saves_custom_themes() {
    let strings = serialize(&CustomTheme::temporary());
    let joined = format!("{strings}.");
    let registry = ThemeRegistry::load("First.Second", &format!("{strings}.{strings}.{joined}"));
    let names: Vec<&str> = registry.custom_themes().iter().map(CustomTheme::name).collect();
    assert_eq!(names, ["First", "Second", "Custom theme"]);
    let uids: Vec<i32> = registry.custom_themes().iter().map(CustomTheme::uid).collect();
    assert_eq!(uids, [-1, -2, -3]);
    assert!(registry.get_custom(-2).is_some());
    assert!(registry.get_custom(3).is_none());
    assert!(registry.get_custom(-99).is_none());
    let (names, saved) = registry.serialize_custom_themes();
    assert_eq!(names, "First.Second.Custom theme");
    assert_eq!(saved, format!("{strings}.{strings}.{strings}"));
}

#[test]
fn empty_preferences_yield_the_java_phantom_theme() {
    let registry = ThemeRegistry::load("", "");
    assert_eq!(registry.custom_themes().len(), 1);
    assert_eq!(registry.custom_themes()[0].name(), "");
}

#[test]
fn create_and_delete_custom_theme() {
    let mut registry = ThemeRegistry::load("A", &serialize(&CustomTheme::temporary()));
    let uid = registry.create_custom_theme();
    assert_eq!(uid, -2);
    let created = registry.get_custom(uid).unwrap();
    assert_eq!(created.name(), "New theme");
    assert_eq!(created.theme().neutral, registry.get(DARK_THEME_UID).neutral);
    assert_eq!(created.theme_string(), serialize(created));
    assert!(registry.delete_custom_theme(-1));
    assert!(!registry.delete_custom_theme(-1));
    let (names, strings) = registry.serialize_custom_themes();
    assert_eq!(names, "New theme");
    assert_eq!(strings, created_string(&registry, uid));
    assert_eq!(registry.create_custom_theme(), -3);
}

fn created_string(registry: &ThemeRegistry, uid: i32) -> String {
    registry.get_custom(uid).unwrap().theme_string().to_owned()
}

#[test]
fn certainty_color_map_uses_gradient_colors() {
    let registry = ThemeRegistry::load("a", "");
    let map = registry.get(1).certainty_color_map();
    assert_eq!(map.get(0.0), Rgba::rgb(255, 0, 0));
    assert_eq!(map.get(1.0), Rgba::rgb(0x00, 0xCE, 0x29));
}
