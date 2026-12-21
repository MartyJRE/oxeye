//! Certainty calibration of the classic and robust stronghold models on simulated runs, extending
//! `CertaintyCalibrationSimulation.java` with botched throws. Strongholds are generated like Minecraft (all rings,
//! per-stronghold radius, biome snapping with every biome valid).
//!
//! `cargo test -p oxeye-core --test robust_simulation -- --ignored --nocapture` prints the full tables; `SIM_N`
//! sets the iterations per scenario.

use std::f64::consts::PI;

use oxeye_core::calculator::{Calculator, CalculatorResult};
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use oxeye_core::math;
use oxeye_core::settings::{
    BroadComponent, CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel,
};
use oxeye_core::stronghold::{Chunk, DIST_PARAM, NUM_STRONGHOLDS};
use oxeye_core::version::McVersion;

const VERSION: McVersion = McVersion::Pre119;
const MAX_PLAYER_DISTANCE: f64 = 3000.0;
const TARGET_CERTAINTY: f64 = 0.95;
const MAX_EXTRA_EYES: u32 = 6;
const BUCKETS: usize = 10;

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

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

    fn below(&mut self, n: u32) -> u32 {
        (self.f64() * f64::from(n)) as u32
    }

    fn sign(&mut self) -> f64 {
        if self.next_u64() & 1 == 0 {
            1.0
        } else {
            -1.0
        }
    }

    fn gaussian(&mut self) -> f64 {
        let u1 = self.f64().max(1e-300);
        let u2 = self.f64();
        (-2.0 * math::ln(u1)).sqrt() * math::cos(2.0 * PI * u2)
    }
}

/// `ChunkGenerator.generateRingPositions` (1.18) with every biome valid.
fn generate_strongholds(rng: &mut Rng) -> Vec<Chunk> {
    let distance = f64::from(DIST_PARAM);
    let count = NUM_STRONGHOLDS;
    let mut spread = 3;
    let mut strongholds = Vec::with_capacity(count as usize);
    let mut angle = rng.f64() * PI * 2.0;
    let mut ring_position = 0;
    let mut ring = 0;
    for i in 0..count {
        let d = (4.0 * distance + distance * f64::from(ring) * 6.0) + (rng.f64() - 0.5) * (distance * 2.5);
        let cx = (math::cos(angle) * d).round() as i32;
        let cz = (math::sin(angle) * d).round() as i32;
        strongholds.push(Chunk::new(snap(cx, rng), snap(cz, rng)));
        angle += PI * 2.0 / f64::from(spread);
        ring_position += 1;
        if ring_position == spread {
            ring += 1;
            ring_position = 0;
            spread += 2 * spread / (ring + 1);
            spread = spread.min(count - i);
            angle += rng.f64() * PI * 2.0;
        }
    }
    strongholds
}

fn snap(chunk: i32, rng: &mut Rng) -> i32 {
    let quart = (chunk * 16 + 8) >> 2;
    let offset = rng.below(57) as i32 - 28;
    (quart + offset) >> 2
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Strongholds sorted by distance from the position.
fn by_distance(strongholds: &[Chunk], x: f64, z: f64) -> Vec<Chunk> {
    let coord = f64::from(VERSION.stronghold_chunk_coord());
    let d2 = |c: &Chunk| {
        let dx = f64::from(c.x) * 16.0 + coord - x;
        let dz = f64::from(c.z) * 16.0 + coord - z;
        dx * dx + dz * dz
    };
    let mut sorted = strongholds.to_vec();
    sorted.sort_by(|a, b| d2(a).total_cmp(&d2(b)));
    sorted
}

fn angle_to(c: &Chunk, x: f64, z: f64) -> f64 {
    let coord = f64::from(VERSION.stronghold_chunk_coord());
    let dx = f64::from(c.x) * 16.0 + coord - x;
    let dz = f64::from(c.z) * 16.0 + coord - z;
    -math::atan2(dx, dz) * 180.0 / PI
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Failure {
    /// Thrown or measured while moving: a few tenths to a couple of degrees.
    Moved,
    /// Wrong pixel adjustment: 2 to 6 subpixel steps of 0.01 in the wrong direction.
    PixelSteps,
    /// The eye flew to the second closest stronghold.
    OtherStronghold,
}

const FAILURES: [Failure; 3] = [Failure::Moved, Failure::PixelSteps, Failure::OtherStronghold];

impl Failure {
    fn name(self) -> &'static str {
        match self {
            Failure::Moved => "moved",
            Failure::PixelSteps => "pixel steps",
            Failure::OtherStronghold => "other SH",
        }
    }
}

/// A simulated player in one world: throws eyes and walks sideways between them.
struct Run {
    strongholds: Vec<Chunk>,
    x: f64,
    z: f64,
    throws: Vec<EnderEyeThrow>,
    target: Option<Chunk>,
    /// Some eye was thrown closer to another stronghold than the first eye's.
    target_changed: bool,
    sigma: f64,
}

impl Run {
    fn new(rng: &mut Rng, sigma: f64) -> Self {
        let strongholds = generate_strongholds(rng);
        let r = rng.f64() * MAX_PLAYER_DISTANCE;
        let phi = rng.f64() * 2.0 * PI;
        Self {
            strongholds,
            x: r * math::sin(phi),
            z: r * math::cos(phi),
            throws: Vec::new(),
            target: None,
            target_changed: false,
            sigma,
        }
    }

    fn throw(&mut self, rng: &mut Rng, failure: Option<Failure>) {
        if let Some(last) = self.throws.last() {
            let phi = last.horizontal_angle_without_correction.to_radians();
            let sideways = (20.0 + rng.f64() * 280.0) * rng.sign();
            let forward = rng.f64() * 100.0;
            self.x += math::cos(phi) * sideways - math::sin(phi) * forward;
            self.z += math::sin(phi) * sideways + math::cos(phi) * forward;
        }
        let (px, pz) = (round2(self.x), round2(self.z));
        let sorted = by_distance(&self.strongholds, px, pz);
        let closest = sorted[0];
        self.target_changed |= !self.target.get_or_insert(closest).same_chunk(&closest);
        let noise = rng.gaussian() * self.sigma;
        let angle = match failure {
            None => angle_to(&closest, px, pz) + noise,
            Some(Failure::Moved) => {
                // Log-uniform, so small (hard to spot) errors are as common as large ones
                let magnitude = 0.1 * math::exp(rng.f64() * math::ln(20.0));
                angle_to(&closest, px, pz) + noise + rng.sign() * magnitude
            }
            Some(Failure::PixelSteps) => {
                angle_to(&closest, px, pz) + noise + rng.sign() * f64::from(2 + rng.below(5)) * 0.01
            }
            Some(Failure::OtherStronghold) => angle_to(&sorted[1], px, pz) + noise,
        };
        self.throws.push(EnderEyeThrow::new(px, pz, round2(angle), -31.6, 0.0, 0, EnderEyeThrowType::Normal));
    }
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    certainty: f64,
    /// The predicted chunk holds a stronghold (any of them: the player finds one either way).
    hit: bool,
    target_changed: bool,
    failed: bool,
    /// Index of the botched throw the model flagged, if any.
    flagged: Option<usize>,
    bad_indices: [Option<usize>; 2],
    extra_eyes: Option<u32>,
    /// Whether the prediction at 95% (or after the last extra eye) was the target.
    hit_at_stop: bool,
}

#[derive(Debug, Clone, Copy)]
struct Scenario {
    eyes: usize,
    sigma: f64,
    /// Failures of the corrupted throws, which are picked at random among the first `eyes`.
    bad: [Option<Failure>; 2],
    /// Throw good eyes until the top prediction reaches 95%.
    extra_eyes: bool,
}

fn calculator(sigma: f64, model: StrongholdModel) -> Calculator {
    let std =
        StandardDeviationSettings { std: sigma, alt_std: sigma, manual_std: sigma, boat_std: sigma, zoomed_std: None };
    Calculator::new(CalculatorSettings::new(true, VERSION).with_stronghold_model(model), std)
}

fn evaluate(result: Option<&CalculatorResult>, strongholds: &[Chunk]) -> (f64, bool, bool) {
    match result {
        Some(r) if r.success() => {
            let best = r.best_prediction().chunk;
            (best.weight, strongholds.iter().any(|s| s.same_chunk(&best)), false)
        }
        _ => (0.0, false, true),
    }
}

fn run_sample(scenario: &Scenario, model: StrongholdModel, seed: u64) -> Sample {
    let mut rng = Rng::new(seed);
    let mut run = Run::new(&mut rng, scenario.sigma);
    let mut bad_indices = [None, None];
    let n_bad = scenario.bad.iter().flatten().count();
    let mut candidates: Vec<usize> = (0..scenario.eyes).collect();
    for slot in bad_indices.iter_mut().take(n_bad) {
        let pick = rng.below(candidates.len() as u32) as usize;
        *slot = Some(candidates.remove(pick));
    }
    for i in 0..scenario.eyes {
        let failure = bad_indices.iter().position(|b| *b == Some(i)).and_then(|slot| scenario.bad[slot]);
        run.throw(&mut rng, failure);
    }
    let calc = calculator(scenario.sigma, model);
    let divine = DivineContext::new(None);
    let result = calc.triangulate(&run.throws, &divine);
    let (certainty, hit, failed) = evaluate(result.as_ref(), &run.strongholds);
    let target_changed = run.target_changed;
    let flagged = result.as_ref().and_then(|r| r.suspected_throws().first().copied());

    let mut extra_eyes = None;
    let mut hit_at_stop = hit;
    if scenario.extra_eyes {
        let mut current = (certainty, hit, failed);
        let mut extra = 0;
        while (current.2 || current.0 < TARGET_CERTAINTY) && extra < MAX_EXTRA_EYES {
            run.throw(&mut rng, None);
            extra += 1;
            current = evaluate(calc.triangulate(&run.throws, &divine).as_ref(), &run.strongholds);
        }
        if !current.2 && current.0 >= TARGET_CERTAINTY {
            extra_eyes = Some(extra);
        }
        hit_at_stop = current.1;
    }
    Sample { certainty, hit, target_changed, failed, flagged, bad_indices, extra_eyes, hit_at_stop }
}

fn run_scenario(scenario: &Scenario, model: StrongholdModel, iterations: usize, seed: u64) -> Vec<Sample> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut samples = vec![None; iterations];
    std::thread::scope(|s| {
        for (t, slice) in samples.chunks_mut(iterations.div_ceil(threads).max(1)).enumerate() {
            let offset = t * iterations.div_ceil(threads).max(1);
            s.spawn(move || {
                for (j, slot) in slice.iter_mut().enumerate() {
                    let i = (offset + j) as u64;
                    *slot = Some(run_sample(scenario, model, seed.wrapping_add(1_000_003 * i)));
                }
            });
        }
    });
    samples.into_iter().map(Option::unwrap).collect()
}

#[derive(Debug, Clone, Copy, Default)]
struct Stats {
    failures: usize,
    hit_rate: f64,
    mean_certainty: f64,
    brier: f64,
    ece: f64,
    /// Bad eye flagged as suspected (one-bad) / any eye flagged (clean).
    flag_rate: f64,
    reached: f64,
    mean_extra_eyes: f64,
    hit_at_stop: f64,
}

/// Failures count as certainty 0 and a miss, so models are compared on every run.
fn stats(samples: &[Sample]) -> Stats {
    let n = samples.len();
    let mut count = [0usize; BUCKETS];
    let mut certainty_sum = [0.0; BUCKETS];
    let mut hits = [0usize; BUCKETS];
    let mut s = Stats::default();
    let mut flag_population = 0usize;
    let mut extra_sum = 0.0;
    for sample in samples {
        s.failures += usize::from(sample.failed);
        let b = ((sample.certainty * BUCKETS as f64) as usize).min(BUCKETS - 1);
        count[b] += 1;
        certainty_sum[b] += sample.certainty;
        hits[b] += usize::from(sample.hit);
        s.hit_rate += f64::from(u8::from(sample.hit));
        s.mean_certainty += sample.certainty;
        let e = sample.certainty - f64::from(u8::from(sample.hit));
        s.brier += e * e;
        // Clean runs count false flags among runs whose eyes all pointed at one stronghold
        if sample.bad_indices[0].is_some() || !sample.target_changed {
            flag_population += 1;
            let flagged = match (sample.flagged, sample.bad_indices[0]) {
                (Some(f), Some(_)) => sample.bad_indices.contains(&Some(f)),
                (Some(_), None) => true,
                _ => false,
            };
            s.flag_rate += f64::from(u8::from(flagged));
        }
        if let Some(extra) = sample.extra_eyes {
            s.reached += 1.0;
            extra_sum += f64::from(extra);
        } else {
            extra_sum += f64::from(MAX_EXTRA_EYES);
        }
        s.hit_at_stop += f64::from(u8::from(sample.hit_at_stop));
    }
    for b in 0..BUCKETS {
        if count[b] > 0 {
            let mean = certainty_sum[b] / count[b] as f64;
            let rate = hits[b] as f64 / count[b] as f64;
            s.ece += count[b] as f64 / n as f64 * (mean - rate).abs();
        }
    }
    let nf = n as f64;
    s.hit_rate /= nf;
    s.mean_certainty /= nf;
    s.brier /= nf;
    s.flag_rate /= flag_population.max(1) as f64;
    s.reached /= nf;
    s.mean_extra_eyes = extra_sum / nf;
    s.hit_at_stop /= nf;
    s
}

fn robust_default() -> StrongholdModel {
    StrongholdModel::Robust(RobustSettings::default())
}

fn models() -> [(&'static str, StrongholdModel); 2] {
    [("classic", StrongholdModel::Classic), ("robust", robust_default())]
}

const SIGMAS: [f64; 4] = [0.005, 0.01, 0.03, 0.1];

fn print_clean(iterations: usize) {
    println!("\n### Clean runs (n={iterations} per row)\n");
    println!("| eyes | sigma | model | hit | mean cert | Brier | ECE | failed | false flag |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for eyes in 1..=3 {
        for sigma in SIGMAS {
            let scenario = Scenario { eyes, sigma, bad: [None, None], extra_eyes: false };
            for (name, model) in models() {
                let s = stats(&run_scenario(&scenario, model, iterations, 1234567 + 7919 * eyes as u64));
                println!(
                    "| {eyes} | {sigma} | {name} | {:.3} | {:.3} | {:.4} | {:.4} | {} | {:.3} |",
                    s.hit_rate, s.mean_certainty, s.brier, s.ece, s.failures, s.flag_rate
                );
            }
        }
    }
}

fn print_bad(iterations: usize) {
    println!("\n### One bad eye out of 3 (n={iterations} per row; extra good eyes until >=95%, capped at {MAX_EXTRA_EYES})\n");
    println!("| failure | sigma | model | hit | mean cert | Brier | ECE | failed | bad eye flagged | reached 95% | extra eyes | hit at stop |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    for failure in FAILURES {
        for sigma in SIGMAS {
            let scenario = Scenario { eyes: 3, sigma, bad: [Some(failure), None], extra_eyes: true };
            for (name, model) in models() {
                let s = stats(&run_scenario(&scenario, model, iterations, 7654321));
                println!(
                    "| {} | {sigma} | {name} | {:.3} | {:.3} | {:.4} | {:.4} | {} | {:.3} | {:.3} | {:.2} | {:.3} |",
                    failure.name(),
                    s.hit_rate,
                    s.mean_certainty,
                    s.brier,
                    s.ece,
                    s.failures,
                    s.flag_rate,
                    s.reached,
                    s.mean_extra_eyes,
                    s.hit_at_stop
                );
            }
        }
    }
}

fn print_two_bad(iterations: usize) {
    println!("\n### Two bad eyes out of 4: moved + other stronghold (n={iterations} per row)\n");
    println!("| sigma | model | hit | mean cert | Brier | ECE | failed | a bad eye flagged | reached 95% | extra eyes | hit at stop |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for sigma in SIGMAS {
        let scenario =
            Scenario { eyes: 4, sigma, bad: [Some(Failure::Moved), Some(Failure::OtherStronghold)], extra_eyes: true };
        for (name, model) in models() {
            let s = stats(&run_scenario(&scenario, model, iterations, 9999991));
            println!(
                "| {sigma} | {name} | {:.3} | {:.3} | {:.4} | {:.4} | {} | {:.3} | {:.3} | {:.2} | {:.3} |",
                s.hit_rate,
                s.mean_certainty,
                s.brier,
                s.ece,
                s.failures,
                s.flag_rate,
                s.reached,
                s.mean_extra_eyes,
                s.hit_at_stop
            );
        }
    }
}

fn print_sensitivity(iterations: usize) {
    println!("\n### Sensitivity over epsilon and the broad component (n={iterations} per group, sigma in {{0.01, 0.03, 0.1}})\n");
    println!("clean = 2 and 3 clean eyes; moved / other SH = 3 eyes with one such eye.\n");
    println!("| broad | eps | clean hit | clean ECE | clean Brier | moved hit | moved ECE | moved extra | other SH hit | other SH ECE | other SH extra |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let broads = [
        ("uniform", BroadComponent::UNIFORM),
        ("N(10 sigma)", BroadComponent::gaussian(10.0, 0.0)),
        ("N(max(10 sigma, 1 deg))", BroadComponent::gaussian(10.0, 1.0)),
        ("N(max(10 sigma, 3 deg))", BroadComponent::gaussian(10.0, 3.0)),
        (
            "1/2 N(max(10 sigma, 1 deg)) + 1/2 uniform",
            BroadComponent { gaussian_weight: 0.5, sigma_multiple: 10.0, min_degrees: 1.0 },
        ),
    ];
    for (broad_name, broad) in broads {
        for eps in [0.01, 0.03, 0.05, 0.1] {
            let model = StrongholdModel::Robust(RobustSettings { outlier_probability: eps, broad });
            print_sensitivity_row(broad_name, &format!("{eps}"), sensitivity_row(model, iterations));
        }
    }
    print_sensitivity_row("classic", "-", sensitivity_row(StrongholdModel::Classic, iterations));
}

fn sensitivity_row(model: StrongholdModel, iterations: usize) -> [Stats; 3] {
    let mut groups = [Vec::new(), Vec::new(), Vec::new()];
    let per = iterations / 3;
    for sigma in [0.01, 0.03, 0.1] {
        for eyes in [2, 3] {
            let scenario = Scenario { eyes, sigma, bad: [None, None], extra_eyes: false };
            groups[0].extend(run_scenario(&scenario, model, per / 2, 31337 + eyes as u64));
        }
        for (g, failure) in [(1, Failure::Moved), (2, Failure::OtherStronghold)] {
            let scenario = Scenario { eyes: 3, sigma, bad: [Some(failure), None], extra_eyes: true };
            groups[g].extend(run_scenario(&scenario, model, per, 4242));
        }
    }
    groups.map(|g| stats(&g))
}

fn print_sensitivity_row(name: &str, eps: &str, [clean, moved, other]: [Stats; 3]) {
    println!(
        "| {name} | {eps} | {:.3} | {:.4} | {:.4} | {:.3} | {:.4} | {:.2} | {:.3} | {:.4} | {:.2} |",
        clean.hit_rate,
        clean.ece,
        clean.brier,
        moved.hit_rate,
        moved.ece,
        moved.mean_extra_eyes,
        other.hit_rate,
        other.ece,
        other.mean_extra_eyes
    );
}

fn iterations() -> usize {
    std::env::var("SIM_N").ok().and_then(|v| v.parse().ok()).unwrap_or(2000)
}

#[test]
#[ignore = "takes minutes; run with --ignored --nocapture"]
fn robust_simulation_full() {
    let n = iterations();
    let t0 = std::time::Instant::now();
    print_clean(n);
    print_bad(n);
    print_two_bad(n);
    print_sensitivity(n);
    println!("\nTotal time: {:.1} s", t0.elapsed().as_secs_f64());
}

#[test]
fn robust_model_sets_a_botched_eye_aside_and_keeps_clean_runs() {
    let n = 48;
    let bad = Scenario { eyes: 3, sigma: 0.01, bad: [Some(Failure::Moved), None], extra_eyes: false };
    let classic = stats(&run_scenario(&bad, StrongholdModel::Classic, n, 77));
    let robust = stats(&run_scenario(&bad, robust_default(), n, 77));
    assert!(robust.hit_rate > classic.hit_rate + 0.2, "robust {robust:?} classic {classic:?}");
    assert!(robust.flag_rate > 0.5, "{robust:?}");

    let clean = Scenario { eyes: 2, sigma: 0.01, bad: [None, None], extra_eyes: false };
    let classic = stats(&run_scenario(&clean, StrongholdModel::Classic, n, 78));
    let robust = stats(&run_scenario(&clean, robust_default(), n, 78));
    assert!(robust.hit_rate >= classic.hit_rate - 0.05, "robust {robust:?} classic {classic:?}");
    assert!((robust.mean_certainty - classic.mean_certainty).abs() < 0.05, "robust {robust:?} classic {classic:?}");
}
