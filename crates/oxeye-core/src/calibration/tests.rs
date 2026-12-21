use super::stats::*;
use super::*;

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() < tolerance, "{a} vs {b}");
}

#[test]
fn chi_squared_quantiles_match_known_values() {
    close(chi_squared_quantile(0.9, 10.0), 15.98718, 1e-4);
    close(chi_squared_quantile(0.5, 1.0), 0.45494, 1e-4);
    close(chi_squared_quantile(0.875, 2.0), 4.158883, 1e-5);
    close(chi_squared_quantile(0.025, 20.0), 9.590777, 1e-5);
}

#[test]
fn student_t_p_values_match_tables() {
    close(student_t_two_sided_p(2.093, 19.0), 0.05, 2e-4);
    close(student_t_two_sided_p(2.861, 19.0), 0.01, 1e-4);
    close(student_t_two_sided_p(1.0, 1.0), 0.5, 1e-9);
    close(student_t_two_sided_p(0.0, 7.0), 1.0, 1e-12);
    close(incomplete_beta(2.0, 3.0, 0.4), 0.5248, 1e-4);
}

#[test]
fn medians_and_robust_sigma() {
    assert_eq!(median(&[]), None);
    assert_eq!(median(&[3.0, 1.0, 2.0]), Some(2.0));
    assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), Some(2.5));
    close(robust_sigma_about(&[-1.0, 1.0, -2.0, 2.0], 0.0).unwrap(), 1.5 * MAD_TO_SIGMA, 1e-12);
}

#[test]
fn the_classic_estimate_matches_java_and_its_interval_brackets_it() {
    let errors = [0.01, -0.02, 0.015, -0.005, 0.0];
    let java = (errors.iter().map(|e| e * e).sum::<f64>() / 4.5).sqrt();
    let estimate = sigma_about_zero(&errors, CONFIDENCE_LEVEL).unwrap();
    close(estimate.sigma, java, 1e-15);
    assert!(estimate.lower < estimate.sigma && estimate.sigma < estimate.upper);
    assert!(sigma_about_zero(&[0.1], CONFIDENCE_LEVEL).is_none());
    let about_mean = sigma_about_mean(&[1.0, 1.1, 0.9, 1.05, 0.95], CONFIDENCE_LEVEL).unwrap();
    assert!(about_mean.sigma < 0.1, "the offset is not spread");
}

#[test]
fn outliers_need_enough_samples_and_a_far_value() {
    let mut errors = vec![0.01, -0.01, 0.02, -0.02, 0.0, 0.015, -0.015, 0.005];
    assert!(outlier_flags(&errors, OUTLIER_SCREEN_K, OUTLIER_K, 8).iter().all(|f| !f));
    errors.push(0.3);
    let flags = outlier_flags(&errors, OUTLIER_SCREEN_K, OUTLIER_K, 8);
    assert_eq!(flags.iter().filter(|f| **f).count(), 1);
    assert!(flags[8]);
    assert!(outlier_flags(&errors[..5], OUTLIER_SCREEN_K, OUTLIER_K, 8).iter().all(|f| !f));
    assert!(outlier_flags(&[0.0; 10], OUTLIER_SCREEN_K, OUTLIER_K, 8).iter().all(|f| !f), "zero spread flags nothing");
}

#[test]
fn the_bias_test_tells_offset_from_noise() {
    let noise = [0.01, -0.012, 0.008, -0.009, 0.011, -0.01, 0.002, -0.001, 0.004, -0.003];
    assert!(bias_test(&noise).unwrap().p_value > 0.5);
    let shifted: Vec<f64> = noise.iter().map(|e| e + 0.02).collect();
    let test = bias_test(&shifted).unwrap();
    assert!(test.p_value < 1e-4, "{test:?}");
    close(test.mean, 0.02, 1e-3);
    assert_eq!(bias_test(&[0.0; 5]).unwrap().p_value, 1.0);
}

#[test]
fn saving_needs_twenty_throws_and_a_narrow_interval() {
    let zero = required_throws(Center::Zero);
    let mean = required_throws(Center::Mean);
    assert!((MIN_THROWS..=30).contains(&zero), "{zero}");
    assert!(mean >= zero, "estimating the mean costs a degree of freedom");
    assert!(relative_ci_width(zero, Center::Zero) <= MAX_RELATIVE_CI_WIDTH);
    assert!(relative_ci_width(zero - 1, Center::Zero) > MAX_RELATIVE_CI_WIDTH || zero == MIN_THROWS);
    let errors: Vec<f64> = (0..zero).map(|i| if i % 2 == 0 { 0.01 } else { -0.01 }).collect();
    let analysis = analyze(&errors, &[], false);
    assert!(analysis.precise_enough());
    let analysis = analyze(&errors[..zero - 3], &[], false);
    assert_eq!(analysis.throws_needed(), 3);
    assert!(!analysis.precise_enough());
}

#[test]
fn overrides_and_flags_decide_the_statuses() {
    let mut errors: Vec<f64> = (0..12).map(|i| f64::from(i % 5 - 2) * 0.01).collect();
    errors.push(0.5);
    let analysis = analyze(&errors, &[], false);
    assert_eq!(analysis.statuses[12], ThrowStatus::Outlier);
    assert_eq!(analysis.accepted, 12);
    let mut overrides = vec![None; 13];
    overrides[12] = Some(true);
    overrides[0] = Some(false);
    let analysis = analyze(&errors, &overrides, false);
    assert_eq!(analysis.statuses[12], ThrowStatus::IncludedOutlier);
    assert_eq!(analysis.statuses[0], ThrowStatus::Excluded);
    assert_eq!(analysis.accepted, 12);
    assert!(analysis.estimators_disagree, "an included gross error inflates only the classic estimate");
}

#[test]
fn a_bias_correction_switches_to_the_spread_about_the_mean() {
    let errors: Vec<f64> = (0..30).map(|i| 0.05 + if i % 2 == 0 { 0.01 } else { -0.01 }).collect();
    let uncorrected = analyze(&errors, &[], false);
    assert!(uncorrected.bias_significant);
    assert!(uncorrected.estimate.unwrap().sigma > 0.05, "the bias stays in σ about zero");
    let corrected = analyze(&errors, &[], true);
    assert_eq!(corrected.center, Center::Mean);
    assert!(corrected.estimate.unwrap().sigma < 0.012);
    close(corrected_crosshair(0.01, 0.05), -0.04, 1e-12);
    assert_eq!(corrected_crosshair(-0.9, 0.5), -1.0);
}

#[test]
fn the_sigma_target_follows_the_method() {
    assert_eq!(SigmaTarget::of(CalibrationMethod::Boat, true, true, true), SigmaTarget::SigmaBoat);
    assert_eq!(SigmaTarget::of(CalibrationMethod::Normal, true, false, true), SigmaTarget::SigmaManual);
    assert_eq!(SigmaTarget::of(CalibrationMethod::Zoomed, false, true, true), SigmaTarget::SigmaAlt);
    assert_eq!(SigmaTarget::of(CalibrationMethod::Zoomed, false, false, true), SigmaTarget::SigmaZoomed);
    assert_eq!(SigmaTarget::of(CalibrationMethod::Zoomed, false, false, false), SigmaTarget::Sigma);
    assert_eq!(SigmaTarget::of(CalibrationMethod::Normal, false, false, true), SigmaTarget::Sigma);
    for target in SigmaTarget::ALL {
        assert_eq!(SigmaTarget::from_key(target.key()), Some(target));
        let mut preferences = crate::preferences::Preferences::default();
        target.set(&mut preferences, 0.0123);
        assert_eq!(target.get(&preferences), f64::from(0.0123f32));
    }
    let mut preferences = Preferences::default();
    for (target, value) in [
        (SigmaTarget::Sigma, 0.07),
        (SigmaTarget::SigmaAlt, 0.02),
        (SigmaTarget::SigmaManual, 0.0123),
        (SigmaTarget::SigmaBoat, 0.0004),
    ] {
        target.set(&mut preferences, value);
        close(target.get(&preferences), value, 1e-7);
        assert_eq!(SigmaTarget::from_key(target.key()), Some(target));
    }
    assert_eq!(CalibrationMethod::from_id("zoomed"), Some(CalibrationMethod::Zoomed));
}

#[test]
fn game_heights_are_classified_against_the_display() {
    assert_eq!(classify_game_height(None, Some(1080.0), 16384.0), ViewClass::Unknown);
    assert_eq!(classify_game_height(Some(16384.0), Some(1440.0), 16384.0), ViewClass::Tall);
    assert_eq!(classify_game_height(Some(1080.0), Some(1080.0), 16384.0), ViewClass::Normal);
    assert_eq!(classify_game_height(Some(5000.0), Some(1080.0), 16384.0), ViewClass::Tall);
    assert_eq!(classify_game_height(Some(5000.0), Some(1440.0), 16384.0), ViewClass::Normal);
    assert_eq!(classify_game_height(Some(5000.0), None, 16384.0), ViewClass::Tall);
    assert_eq!(classify_game_height(Some(8000.0), Some(2160.0), 8000.0), ViewClass::Tall, "the configured height");
}

#[test]
fn a_smaller_sigma_gives_a_higher_example_certainty() {
    let preferences = Preferences::default();
    let loose = example_certainty(CalibrationMethod::Normal, false, 0.1, &preferences);
    let tight = example_certainty(CalibrationMethod::Normal, false, 0.01, &preferences);
    assert!(loose > 0.0 && loose < tight && tight <= 1.0, "{loose} {tight}");
}
