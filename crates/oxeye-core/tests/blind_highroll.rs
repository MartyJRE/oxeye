use oxeye_core::blind::BlindPosition;
use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::settings::{CalculatorSettings, StandardDeviationSettings};
use oxeye_core::version::McVersion;

/// Monte Carlo estimates (5e7 worlds) of the chance that a stronghold is within 400 blocks of the blind
/// position, using the vanilla ring generation and measuring to `16 * chunk + stronghold_chunk_coord`.
const CASES: [(McVersion, f64, f64, f64); 8] = [
    (McVersion::Pre119, 0.0, -120.0, 0.00113),
    (McVersion::Post119, 0.0, -120.0, 0.00074),
    (McVersion::Pre119, -90.0, -90.0, 0.00437),
    (McVersion::Post119, -90.0, -90.0, 0.00331),
    (McVersion::Pre119, 21.65, 170.19, 0.05532),
    (McVersion::Post119, 21.65, 170.19, 0.05668),
    (McVersion::Pre119, 140.0, 40.0, 0.01902),
    (McVersion::Post119, 140.0, 40.0, 0.01992),
];

#[test]
fn highroll_probability_matches_stronghold_generation() {
    let std =
        StandardDeviationSettings { std: 0.01, alt_std: 0.01, manual_std: 0.01, boat_std: 0.01, zoomed_std: None };
    for (version, x, z, expected) in CASES {
        let calculator = Calculator::new(CalculatorSettings::new(true, version), std);
        let probability = calculator.blind(BlindPosition::new(x, z), &DivineContext::new(None)).highroll_probability;
        assert!(
            (probability - expected).abs() <= expected * 0.03,
            "{version:?} ({x}, {z}): expected {expected}, got {probability}"
        );
    }
}
