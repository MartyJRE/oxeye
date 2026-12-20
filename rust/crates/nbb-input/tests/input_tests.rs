use nbb_core::position::{Dimension, OverworldPosition};
use nbb_input::clipboard::{parse_f3c, parse_f3i, parse_input_1_12, ClipboardInput};
use nbb_input::hotkey::{decode_key, encode_key, HotkeyBinding, KeyPress, Platform};
use nbb_input::java_parse::parse_java_double;
use nbb_input::{parse_clipboard, Key};
use proptest::prelude::*;

/// Ported from the Java `TestF3C` helper: "x z angle" or "x z angle(+/-)i".
fn test_f3c(data: &str) -> (String, i32) {
    let parts: Vec<&str> = data.split(' ').collect();
    assert_eq!(parts.len(), 3);
    let (angle, correction) = if let Some((a, c)) = parts[2].split_once('+') {
        (a, c.parse().unwrap())
    } else if let Some((a, c)) = parts[2].split_once('-') {
        (a, -c.parse::<i32>().unwrap())
    } else {
        (parts[2], 0)
    };
    // A leading minus on the angle is not a correction, as in the Java helper's callers.
    assert!(!angle.is_empty());
    (
        format!(
            "/execute in minecraft:overworld run tp @s {} 69.00 {} {} -31.43",
            parts[0], parts[1], angle
        ),
        correction,
    )
}

#[test]
fn test_f3c_helper_output_parses() {
    let (f3c, correction) = test_f3c("1213.26 -318.63 45.53+2");
    assert_eq!(correction, 2);
    let ClipboardInput::Detailed(p) = parse_clipboard(&f3c).unwrap() else {
        panic!()
    };
    assert_eq!(
        (
            p.x_in_player_dimension,
            p.z_in_player_dimension,
            p.horizontal_angle
        ),
        (1213.26, -318.63, 45.53)
    );
    assert_eq!(p.y_in_player_dimension, Some(69.0));
    assert_eq!(p.vertical_angle, Some(-31.43));
}

#[test]
fn every_clipboard_string_used_by_the_java_tests_parses() {
    let data = include_str!("data/java_test_clipboards.txt");
    let mut f3c = 0;
    let mut f3i = 0;
    for line in data.lines().filter(|l| !l.is_empty()) {
        match parse_clipboard(line) {
            Some(ClipboardInput::Detailed(_)) => f3c += 1,
            Some(ClipboardInput::F3I(_)) => f3i += 1,
            other => panic!("{line:?} parsed as {other:?}"),
        }
    }
    assert_eq!((f3c, f3i), (45, 3));
}

#[test]
fn java_float_formatting_in_preferences_test_parses() {
    // PreferencesIntegrationTests formats a Java float with %s, which can produce E notation.
    for (s, v) in [
        ("-3.4028235E38", -3.4028235E38),
        ("1.0E-4", 1e-4),
        ("123.45", 123.45),
    ] {
        let f3c = format!("/execute in minecraft:overworld run tp @s 0 64 0 {s} -31");
        assert_eq!(parse_f3c(&f3c).unwrap().horizontal_angle, v);
    }
}

#[test]
fn turkish_text_is_never_parsed_through_locale() {
    // Regression for the Java crash fixed in 44cc82c: turkish case mapping of "I" must not matter anywhere.
    let f3c = "/execute in minecraft:overworld run tp @s 1.5 70.00 -2.5 INFINITY -31.0";
    assert!(parse_f3c(f3c).is_none());
    // Java accepts "Infinity" but not "INFINITY"; both are then rejected as non-finite.
    assert_eq!(nbb_input::java_parse::parse_java_double("Infinity"), Some(f64::INFINITY));
    assert_eq!(nbb_input::java_parse::parse_java_double("INFINITY"), None);
    assert!(
        parse_f3c("/execute in minecraft:overworld run tp @s 1.5 70.00 -2.5 Infinity -31.0")
            .is_none()
    );
    assert_eq!(parse_clipboard("ıİ iI"), None);
}

#[test]
fn nether_position_scales_to_overworld() {
    let ClipboardInput::Detailed(p) = parse_clipboard(
        "/execute in minecraft:the_nether run tp @s -217.82 85.00 6.88 -133.68 81.14",
    )
    .unwrap() else {
        panic!()
    };
    assert_eq!(p.dimension, Dimension::Nether);
    assert_eq!(p.x_in_overworld(), -217.82 * 8.0);
    assert!(p.looking_below_horizon());
}

/// Expects `rust/fixtures/input/clipboard_inputs.json` from the Java golden-fixture generator:
/// `[{"input": str, "kind": "detailed"|"limited"|"f3i"|null, "x": f64, "y": f64, "z": f64,
///    "horizontal_angle": f64, "vertical_angle": f64, "dimension": "overworld"|"nether"|"end"|null,
///    "correction_increments": i32}]` where unused fields are omitted.
#[test]
fn replay_java_clipboard_fixtures() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/input/clipboard_inputs.json"
    );
    let text =
        std::fs::read_to_string(path).unwrap_or_else(|e| panic!("missing fixture {path}: {e}"));
    let cases: serde_json::Value = serde_json::from_str(&text).unwrap();
    for case in cases.as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let f = |k: &str| case[k].as_f64();
        match (case["kind"].as_str(), parse_clipboard(input)) {
            (None, None) => {}
            (Some("detailed"), Some(ClipboardInput::Detailed(p))) => {
                assert_eq!(Some(p.x_in_player_dimension), f("x"), "{input}");
                assert_eq!(p.y_in_player_dimension, f("y"), "{input}");
                assert_eq!(Some(p.z_in_player_dimension), f("z"), "{input}");
                assert_eq!(Some(p.horizontal_angle), f("horizontal_angle"), "{input}");
                assert_eq!(p.vertical_angle, f("vertical_angle"), "{input}");
            }
            (Some("limited"), Some(ClipboardInput::Limited(p))) => {
                assert_eq!(Some(p.x_in_player_dimension), f("x"), "{input}");
                assert_eq!(Some(p.z_in_player_dimension), f("z"), "{input}");
                assert_eq!(Some(p.horizontal_angle), f("horizontal_angle"), "{input}");
                assert_eq!(
                    f64::from(p.correction_increments),
                    f("correction_increments").unwrap_or(0.0),
                    "{input}"
                );
            }
            (Some("f3i"), Some(ClipboardInput::F3I(d))) => {
                assert_eq!(
                    (
                        Some(f64::from(d.x)),
                        Some(f64::from(d.y)),
                        Some(f64::from(d.z))
                    ),
                    (f("x"), f("y"), f("z")),
                    "{input}"
                );
            }
            (kind, got) => panic!("{input:?}: expected {kind:?}, got {got:?}"),
        }
    }
}

fn coordinate() -> impl Strategy<Value = f64> {
    prop_oneof![
        (-3.0e7f64..3.0e7f64),
        (-30_000_000i64..30_000_000i64).prop_map(|v| v as f64 / 100.0),
        any::<f64>().prop_filter("finite", |v| v.is_finite())
    ]
}

proptest! {
    #[test]
    fn parsing_never_panics(s in ".*") {
        let _ = parse_clipboard(&s);
        let _ = parse_java_double(&s);
    }

    #[test]
    fn parsing_never_panics_on_structured_garbage(
        prefix in prop_oneof![Just("/execute in "), Just("/setblock "), Just("")],
        body in "[ -~\\u{0130}\\u{0131}\\t\\n]{0,80}",
    ) {
        let _ = parse_clipboard(&format!("{prefix}{body}"));
    }

    #[test]
    fn f3c_roundtrips_exactly(
        x in coordinate(), y in coordinate(), z in coordinate(),
        yaw in coordinate(), pitch in coordinate(),
        dim in prop_oneof![Just(("overworld", Dimension::Overworld)), Just(("the_nether", Dimension::Nether)), Just(("the_end", Dimension::End))],
        namespace in prop_oneof![Just("minecraft:"), Just("")],
    ) {
        let s = format!("/execute in {namespace}{} run tp @s {x} {y} {z} {yaw} {pitch}", dim.0);
        let ClipboardInput::Detailed(p) = parse_clipboard(&s).expect("valid F3+C") else { panic!("not detailed") };
        prop_assert_eq!(p.x_in_player_dimension, x);
        prop_assert_eq!(p.y_in_player_dimension, Some(y));
        prop_assert_eq!(p.z_in_player_dimension, z);
        prop_assert_eq!(p.horizontal_angle, yaw);
        prop_assert_eq!(p.vertical_angle, Some(pitch));
        prop_assert_eq!(p.dimension, dim.1);
    }

    #[test]
    fn f3c_with_two_decimals_roundtrips(x in -3_000_000_000i64..3_000_000_000i64, yaw in -36000i64..36000i64) {
        let (x, yaw) = (x as f64 / 100.0, yaw as f64 / 100.0);
        let s = format!("/execute in minecraft:overworld run tp @s {x:.2} 70.00 {x:.2} {yaw:.2} -31.40");
        let data = parse_f3c(&s).expect("valid F3+C");
        prop_assert_eq!((data.x, data.z, data.horizontal_angle), (x, x, yaw));
    }

    #[test]
    fn manual_input_adds_half_to_block_coordinates(x in -30_000_000i32..30_000_000, z in -30_000_000i32..30_000_000, angle in -1800i32..1800, correction in -20i32..20) {
        let angle = angle as f64 / 10.0;
        let d = parse_input_1_12(&format!("{x} {z} {angle:?} {correction}")).expect("valid input");
        prop_assert_eq!((d.x, d.z, d.horizontal_angle, d.correction_increments), (x as f64 + 0.5, z as f64 + 0.5, angle, correction));
        let d = parse_input_1_12(&format!("{x}.0 {z}.0 {angle:?}")).expect("valid input");
        prop_assert_eq!((d.x, d.z, d.correction_increments), (x as f64, z as f64, 0));
    }

    #[test]
    fn f3i_roundtrips(x in any::<i32>(), y in any::<i32>(), z in any::<i32>()) {
        let d = parse_f3i(&format!("/setblock {x} {y} {z} minecraft:bone_block[axis=y]")).expect("valid F3+I");
        prop_assert_eq!((d.x, d.y, d.z), (x, y, z));
    }

    #[test]
    fn java_double_agrees_with_rust_on_plain_decimals(v in any::<f64>().prop_filter("finite", |v| v.is_finite())) {
        prop_assert_eq!(parse_java_double(&format!("{v}")), Some(v));
        prop_assert_eq!(parse_java_double(&format!("{v:e}")), Some(v));
    }

    #[test]
    fn hotkey_encoding_roundtrips(idx in 0usize..Key::ALL.len(), modifiers in 0i32..256, platform in prop_oneof![Just(Platform::Mac), Just(Platform::Linux)]) {
        let key = Key::ALL[idx];
        let binding = HotkeyBinding::from_press(KeyPress { key, modifiers }, platform);
        prop_assert_eq!(decode_key(binding.code, platform), key);
        prop_assert_eq!(binding.code, encode_key(key, platform));
        let press = KeyPress { key, modifiers };
        prop_assert!(binding.matches(press, platform));
    }
}

/// Lines are `utf8-hex-of-input double-bits-hex-or-ERR int-or-ERR`, produced by running the real
/// `Double.parseDouble` / `Integer.parseInt` over a mixed corpus of valid and malformed strings.
#[test]
fn number_parsing_matches_java_golden_corpus() {
    let golden = include_str!("data/java_number_parsing_golden.txt");
    let mut checked = 0;
    for line in golden.lines() {
        let mut parts = line.rsplitn(3, ' ');
        let (int_result, double_result, hex) = (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap_or(""),
        );
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        let input = String::from_utf8(bytes).unwrap();

        let got_double = parse_java_double(&input).map(|v| {
            if v.is_nan() {
                0x7ff8000000000000
            } else {
                v.to_bits()
            }
        });
        let want_double =
            (double_result != "ERR").then(|| u64::from_str_radix(double_result, 16).unwrap());
        assert_eq!(got_double, want_double, "double {input:?}");

        let got_int = nbb_input::java_parse::parse_java_int(&input);
        let want_int = int_result.parse::<i32>().ok();
        // Java accepts non-ASCII Unicode digits in Integer.parseInt; those inputs are expected to differ.
        if input.is_ascii() {
            assert_eq!(got_int, want_int, "int {input:?}");
        }
        checked += 1;
    }
    assert!(checked > 4000);
}
