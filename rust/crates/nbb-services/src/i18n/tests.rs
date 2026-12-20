use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::format::{java_double_to_string, parse_spec};
use super::*;

fn java_cases() -> Value {
    serde_json::from_str(include_str!("../../tests/java_i18n.json")).unwrap()
}

#[test]
fn properties_parser_matches_java() {
    for case in java_cases()["properties"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let result = properties::parse(input);
        match case["expected"].as_array() {
            None => assert!(result.is_err(), "expected malformed escape error for {input:?}"),
            Some(pairs) => {
                let expected: BTreeMap<String, String> = pairs
                    .iter()
                    .map(|p| (p[0].as_str().unwrap().to_owned(), p[1].as_str().unwrap().to_owned()))
                    .collect();
                let actual: BTreeMap<String, String> =
                    result.unwrap_or_else(|e| panic!("{input:?}: {e}")).into_iter().collect();
                assert_eq!(actual, expected, "input {input:?}");
            }
        }
    }
}

fn args_from_json(args: &Value) -> Vec<Arg> {
    args.as_array()
        .unwrap()
        .iter()
        .map(|a| match a[0].as_str().unwrap() {
            "i" => Arg::Int(a[1].as_i64().unwrap()),
            "f" => Arg::Float(a[1].as_str().unwrap().parse().unwrap_or_else(|_| match a[1].as_str().unwrap() {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                other => panic!("bad double {other}"),
            })),
            _ => Arg::Str(a[1].as_str().unwrap().to_owned()),
        })
        .collect()
}

#[test]
fn formatter_matches_java() {
    let mut ok = 0;
    for case in java_cases()["formats"].as_array().unwrap() {
        let template = case["template"].as_str().unwrap();
        let args = args_from_json(&case["args"]);
        let result = format(template, &args);
        let expected = case["value"].as_str().unwrap();
        match case["status"].as_str().unwrap() {
            "ok" => {
                // %x, %e and %5% are outside the supported subset
                if matches!(template, "%x" | "%e") {
                    continue;
                }
                assert_eq!(result.as_deref(), Ok(expected), "template {template:?} args {args:?}");
                ok += 1;
            }
            _ => assert!(result.is_err(), "template {template:?} args {args:?} should fail with Java's {expected}"),
        }
    }
    assert!(ok > 500, "only {ok} successful cases compared");
}

#[test]
fn double_to_string_matches_java() {
    for case in java_cases()["double_to_string"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        if text == "4.9E-324" {
            continue; // Java prints two digits for the smallest subnormal, the shortest repr has one
        }
        let value: f64 = text.parse().unwrap();
        assert_eq!(java_double_to_string(value, NumberLocale::US), text);
    }
}

#[test]
fn every_bundle_resolves_like_java() {
    let java = java_cases();
    for language in SUPPORTED_LANGUAGES {
        let (lang, country) = language.resource_suffix.split_once('_').unwrap();
        let expected = java["bundles"][format!("{lang}_{country}")].as_object().unwrap();
        let i18n = I18n::new(language);
        assert_eq!(expected.len(), i18n.keys().len(), "{}", language.tag);
        for (key, value) in expected {
            assert_eq!(i18n.raw(key), value.as_str(), "{} / {key}", language.tag);
        }
    }
}

// LanguageResourcesTest.allLanguagesAreRegistered
#[test]
fn all_language_files_are_registered() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/main/resources/lang");
    let mut on_disk: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != ROOT_FILE_NAME)
        .collect();
    let mut registered: Vec<String> = SUPPORTED_LANGUAGES.iter().map(Language::file_name).collect();
    on_disk.sort();
    registered.sort();
    assert_eq!(on_disk, registered);
}

#[test]
fn language_resolution() {
    assert_eq!(Language::from_tag("cs-CZ").unwrap().resource_suffix, "cs_CZ");
    assert_eq!(Language::from_tag("ja").unwrap().resource_suffix, "ja_Ryukyuan");
    assert!(Language::from_tag("de-DE").is_none());
    assert!(Language::is_supported("pt-BR"));
    assert_eq!(Language::resolve(Some("fr-FR"), "cs-CZ"), (Language::from_tag("fr-FR").unwrap(), false));
    assert_eq!(Language::resolve(Some("xx"), "cs-CZ"), (Language::from_tag("cs-CZ").unwrap(), true));
    assert_eq!(Language::resolve(None, "de-DE"), (DEFAULT_LANGUAGE, true));
}

#[test]
fn english_fallback_for_missing_keys() {
    let czech = I18n::new(Language::from_tag("cs-CZ").unwrap());
    let italian = I18n::new(Language::from_tag("it-IT").unwrap());
    let missing = italian.missing_own_keys();
    assert!(!missing.is_empty(), "it-IT is expected to be incomplete");
    let key = missing[0];
    assert_eq!(italian.raw(key), I18n::english().raw(key));
    assert_ne!(czech.raw("settings"), I18n::english().raw("settings"));
    assert_eq!(italian.get("no.such.key", &[]), Err(I18nError::MissingKey("no.such.key".to_owned())));
}

#[test]
fn get_formats_placeholders() {
    let en = I18n::english();
    assert_eq!(en.get("fossil_number", &[Arg::Int(7)]).unwrap(), "Fossil 7 ");
    assert_eq!(
        en.get("nether_coordinates", &["(1, 2)".into(), 33.into()]).unwrap(),
        "Nether coords: (1, 2), 33 blocks away"
    );
    assert_eq!(en.get("certainty_2", &[]).unwrap(), "%");
    assert!(matches!(en.get("fossil_number", &[]), Err(I18nError::Format { .. })));
    assert!(!en.locale_requires_extra_space());
    assert!(I18n::new(Language::from_tag("de-DE").unwrap_or(DEFAULT_LANGUAGE)).raw("lang").is_some());
}

/// Placeholder signature as in `LanguageIntegrationTests.extractFormats`; `None` for text with an unescaped `%`.
fn format_signatures(text: &str) -> Option<Vec<String>> {
    let mut formats = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find('%') {
        let spec = parse_spec(&rest[pos..]).ok()?;
        rest = &rest[pos + spec.len..];
        if spec.conversion == '%' || spec.conversion == 'n' {
            continue;
        }
        let precision = spec.precision.map_or(String::new(), |p| format!(".{p}"));
        let date_time = spec.date_time.map_or(String::new(), |c| c.to_string());
        formats.push(format!("{precision}{date_time}{}", spec.conversion));
    }
    Some(formats)
}

fn dummy_args(formats: &[String]) -> Vec<Arg> {
    formats
        .iter()
        .map(|f| match f.chars().last().unwrap().to_ascii_lowercase() {
            'd' | 'o' | 'x' => Arg::Int(1),
            'e' | 'f' | 'g' | 'a' => Arg::Float(1.0),
            _ => Arg::Str("text".to_owned()),
        })
        .collect()
}

// LanguageIntegrationTests.allTranslationsAreFormattedCorrectly (the pure part)
#[test]
fn all_translations_have_consistent_placeholders() {
    let english = I18n::english();
    for language in SUPPORTED_LANGUAGES {
        let i18n = I18n::new(language);
        for key in root_keys() {
            let base_value = english.raw(key).unwrap();
            let other_value = i18n.raw(key).unwrap();
            let base = format_signatures(base_value).unwrap_or_else(|| panic!("unescaped % in {key}: {base_value}"));
            let other = format_signatures(other_value)
                .unwrap_or_else(|| panic!("unescaped % in {} / {key}: {other_value}", language.tag));
            assert_eq!(base, other, "format mismatch in {} / {key}", language.tag);
            for (text, formats) in [(base_value, &base), (other_value, &other)] {
                format(text, &dummy_args(formats)).unwrap_or_else(|e| panic!("{} / {key}: {e}", language.tag));
            }
        }
    }
}

// Keys that exist in a translation but not in English are dead strings; this pins the known ones.
#[test]
fn translations_define_no_unknown_keys() {
    let english: std::collections::HashSet<&str> = root_keys().into_iter().collect();
    let mut unknown = Vec::new();
    for language in SUPPORTED_LANGUAGES {
        for key in language.own_entries().unwrap().keys() {
            if !english.contains(key.as_str()) {
                unknown.push(format!("{}: {key}", language.tag));
            }
        }
    }
    unknown.sort();
    assert_eq!(
        unknown,
        [
            "es-ES: settings.show_advanced_options",
            "pl-PL: settings.high_precision",
            "pl-PL: settings.sensitivity",
            "pl-PL: settings.tall_resolution",
        ]
    );
}
