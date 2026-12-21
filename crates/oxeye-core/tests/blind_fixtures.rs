mod common;

use common::{load, num, Checker};
use oxeye_core::blind::{BlindEvaluation, BlindPosition};
use oxeye_core::calculator::Calculator;
use oxeye_core::divine::{DivineContext, Fossil};
use oxeye_core::settings::{CalculatorSettings, StandardDeviationSettings};
use oxeye_core::version::McVersion;

#[test]
fn replay_blind() {
    let ck = Checker::new("blind.json");
    let root = load("blind.json");
    let std = StandardDeviationSettings { std: 0.1, alt_std: 0.1, manual_std: 0.03, boat_std: 0.001, zoomed_std: None };
    for s in root["scenarios"].as_array().unwrap() {
        let id = s["id"].as_str().unwrap();
        let version: McVersion = serde_json::from_value(s["mc_version"].clone()).unwrap();
        let calculator = Calculator::new(CalculatorSettings::new(true, version), std);
        let divine = DivineContext::new(s["fossil_x"].as_i64().map(|x| Fossil::new(x as i32)));
        let b = calculator.blind(BlindPosition::new(num(&s["nether_x"]), num(&s["nether_z"])), &divine);
        let e = &s["result"];
        ck.close(id, "x", b.x, &e["x"]);
        ck.close(id, "z", b.z, &e["z"]);
        ck.close(id, "highroll_probability", b.highroll_probability, &e["highroll_probability"]);
        ck.close(id, "highroll_threshold", b.highroll_threshold, &e["highroll_threshold"]);
        ck.close(id, "average_distance", b.average_distance, &e["average_distance"]);
        ck.close(id, "avg_distance_derivative", b.avg_distance_derivative, &e["avg_distance_derivative"]);
        ck.close(
            id,
            "ninetieth_percentile_derivative",
            b.ninetieth_percentile_derivative,
            &e["ninetieth_percentile_derivative"],
        );
        ck.close(id, "improve_direction", b.improve_direction, &e["improve_direction"]);
        ck.close(id, "improve_distance", b.improve_distance, &e["improve_distance"]);
        ck.close(id, "opt_highroll_prob", b.opt_highroll_prob, &e["opt_highroll_prob"]);
        let evaluation: BlindEvaluation = serde_json::from_value(e["evaluation"].clone()).unwrap();
        ck.eq(id, "evaluation", b.evaluation, evaluation);
        let (value, key) = b.evaluation_value_and_key();
        ck.close(id, "evaluation_value_f32", f64::from(value), &e["evaluation_value_f32"]);
        ck.eq(id, "evaluation_key", key, e["evaluation_key"].as_str().unwrap());
    }
    ck.report();
}
