use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ApplyReport {
    /// Raw keys that do not exist on the target struct.
    pub unknown_keys: Vec<String>,
    /// Raw keys whose value could not be applied to the field's type; the default was kept.
    pub rejected_keys: Vec<String>,
}

/// Applies Java's all-strings preference values to a serde struct. Field types are taken from `T::default()`
/// (so a `String` field keeps "123" as text while an `i32` field parses it). Bad values are skipped, not fatal.
pub fn apply_raw<T: Serialize + DeserializeOwned + Default>(raw: &BTreeMap<String, String>) -> (T, ApplyReport) {
    let mut report = ApplyReport::default();
    let Ok(Value::Object(defaults)) = serde_json::to_value(T::default()) else {
        return (T::default(), report);
    };
    let mut merged = defaults.clone();
    for (key, text) in raw {
        let Some(template) = defaults.get(key) else {
            report.unknown_keys.push(key.clone());
            continue;
        };
        let candidate = coerce(template, text);
        let mut trial = defaults.clone();
        trial.insert(key.clone(), candidate.clone());
        if serde_json::from_value::<T>(Value::Object(trial)).is_ok() {
            merged.insert(key.clone(), candidate);
        } else {
            report.rejected_keys.push(key.clone());
        }
    }
    match serde_json::from_value(Value::Object(merged)) {
        Ok(value) => (value, report),
        Err(_) => (T::default(), report),
    }
}

fn coerce(template: &Value, text: &str) -> Value {
    match template {
        Value::String(_) => Value::String(text.to_owned()),
        Value::Bool(_) => parse_json(text.trim()),
        Value::Number(_) => parse_json(text.trim()),
        // Option fields default to null, so the target type is unknown: prefer a typed reading, else text.
        _ => match serde_json::from_str::<Value>(text.trim()) {
            Ok(v) if !v.is_object() && !v.is_array() => v,
            _ => Value::String(text.to_owned()),
        },
    }
}

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(default)]
    struct P {
        #[serde(rename = "autoReset")]
        auto_reset: bool,
        #[serde(rename = "fov")]
        fov: f32,
        count: i32,
        label: String,
        mode: Mode,
        extra: Option<i32>,
    }

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    enum Mode {
        #[default]
        #[serde(rename = "A")]
        A,
        #[serde(rename = "B")]
        B,
    }

    fn raw(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn converts_types_and_reports() {
        let (p, report) = apply_raw::<P>(&raw(&[
            ("autoReset", "true"),
            ("fov", "30.5"),
            ("count", "oops"),
            ("label", "123"),
            ("mode", "B"),
            ("extra", "9"),
            ("legacyKey", "1"),
        ]));
        assert_eq!(p, P { auto_reset: true, fov: 30.5, count: 0, label: "123".into(), mode: Mode::B, extra: Some(9) });
        assert_eq!(report.rejected_keys, vec!["count"]);
        assert_eq!(report.unknown_keys, vec!["legacyKey"]);
    }

    #[test]
    fn invalid_enum_keeps_default() {
        let (p, report) = apply_raw::<P>(&raw(&[("mode", "Z")]));
        assert_eq!(p.mode, Mode::A);
        assert_eq!(report.rejected_keys, vec!["mode"]);
    }
}
