use nbb_core::blind::BlindPosition;
use nbb_core::calculator::Calculator;
use nbb_core::divine::{DivineContext, Fossil};
use nbb_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use nbb_core::settings::{CalculatorSettings, StandardDeviationSettings};
use nbb_core::version::McVersion;
use proptest::prelude::*;

fn throw_type() -> impl Strategy<Value = EnderEyeThrowType> {
    prop_oneof![
        Just(EnderEyeThrowType::Normal),
        Just(EnderEyeThrowType::NormalWithAltStd),
        Just(EnderEyeThrowType::Manual),
        Just(EnderEyeThrowType::Boat),
    ]
}

fn eye_throw() -> impl Strategy<Value = EnderEyeThrow> {
    (-30000.0..30000.0f64, -30000.0..30000.0f64, -720.0..720.0f64, -2.0..2.0f64, throw_type())
        .prop_map(|(x, z, angle, correction, t)| EnderEyeThrow::new(x, z, angle, -31.6, correction, 0, t))
}

fn sigma() -> impl Strategy<Value = f64> {
    prop_oneof![Just(f64::from(0.1f32)), Just(f64::from(0.03f32)), Just(f64::from(0.001f32)), 0.0005..1.0f64]
}

fn std_settings() -> impl Strategy<Value = StandardDeviationSettings> {
    (sigma(), sigma(), sigma(), sigma()).prop_map(|(std, alt_std, manual_std, boat_std)| StandardDeviationSettings {
        std,
        alt_std,
        manual_std,
        boat_std,
    })
}

fn version() -> impl Strategy<Value = McVersion> {
    prop_oneof![Just(McVersion::Pre119), Just(McVersion::Post119)]
}

fn fossil() -> impl Strategy<Value = Option<Fossil>> {
    proptest::option::of((0..16).prop_map(Fossil::new))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// Weights are finite, non-negative and sum to 1, or are all zero when every chunk is contradicted.
    /// Java's `DiscretizedDensity.addDensity` leaves divine angular densities of about -1e-15 in a few bins
    /// (an interval ending a rounding error before a bin boundary), so weights may be negative by ~1e-30.
    #[test]
    fn posterior_is_a_distribution(
        throws in proptest::collection::vec(eye_throw(), 1..4),
        std in std_settings(),
        adv in any::<bool>(),
        version in version(),
        fossil in fossil(),
    ) {
        let calculator = Calculator::new(CalculatorSettings::new(adv, version), std);
        let divine = DivineContext::new(fossil);
        let posterior = calculator.posterior(&throws, &divine).unwrap();
        let mut sum = 0.0;
        for c in posterior.chunks() {
            prop_assert!(c.weight.is_finite() && c.weight >= -1e-20, "bad weight {:?}", c);
            sum += c.weight;
        }
        prop_assert!(sum == 0.0 || (sum - 1.0).abs() < 1e-9, "weights sum to {}", sum);

        let result = calculator.triangulate(&throws, &divine).unwrap();
        let certainty = result.best_prediction().chunk.weight;
        prop_assert!((0.0..=1.0).contains(&certainty), "certainty {}", certainty);
        for pair in result.top_chunks().windows(2) {
            prop_assert!(pair[0].weight >= pair[1].weight);
        }
    }

    #[test]
    fn blind_does_not_panic(x in -4000.0..4000.0f64, z in -4000.0..4000.0f64, fossil in fossil()) {
        let calculator = Calculator::new(CalculatorSettings::default(), StandardDeviationSettings { std: 0.1, alt_std: 0.1, manual_std: 0.03, boat_std: 0.001 });
        let b = calculator.blind(BlindPosition::new(x, z), &DivineContext::new(fossil));
        prop_assert!(b.highroll_probability >= 0.0);
        prop_assert!(b.average_distance.is_finite());
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 16, failure_persistence: None, ..ProptestConfig::default() })]

    /// Far-away and degenerate (but finite) throws must not panic; they usually early-return.
    #[test]
    fn far_throws_do_not_panic(
        x in prop_oneof![-3.0e7..3.0e7f64, Just(0.0), Just(-0.0)],
        z in prop_oneof![-3.0e7..3.0e7f64, Just(0.0)],
        angle in prop_oneof![-1.0e6..1.0e6f64, Just(180.0), Just(-180.0)],
        adv in any::<bool>(),
    ) {
        let std = f64::from(0.1f32);
        let calculator = Calculator::new(
            CalculatorSettings::new(adv, McVersion::Pre119),
            StandardDeviationSettings { std, alt_std: std, manual_std: std, boat_std: std },
        );
        let throws = [EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal)];
        let _ = calculator.triangulate(&throws, &DivineContext::new(None));
    }
}
