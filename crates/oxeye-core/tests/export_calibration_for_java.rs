//! Writes calibration statistics that the Java version in `java/` is tested against.
//! `cargo test --release -p oxeye-core --test export_calibration_for_java -- --ignored`

use oxeye_core::calibration::{analyze, example_certainty, Analysis, CalibrationMethod, ThrowStatus};
use oxeye_core::preferences::Preferences;
use oxeye_core::version::McVersion;
use serde_json::{json, Value};

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.next()).sum::<f64>() - 6.0
    }
}

fn status(status: &ThrowStatus) -> &'static str {
    match status {
        ThrowStatus::Accepted => "ACCEPTED",
        ThrowStatus::Outlier => "OUTLIER",
        ThrowStatus::Excluded => "EXCLUDED",
        ThrowStatus::IncludedOutlier => "INCLUDED_OUTLIER",
    }
}

fn result(a: &Analysis) -> Value {
    json!({
        "statuses": a.statuses.iter().map(status).collect::<Vec<_>>(),
        "estimate": a.estimate.map(|e| [e.sigma, e.lower, e.upper]),
        "robust": a.robust,
        "disagree": a.estimators_disagree,
        "bias": a.bias.map(|b| [b.mean, b.p_value]),
        "bias_significant": a.bias_significant,
        "required": a.required_throws,
    })
}

#[test]
#[ignore = "writes the fixture of the Java version"]
fn export() {
    let mut random = Random(2026);
    let analyses: Vec<Value> = (0..120)
        .map(|i| {
            let sigma = [0.1, 0.03, 0.007, 0.0008][i % 4];
            let offset = if i % 3 == 0 { sigma * 0.7 } else { 0.0 };
            let errors: Vec<f64> = (0..i / 3)
                .map(|_| {
                    let mistake = if random.next() < 0.06 { 8.0 } else { 1.0 };
                    offset + sigma * mistake * random.normal()
                })
                .collect();
            let choices: Vec<Option<bool>> = errors
                .iter()
                .map(|_| match random.next() {
                    r if r < 0.05 => Some(false),
                    r if r < 0.1 => Some(true),
                    _ => None,
                })
                .collect();
            let corrected = i % 2 == 1;
            json!({
                "errors": errors,
                "choices": choices,
                "corrected": corrected,
                "result": result(&analyze(&errors, &choices, corrected)),
            })
        })
        .collect();
    let mut examples = Vec::new();
    for method in CalibrationMethod::ALL {
        for (version, name) in [(McVersion::Pre119, "PRE_119"), (McVersion::Post119, "POST_119")] {
            for sigma in [0.001, 0.007, 0.03, 0.1] {
                let preferences = Preferences { mc_version: version, ..Preferences::default() };
                let certainty = example_certainty(method, false, sigma, &preferences);
                examples.push(json!([method.id(), name, sigma, certainty]));
            }
        }
    }
    let lines = |values: &[Value]| values.iter().map(ToString::to_string).collect::<Vec<_>>().join(",\n");
    let text = format!("{{\"analyses\":[\n{}\n],\n\"examples\":[\n{}\n]}}\n", lines(&analyses), lines(&examples));
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../java/src/test/resources/calibration.json");
    std::fs::write(path, text).unwrap();
}
