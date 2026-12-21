//! Adversarial inputs for both stronghold models: no panic, no NaN, weights that sum to 1 or 0.

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::{DivineContext, Fossil};
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType, ThrowTrust};
use oxeye_core::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};
use oxeye_core::version::McVersion;

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[(self.f64() * items.len() as f64) as usize]
    }
}

fn models() -> [StrongholdModel; 2] {
    [StrongholdModel::Classic, StrongholdModel::Robust(RobustSettings::default())]
}

fn check(throws: &[EnderEyeThrow], sigma: f64, adv: bool, version: McVersion, fossil: Option<Fossil>, label: &str) {
    let std =
        StandardDeviationSettings { std: sigma, alt_std: sigma, manual_std: sigma, boat_std: sigma, zoomed_std: None };
    for model in models() {
        let calc = Calculator::new(CalculatorSettings::new(adv, version).with_stronghold_model(model), std);
        let Some(result) = calc.triangulate(throws, &DivineContext::new(fossil)) else { continue };
        let sum: f64 = result.top_chunks().iter().map(|c| c.weight).sum();
        for c in result.top_chunks() {
            assert!(c.weight.is_finite() && c.weight >= 0.0, "{label} {model:?}: weight {} at {c:?}", c.weight);
        }
        assert!(sum == 0.0 || (sum - 1.0).abs() < 1e-9, "{label} {model:?}: weights sum to {sum}");
        if result.success() {
            assert!((sum - 1.0).abs() < 1e-9, "{label} {model:?}");
        }
        for o in result.throw_outliers().iter().flatten() {
            assert!((0.0..=1.0 + 1e-12).contains(&o.overall), "{label}: outlier {o:?}");
            assert!((0.0..=1.0 + 1e-12).contains(&o.top), "{label}: outlier {o:?}");
        }
    }
}

#[test]
fn random_throws_never_produce_nan_or_unnormalised_weights() {
    let mut rng = Rng(42);
    let coords = [0.0, 0.3, -0.7, 8.0, 100.5, -1234.56, 2500.0, 5000.0, 23000.0, -24320.0, 30000.0, 1e6, 3e7, -3e7];
    let angles = [0.0, 180.0, -180.0, 179.99, -179.99, 90.0, -90.0, 45.0, 360.0, 720.5, -540.0, 1e9];
    let sigmas = [1e-6, 0.0007, 0.005, 0.03, 0.1, 1.0, 5.0];
    for i in 0..60 {
        let n = 1 + (rng.f64() * 4.0) as usize;
        let throws: Vec<EnderEyeThrow> = (0..n)
            .map(|_| {
                let x = rng.pick(&coords) + if rng.f64() < 0.5 { rng.f64() * 300.0 } else { 0.0 };
                let z = rng.pick(&coords) + if rng.f64() < 0.5 { rng.f64() * 300.0 } else { 0.0 };
                let angle = if rng.f64() < 0.5 { rng.pick(&angles) } else { rng.f64() * 360.0 - 180.0 };
                let t = EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal);
                t.with_trust(rng.pick(&[ThrowTrust::Auto, ThrowTrust::Auto, ThrowTrust::Trusted, ThrowTrust::Ignored]))
            })
            .collect();
        let sigma = rng.pick(&sigmas);
        let version = rng.pick(&[McVersion::Pre119, McVersion::Post119]);
        let fossil = if rng.f64() < 0.3 { Some(Fossil::new((rng.f64() * 16.0) as i32)) } else { None };
        check(&throws, sigma, rng.f64() < 0.8, version, fossil, &format!("case {i}: {throws:?} sigma {sigma}"));
    }
}

#[test]
fn degenerate_settings_do_not_panic() {
    let t = EnderEyeThrow::new(1000.0, 1000.0, 45.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal);
    let t2 = EnderEyeThrow::new(1100.0, 1000.0, 40.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal);
    for sigma in [0.0, -0.01, f64::NAN, f64::INFINITY, 1e-300, 1e300] {
        for version in [McVersion::Pre119, McVersion::Post119] {
            let std = StandardDeviationSettings {
                std: sigma,
                alt_std: sigma,
                manual_std: sigma,
                boat_std: sigma,
                zoomed_std: None,
            };
            for model in models() {
                let calc = Calculator::new(CalculatorSettings::new(true, version).with_stronghold_model(model), std);
                for throws in [&[t][..], &[t, t2][..], &[t, t][..]] {
                    if let Some(r) = calc.triangulate(throws, &DivineContext::new(None)) {
                        for c in r.top_chunks() {
                            assert!(!c.weight.is_nan(), "sigma {sigma} {model:?}: NaN weight");
                        }
                    }
                }
            }
        }
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for throw in [
            EnderEyeThrow::new(bad, 0.0, 0.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal),
            EnderEyeThrow::new(0.0, bad, 0.0, -31.6, 0.0, 0, EnderEyeThrowType::Normal),
            EnderEyeThrow::new(0.0, 0.0, bad, -31.6, 0.0, 0, EnderEyeThrowType::Normal),
        ] {
            check(&[throw], 0.03, true, McVersion::Pre119, None, &format!("{throw:?}"));
            check(&[t, throw], 0.03, true, McVersion::Pre119, None, &format!("{throw:?}"));
        }
    }
}
