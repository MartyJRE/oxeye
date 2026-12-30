//! Writes robust model results that the Java version in `java/` is tested against.
//! `cargo test --release -p oxeye-core --test export_robust_for_java -- --ignored`

use std::f64::consts::PI;

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType, ThrowTrust};
use oxeye_core::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};
use oxeye_core::version::McVersion;
use serde_json::json;

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.next()
    }
}

fn round(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

#[test]
#[ignore = "writes the fixture of the Java version"]
fn export() {
    let mut random = Random(2026);
    let mut cases = Vec::new();
    for i in 0..160 {
        let version = if i % 2 == 0 { McVersion::Pre119 } else { McVersion::Post119 };
        let sigma = [0.005, 0.01, 0.03, 0.1][i % 4];
        let advanced = i % 5 != 0;
        let target = |random: &mut Random| {
            let (r, phi) = (random.between(1400.0, 2600.0), random.between(-PI, PI));
            (r * phi.sin(), r * phi.cos())
        };
        let (stronghold, other) = (target(&mut random), target(&mut random));
        let (mut x, mut z) = (random.between(-900.0, 900.0), random.between(-900.0, 900.0));
        let throws: Vec<EnderEyeThrow> = (0..1 + i / 4 % 5)
            .map(|_| {
                x = round(x + random.between(-150.0, 150.0));
                z = round(z + random.between(-150.0, 150.0));
                let kind = random.next();
                let (aim, error) = match kind {
                    k if k < 0.12 => (stronghold, random.between(-3.0, 3.0)),
                    k if k < 0.2 => (other, 0.0),
                    _ => (stronghold, sigma * (random.next() + random.next() + random.next() - 1.5) * 2.0),
                };
                let trust = match random.next() {
                    t if t < 0.08 => ThrowTrust::Ignored,
                    t if t < 0.16 => ThrowTrust::Trusted,
                    _ => ThrowTrust::Auto,
                };
                let angle = round(-(aim.0 - x).atan2(aim.1 - z) * 180.0 / PI + error);
                EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal).with_trust(trust)
            })
            .collect();
        let std = StandardDeviationSettings {
            std: sigma,
            alt_std: sigma,
            manual_std: sigma,
            boat_std: sigma,
            zoomed_std: None,
        };
        let settings = CalculatorSettings::new(advanced, version)
            .with_stronghold_model(StrongholdModel::Robust(RobustSettings::default()));
        let result = Calculator::new(settings, std).triangulate(&throws, &DivineContext::new(None));
        let trust = |t: &EnderEyeThrow| ["AUTO", "TRUSTED", "IGNORED"][t.trust as usize];
        cases.push(json!({
            "version": if version == McVersion::Pre119 { "PRE_119" } else { "POST_119" },
            "sigma": sigma,
            "advanced": advanced,
            "throws": throws.iter().map(|t| json!([t.x, t.z, t.horizontal_angle_without_correction, trust(t)])).collect::<Vec<_>>(),
            "result": result.map(|r| json!({
                "success": r.success(),
                "chunks": r.top_chunks().iter().take(8).filter(|c| c.weight > 1e-6).map(|c| json!([c.x, c.z, c.weight])).collect::<Vec<_>>(),
                "mismeasured": r.throw_outliers().iter().map(|o| o.map(|o| json!([o.overall, o.top]))).collect::<Vec<_>>(),
                "suspected": r.suspected_throws(),
            })),
        }));
    }
    let lines: Vec<String> = cases.iter().map(ToString::to_string).collect();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../java/src/test/resources/robust_model.json");
    std::fs::write(path, format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
}
