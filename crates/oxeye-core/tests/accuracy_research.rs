//! Research experiments behind `docs/audit-2026-12.md`: each ignored test prints one table.
//!
//! `cargo test --release -p oxeye-core --test accuracy_research -- --ignored --nocapture <name>`; `SIM_N` sets the
//! runs per row and `SIM_THREADS` caps the threads.

use std::f64::consts::PI;

use oxeye_core::calculator::Calculator;
use oxeye_core::divine::DivineContext;
use oxeye_core::endereye::{EnderEyeThrow, EnderEyeThrowType};
use oxeye_core::math;
use oxeye_core::settings::{CalculatorSettings, RobustSettings, StandardDeviationSettings, StrongholdModel};
use oxeye_core::statistics::{approximated_density, Approximations, Posterior, RayApproximatedPrior};
use oxeye_core::stronghold::{max_distance, Chunk, DIST_PARAM, NUM_STRONGHOLDS};
use oxeye_core::version::McVersion;

const VERSION: McVersion = McVersion::Pre119;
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

fn round_to(v: f64, step: f64) -> f64 {
    (v / step).round() * step
}

fn closest(strongholds: &[Chunk], x: f64, z: f64) -> Chunk {
    let coord = f64::from(VERSION.stronghold_chunk_coord());
    let d2 = |c: &Chunk| {
        let dx = f64::from(c.x) * 16.0 + coord - x;
        let dz = f64::from(c.z) * 16.0 + coord - z;
        dx * dx + dz * dz
    };
    *strongholds.iter().min_by(|a, b| d2(a).total_cmp(&d2(b))).unwrap()
}

fn angle_to(c: &Chunk, x: f64, z: f64) -> f64 {
    let coord = f64::from(VERSION.stronghold_chunk_coord());
    let dx = f64::from(c.x) * 16.0 + coord - x;
    let dz = f64::from(c.z) * 16.0 + coord - z;
    -math::atan2(dx, dz) * 180.0 / PI
}

/// A simulated player: walks sideways between throws like `robust_simulation`.
struct Walk {
    strongholds: Vec<Chunk>,
    x: f64,
    z: f64,
    last_angle: Option<f64>,
}

impl Walk {
    fn new(rng: &mut Rng) -> Self {
        let strongholds = generate_strongholds(rng);
        let r = rng.f64() * 3000.0;
        let phi = rng.f64() * 2.0 * PI;
        Self { strongholds, x: r * math::sin(phi), z: r * math::cos(phi), last_angle: None }
    }

    /// The rounded throw position and the true angle to the closest stronghold from it.
    fn next(&mut self, rng: &mut Rng) -> (f64, f64, f64) {
        if let Some(last) = self.last_angle {
            let phi = last.to_radians();
            let sideways = (20.0 + rng.f64() * 280.0) * rng.sign();
            let forward = rng.f64() * 100.0;
            self.x += math::cos(phi) * sideways - math::sin(phi) * forward;
            self.z += math::sin(phi) * sideways + math::cos(phi) * forward;
        }
        let (px, pz) = (round_to(self.x, 0.01), round_to(self.z, 0.01));
        let angle = angle_to(&closest(&self.strongholds, px, pz), px, pz);
        self.last_angle = Some(angle);
        (px, pz, angle)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Outcome {
    certainty: f64,
    hit: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Stats {
    hit_rate: f64,
    mean_certainty: f64,
    brier: f64,
    ece: f64,
}

fn stats(samples: &[Outcome]) -> Stats {
    let n = samples.len() as f64;
    let mut count = [0usize; BUCKETS];
    let mut certainty_sum = [0.0; BUCKETS];
    let mut hits = [0usize; BUCKETS];
    let mut s = Stats::default();
    for sample in samples {
        let b = ((sample.certainty * BUCKETS as f64) as usize).min(BUCKETS - 1);
        count[b] += 1;
        certainty_sum[b] += sample.certainty;
        hits[b] += usize::from(sample.hit);
        s.hit_rate += f64::from(u8::from(sample.hit));
        s.mean_certainty += sample.certainty;
        let e = sample.certainty - f64::from(u8::from(sample.hit));
        s.brier += e * e;
    }
    for b in 0..BUCKETS {
        if count[b] > 0 {
            let mean = certainty_sum[b] / count[b] as f64;
            let rate = hits[b] as f64 / count[b] as f64;
            s.ece += count[b] as f64 / n * (mean - rate).abs();
        }
    }
    s.hit_rate /= n;
    s.mean_certainty /= n;
    s.brier /= n;
    s
}

fn parallel<T: Send + Clone + Default>(iterations: usize, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let available = std::thread::available_parallelism().map_or(4, |n| n.get());
    let threads = std::env::var("SIM_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(available);
    let per = iterations.div_ceil(threads).max(1);
    let mut out = vec![T::default(); iterations];
    std::thread::scope(|s| {
        for (t, slice) in out.chunks_mut(per).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (j, slot) in slice.iter_mut().enumerate() {
                    *slot = f((t * per + j) as u64);
                }
            });
        }
    });
    out
}

fn iterations(default: usize) -> usize {
    std::env::var("SIM_N").ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn evaluate(best: Option<Chunk>, strongholds: &[Chunk]) -> Outcome {
    match best {
        Some(best) => Outcome { certainty: best.weight, hit: strongholds.iter().any(|s| s.same_chunk(&best)) },
        None => Outcome::default(),
    }
}

// ---- Ideas 1 and 5: exact quantisation likelihood ----

/// Angle error density of one measurement in the research posterior.
#[derive(Debug, Clone, Copy)]
enum Likelihood {
    /// N(0, sigma²).
    Gaussian { sigma: f64 },
    /// N(0, sigma_h²) convolved with the uniform rounding error of a display with the given step.
    Rounded { sigma_h: f64, step: f64 },
}

impl Likelihood {
    fn total_sigma(self) -> f64 {
        match self {
            Likelihood::Gaussian { sigma } => sigma,
            Likelihood::Rounded { sigma_h, step } => (sigma_h * sigma_h + step * step / 12.0).sqrt(),
        }
    }

    fn ln_density(self, delta: f64, position_variance: f64) -> f64 {
        match self {
            Likelihood::Gaussian { sigma } => {
                let v = sigma * sigma + position_variance;
                -delta * delta / (2.0 * v) - 0.5 * math::ln(2.0 * PI * v)
            }
            Likelihood::Rounded { sigma_h, step } => {
                let s = (sigma_h * sigma_h + position_variance).sqrt() * std::f64::consts::SQRT_2;
                let lo = (delta - step / 2.0) / s;
                let hi = (delta + step / 2.0) / s;
                math::ln(0.5 * (libm::erfc(lo) - libm::erfc(hi)) / step)
            }
        }
    }
}

struct Observation {
    x: f64,
    z: f64,
    angle: f64,
    likelihood: Likelihood,
}

/// The robust posterior without the closest-stronghold condition, with a pluggable error density.
fn research_posterior(observations: &[Observation]) -> Option<Chunk> {
    let robust = RobustSettings::default();
    let divine = DivineContext::new(None);
    let first = &observations[0];
    let max_dist = max_distance(first.x, first.z) / 16.0;
    let mut seen = std::collections::HashSet::new();
    let mut chunks = Vec::new();
    for o in observations {
        let sigma = o.likelihood.total_sigma();
        let throw = EnderEyeThrow::new(o.x, o.z, o.angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal);
        let prior = RayApproximatedPrior::new(&throw, f64::min(1.0, 30.0 * sigma) / 180.0 * PI, &divine, VERSION);
        for chunk in prior.into_chunks() {
            let dx = f64::from(chunk.x) - first.x / 16.0;
            let dz = f64::from(chunk.z) - first.z / 16.0;
            if chunk.weight > 0.0 && dx * dx + dz * dz <= max_dist * max_dist && seen.insert((chunk.x, chunk.z)) {
                chunks.push(chunk);
            }
        }
    }
    let coord = f64::from(VERSION.stronghold_chunk_coord());
    let eps = robust.outlier_probability;
    let mut log_weights: Vec<f64> = chunks.iter().map(|c| math::ln(c.weight)).collect();
    for o in observations {
        let sigma = o.likelihood.total_sigma();
        let wide = f64::max(robust.broad.sigma_multiple * sigma, robust.broad.min_degrees);
        for (chunk, lw) in chunks.iter().zip(&mut log_weights) {
            let dx = f64::from(chunk.x) * 16.0 + coord - o.x;
            let dz = f64::from(chunk.z) * 16.0 + coord - o.z;
            let gamma = -180.0 / PI * math::atan2(dx, dz);
            let delta = ((gamma - o.angle) % 360.0).abs();
            let delta = f64::min(delta, 360.0 - delta);
            let lateral = 0.005 * 2f64.sqrt() * 180.0 / PI;
            let position_variance = lateral * lateral / (dx * dx + dz * dz) / 6.0;
            let good = math::exp(o.likelihood.ln_density(delta, position_variance));
            let wide_density = math::exp(-delta * delta / (2.0 * wide * wide)) / (2.0 * PI * wide * wide).sqrt();
            let broad = robust.broad.gaussian_weight * wide_density + (1.0 - robust.broad.gaussian_weight) / 360.0;
            *lw += math::ln((1.0 - eps) * good + eps * broad);
        }
    }
    let max = log_weights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if !max.is_finite() {
        return None;
    }
    let weights: Vec<f64> = log_weights.iter().map(|lw| math::exp(lw - max)).collect();
    let sum: f64 = weights.iter().sum();
    let best = (0..chunks.len()).max_by(|&a, &b| weights[a].total_cmp(&weights[b]))?;
    Some(Chunk::with_weight(chunks[best].x, chunks[best].z, weights[best] / sum))
}

fn quantisation_row(step: f64, sigma_h: f64, eyes: usize, exact: bool, n: usize) -> Stats {
    let matched = (sigma_h * sigma_h + step * step / 12.0).sqrt();
    let likelihood =
        if exact { Likelihood::Rounded { sigma_h, step } } else { Likelihood::Gaussian { sigma: matched } };
    let samples = parallel(n, |i| {
        let mut rng = Rng::new(0xA11CE + 7919 * i);
        let mut walk = Walk::new(&mut rng);
        let observations: Vec<Observation> = (0..eyes)
            .map(|_| {
                let (x, z, truth) = walk.next(&mut rng);
                Observation { x, z, angle: round_to(truth + rng.gaussian() * sigma_h, step), likelihood }
            })
            .collect();
        evaluate(research_posterior(&observations), &walk.strongholds)
    });
    stats(&samples)
}

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn exact_quantisation_likelihood() {
    let n = iterations(3000);
    println!("\n### Exact rounding likelihood against a Gaussian of the same variance (n={n} per row)\n");
    println!("| display step | sigma_h | eyes | likelihood | hit | mean cert | Brier | ECE |");
    println!("|---|---|---|---|---|---|---|---|");
    let cases = [(0.01, 0.002), (0.01, 0.004), (0.01, 0.007), (0.01, 0.03), (0.1, 0.01), (0.1, 0.03), (0.1, 0.1)];
    for (step, sigma_h) in cases {
        for eyes in 1..=3 {
            for (name, exact) in [("gaussian", false), ("exact", true)] {
                let s = quantisation_row(step, sigma_h, eyes, exact, n);
                println!(
                    "| {step} | {sigma_h} | {eyes} | {name} | {:.3} | {:.3} | {:.4} | {:.4} |",
                    s.hit_rate, s.mean_certainty, s.brier, s.ece
                );
            }
        }
    }
}

#[test]
fn rounded_likelihood_is_a_normalised_density() {
    for (sigma_h, step) in [(0.002, 0.01), (0.03, 0.1), (0.1, 0.1)] {
        let likelihood = Likelihood::Rounded { sigma_h, step };
        let h = sigma_h / 50.0;
        let span = step + 10.0 * sigma_h;
        let steps = (2.0 * span / h) as i64;
        let integral: f64 =
            (0..steps).map(|i| math::exp(likelihood.ln_density(-span + (i as f64 + 0.5) * h, 0.0)) * h).sum();
        assert!((integral - 1.0).abs() < 1e-6, "{integral}");
    }
}

// ---- Idea 2: a sigma per throw ----

fn calculator(std: StandardDeviationSettings, model: StrongholdModel) -> Calculator {
    Calculator::new(CalculatorSettings::new(true, VERSION).with_stronghold_model(model), std)
}

fn uniform_std(sigma: f64) -> StandardDeviationSettings {
    StandardDeviationSettings { std: sigma, alt_std: sigma, manual_std: sigma, boat_std: sigma, zoomed_std: None }
}

fn robust() -> StrongholdModel {
    StrongholdModel::Robust(RobustSettings::default())
}

fn triangulate(calc: &Calculator, throws: &[EnderEyeThrow], strongholds: &[Chunk]) -> Outcome {
    let result = calc.triangulate(throws, &DivineContext::new(None));
    evaluate(result.filter(|r| r.success()).map(|r| r.best_prediction().chunk), strongholds)
}

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn per_throw_sigma_in_mixed_sessions() {
    use oxeye_core::endereye::DetectedGameView;
    use oxeye_core::model::input::EnderEyeThrowFactory;
    use oxeye_core::preferences::Preferences;

    let n = iterations(2000);
    let (quick, careful) = (0.1, 0.007);
    println!("\n### Mixed sessions: quick throws (sigma {quick}) and zoomed throws (sigma {careful}), n={n} per row\n");
    println!("| session | sigma used | hit | mean cert | Brier | ECE |");
    println!("|---|---|---|---|---|---|");
    let sessions: [(&str, &[bool]); 6] = [
        ("quick, zoomed", &[false, true]),
        ("zoomed, quick", &[true, false]),
        ("quick, quick, zoomed", &[false, false, true]),
        ("zoomed, quick, zoomed", &[true, false, true]),
        ("quick, quick (clean)", &[false, false]),
        ("zoomed, zoomed (clean)", &[true, true]),
    ];
    let alt = StandardDeviationSettings {
        std: quick,
        alt_std: careful,
        manual_std: quick,
        boat_std: quick,
        zoomed_std: None,
    };
    let by_view = StandardDeviationSettings { zoomed_std: Some(careful), ..uniform_std(quick) };
    // The shipped classification: a tall window (16384 px) on a 1080p display is zoomed, a 1080 px window is not.
    let preferences = Preferences { sigma_by_view: true, ..Preferences::default() };
    let display = Some(1080.0);
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        AltHotkey,
        ByView,
        Uniform,
    }
    let settings = [
        ("per throw: sigma_by_view", by_view, Kind::ByView),
        ("per throw: alt sigma", alt, Kind::AltHotkey),
        ("all quick", uniform_std(quick), Kind::Uniform),
        ("all zoomed", uniform_std(careful), Kind::Uniform),
    ];
    for (name, session) in sessions {
        for (setting, std, kind) in settings {
            let calc = calculator(std, robust());
            let samples = parallel(n, |i| {
                let mut rng = Rng::new(0xB0B + 104729 * i);
                let mut walk = Walk::new(&mut rng);
                let throws: Vec<EnderEyeThrow> = session
                    .iter()
                    .map(|&zoomed| {
                        let (x, z, truth) = walk.next(&mut rng);
                        let sigma = if zoomed { careful } else { quick };
                        let angle = round_to(truth + rng.gaussian() * sigma, 0.01);
                        let throw_type = if kind == Kind::AltHotkey && zoomed {
                            EnderEyeThrowType::NormalWithAltStd
                        } else {
                            EnderEyeThrowType::Normal
                        };
                        let throw = EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, throw_type);
                        if kind != Kind::ByView {
                            return throw;
                        }
                        let height = if zoomed { 16384.0 } else { 1080.0 };
                        let throw =
                            throw.with_detected_view(DetectedGameView { height: Some(height), fov: Some(30.0) });
                        throw.with_zoomed(EnderEyeThrowFactory::uses_zoomed_sigma(&preferences, &throw, display))
                    })
                    .collect();
                triangulate(&calc, &throws, &walk.strongholds)
            });
            let s = stats(&samples);
            println!(
                "| {name} | {setting} | {:.3} | {:.3} | {:.4} | {:.4} |",
                s.hit_rate, s.mean_certainty, s.brier, s.ece
            );
        }
    }
}

// ---- Idea 3: learning sigma from the player's own throws ----

#[derive(Debug, Clone, Default)]
struct RunResiduals {
    resolved: bool,
    /// Angle errors against the prediction, with whether the model flagged the throw.
    residuals: Vec<(f64, bool)>,
    outcome: Outcome,
}

fn simulate_run(seed: u64, sigma_true: f64, sigma_set: f64, botch_rate: f64) -> RunResiduals {
    let mut rng = Rng::new(seed);
    let mut walk = Walk::new(&mut rng);
    let throws: Vec<EnderEyeThrow> = (0..3)
        .map(|_| {
            let (x, z, truth) = walk.next(&mut rng);
            let mut angle = truth + rng.gaussian() * sigma_true;
            if rng.f64() < botch_rate {
                angle += rng.sign() * 0.1 * math::exp(rng.f64() * math::ln(20.0));
            }
            EnderEyeThrow::new(x, z, round_to(angle, 0.01), -31.6, 0.0, 0, EnderEyeThrowType::Normal)
        })
        .collect();
    let calc = calculator(uniform_std(sigma_set), robust());
    let Some(result) = calc.triangulate(&throws, &DivineContext::new(None)) else { return RunResiduals::default() };
    if !result.success() {
        return RunResiduals::default();
    }
    let best = *result.best_prediction();
    let outcome = evaluate(Some(best.chunk), &walk.strongholds);
    let suspected = result.suspected_throws();
    let residuals = throws.iter().enumerate().map(|(i, t)| (best.angle_error(t), suspected.contains(&i))).collect();
    RunResiduals { resolved: best.chunk.weight >= 0.95, residuals, outcome }
}

fn rms(values: &[f64]) -> f64 {
    (values.iter().map(|v| v * v).sum::<f64>() / values.len().max(1) as f64).sqrt()
}

/// 1.4826 times the median absolute value: the Gaussian-consistent robust scale about zero.
fn mad_scale(values: &[f64]) -> f64 {
    let mut abs: Vec<f64> = values.iter().map(|v| v.abs()).collect();
    abs.sort_by(f64::total_cmp);
    if abs.is_empty() {
        return 0.0;
    }
    1.4826 * abs[abs.len() / 2]
}

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn online_sigma_learning() {
    let n = iterations(1500);
    println!(
        "\n### Sigma estimated from the residuals of resolved runs (3 eyes, 5% botched throws, n={n} runs per row)\n"
    );
    println!(
        "| true sigma | setting | resolved | ECE at setting | RMS unflagged / true | MAD all / true | ECE at MAD estimate |"
    );
    println!("|---|---|---|---|---|---|---|");
    for sigma_true in [0.007, 0.03] {
        for factor in [0.5, 0.7, 1.0, 1.5, 2.0] {
            let sigma_set = sigma_true * factor;
            let runs = parallel(n, |i| simulate_run(0xC0FFEE + 15485863 * i, sigma_true, sigma_set, 0.05));
            let resolved: Vec<&RunResiduals> = runs.iter().filter(|r| r.resolved).collect();
            let unflagged: Vec<f64> =
                resolved.iter().flat_map(|r| r.residuals.iter().filter(|(_, f)| !f).map(|(e, _)| *e)).collect();
            let all: Vec<f64> = resolved.iter().flat_map(|r| r.residuals.iter().map(|(e, _)| *e)).collect();
            let estimate = mad_scale(&all);
            let before = stats(&runs.iter().map(|r| r.outcome).collect::<Vec<_>>());
            let after_runs = parallel(n, |i| simulate_run(0xDEC0DE + 32452843 * i, sigma_true, estimate, 0.05));
            let after = stats(&after_runs.iter().map(|r| r.outcome).collect::<Vec<_>>());
            println!(
                "| {sigma_true} | {sigma_set:.4} | {:.2} | {:.4} | {:.2} | {:.2} | {:.4} |",
                resolved.len() as f64 / n as f64,
                before.ece,
                rms(&unflagged) / sigma_true,
                estimate / sigma_true,
                after.ece
            );
        }
    }
}

// ---- Idea 4: the radial prior against generated worlds ----

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn radial_prior_against_generated_worlds() {
    let worlds = iterations(200_000);
    let per_thread = parallel(16, |t| {
        let mut rng = Rng::new(0xFACADE + 7 * t);
        let mut histogram = vec![0u32; 1700];
        for _ in 0..worlds / 16 {
            for s in generate_strongholds(&mut rng) {
                let r = f64::from(s.x * s.x + s.z * s.z).sqrt().round() as usize;
                histogram[r] += 1;
            }
        }
        histogram
    });
    let total = (worlds / 16 * 16) as f64;
    println!("\n### Strongholds per chunk radius: model against {total} generated worlds\n");
    println!("| ring | simulated | model | model / simulated | worst 8-chunk band ratio |");
    println!("|---|---|---|---|---|");
    for ring in 0..8 {
        let centre = 32.0 * (4.0 + 6.0 * ring as f64);
        let (lo, hi) = ((centre - 52.0) as usize, (centre + 52.0) as usize);
        let simulated = |a: usize, b: usize| (a..b).map(|r| per_thread.iter().map(|h| h[r]).sum::<u32>()).sum::<u32>();
        // Expected strongholds at integer chunk radius r: density times the area of the annulus [r - 1/2, r + 1/2]
        let model = |a: usize, b: usize| {
            (a..b).map(|r| approximated_density::density(r as f64, 0.0) * 2.0 * PI * r as f64).sum::<f64>() * total
        };
        let mut worst: f64 = 1.0;
        for band in (lo..hi).step_by(8) {
            let sim = f64::from(simulated(band, band + 8));
            if sim > 2000.0 {
                let ratio = model(band, band + 8) / sim;
                if (ratio - 1.0).abs() > (worst - 1.0).abs() {
                    worst = ratio;
                }
            }
        }
        let sim = f64::from(simulated(lo, hi));
        println!(
            "| {} | {:.4} | {:.4} | {:.4} | {:.3} |",
            ring + 1,
            sim / total,
            model(lo, hi) / total,
            model(lo, hi) / sim,
            worst
        );
    }
}

// ---- Idea 7: offset throws ----

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn offset_throw_error_budget() {
    let n = iterations(200_000);
    println!("\n### Offset throws: error of the recovered throw angle (n={n} per row)\n");
    println!("The eye hovers `r` blocks from the throw point; the player measures it from `s` blocks to the side.\n");
    println!("| s (blocks) | sd of r (blocks) | measuring sigma (deg) | recovered angle sd (deg) | ratio to measuring sigma |");
    println!("|---|---|---|---|---|");
    for sideways in [0.5, 2.0, 5.0] {
        for radius_sd in [0.0, 0.02, 0.1, 0.5] {
            for sigma in [0.007, 0.03] {
                let mut rng = Rng::new(0x0FF5E7);
                let mut sum2 = 0.0;
                for _ in 0..n {
                    let r_true = 12.0 + rng.gaussian() * radius_sd;
                    // Both F3+C positions are rounded to 0.01 blocks
                    let (ox, oz) = ((rng.f64() - 0.5) * 0.01, (rng.f64() - 0.5) * 0.01);
                    let (mx, mz) = (sideways + (rng.f64() - 0.5) * 0.01, (rng.f64() - 0.5) * 0.01);
                    // The eye is straight ahead (+z) of the true throw point
                    let (ex, ez) = (ox, oz + r_true);
                    let measured = math::atan2(ex - mx, ez - mz) + (rng.gaussian() * sigma).to_radians();
                    // Intersect the measured ray from the recorded position (s, 0) with the assumed circle of 12 blocks
                    let (dx, dz) = (math::sin(measured), math::cos(measured));
                    let b = sideways * dx;
                    let t = -b + (b * b - sideways * sideways + 144.0).sqrt();
                    let recovered = math::atan2(sideways + t * dx, t * dz);
                    sum2 += recovered * recovered;
                }
                let sd = (sum2 / n as f64).sqrt().to_degrees();
                println!("| {sideways} | {radius_sd} | {sigma} | {sd:.4} | {:.1} |", sd / sigma);
            }
        }
    }
}

// ---- Idea 4: the closest-stronghold integral, the low-weight average and the prior sampling ----

#[derive(Debug, Clone, Copy, Default)]
struct ApproximationError {
    top_differs: bool,
    difference: f64,
    hit: bool,
    certainty: f64,
}

#[test]
#[ignore = "research table; run with --ignored --nocapture"]
fn approximation_errors() {
    let n = iterations(600);
    let reference = Approximations { integral_steps: 40, probability_threshold: -1.0, prior_samples: 6 };
    let default = Approximations::default();
    let variants = [
        ("as shipped (K=7, average below 0.001, 2x2)", default),
        ("K=40 only", Approximations { integral_steps: 40, ..default }),
        ("no low-weight average only", Approximations { probability_threshold: -1.0, ..default }),
        ("6x6 prior samples only", Approximations { prior_samples: 6, ..default }),
        ("reference (all three)", reference),
    ];
    println!("\n### Top certainty against the reference (K=40, no average, 6x6 samples), n={n} per row\n");
    println!("| sigma | eyes | variant | mean abs diff | max abs diff | top chunk differs | hit | ECE |");
    println!("|---|---|---|---|---|---|---|---|");
    for sigma in [0.01, 0.1] {
        for eyes in 1..=3 {
            for (name, variant) in variants {
                let rows = parallel(n, |i| {
                    let mut rng = Rng::new(0xABBA + 49979687 * i);
                    let mut walk = Walk::new(&mut rng);
                    let throws: Vec<EnderEyeThrow> = (0..eyes)
                        .map(|_| {
                            let (x, z, truth) = walk.next(&mut rng);
                            let angle = round_to(truth + rng.gaussian() * sigma, 0.01);
                            EnderEyeThrow::new(x, z, angle, -31.6, 0.0, 0, EnderEyeThrowType::Normal)
                        })
                        .collect();
                    let posterior = |a: &Approximations| {
                        Posterior::new_robust_with(
                            &throws,
                            &DivineContext::new(None),
                            &uniform_std(sigma),
                            true,
                            VERSION,
                            &RobustSettings::default(),
                            a,
                        )
                        .most_probable_chunk()
                    };
                    let (best, exact) = (posterior(&variant), posterior(&reference));
                    ApproximationError {
                        top_differs: !best.same_chunk(&exact),
                        difference: (best.weight - exact.weight).abs(),
                        hit: walk.strongholds.iter().any(|s| s.same_chunk(&best)),
                        certainty: best.weight,
                    }
                });
                let mean = rows.iter().map(|r| r.difference).sum::<f64>() / n as f64;
                let max = rows.iter().map(|r| r.difference).fold(0.0, f64::max);
                let differs = rows.iter().filter(|r| r.top_differs).count();
                let outcomes: Vec<Outcome> =
                    rows.iter().map(|r| Outcome { certainty: r.certainty, hit: r.hit }).collect();
                let s = stats(&outcomes);
                println!(
                    "| {sigma} | {eyes} | {name} | {mean:.5} | {max:.4} | {differs} | {:.3} | {:.4} |",
                    s.hit_rate, s.ece
                );
            }
        }
    }
}
