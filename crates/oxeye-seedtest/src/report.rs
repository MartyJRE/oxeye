//! Metrics, the Markdown report and the per-calculation CSV.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use oxeye_core::divine::DivineContext;
use oxeye_core::statistics::Prior;
use oxeye_core::stronghold::Ring;

use crate::cubiomes::{GameVersion, Stronghold};
use crate::harness::{Evaluation, Results, Tool};
use crate::oxeye::Answer;
use crate::scenario::{Arm, Kind, Scenario, Start};

const BINS: usize = 10;
pub const STOP_CERTAINTY: f64 = 0.95;
const MAX_PARITY_EXAMPLES: usize = 15;

/// One answer scored against the scenario's ground truth.
#[derive(Debug, Clone, Copy)]
pub struct Score {
    pub hit: bool,
    pub hit_any: bool,
    pub certainty: f64,
    pub failed: bool,
    /// Blocks between the predicted (4, 4) block and the real staircase; `None` for failures.
    pub distance: Option<f64>,
    /// Some of the eyes flew to a different stronghold than the first one.
    pub retargeted: bool,
}

pub fn score(answer: Answer, scenario: &Scenario, eyes: usize, strongholds: &[Stronghold]) -> Score {
    let target = scenario.target;
    Score {
        hit: answer.success && answer.chunk == target.chunk,
        hit_any: answer.success && strongholds.iter().any(|s| s.chunk == answer.chunk),
        certainty: answer.certainty,
        failed: !answer.success,
        distance: answer.success.then(|| {
            f64::from(answer.chunk.0 * 16 + 4 - target.staircase.0)
                .hypot(f64::from(answer.chunk.1 * 16 + 4 - target.staircase.1))
        }),
        retargeted: scenario.target_changed(eyes),
    }
}

#[derive(Debug, Clone, Default)]
pub struct Acc {
    pub n: usize,
    hits: usize,
    hits_any: usize,
    retargeted: usize,
    fails: usize,
    certainty: f64,
    brier: f64,
    bins: [(usize, f64, usize); BINS],
    distances: Vec<f64>,
}

impl Acc {
    pub fn add(&mut self, s: Score) {
        self.n += 1;
        self.hits += usize::from(s.hit);
        self.hits_any += usize::from(s.hit_any);
        self.retargeted += usize::from(s.retargeted);
        self.fails += usize::from(s.failed);
        self.certainty += s.certainty;
        let y = if s.hit { 1.0 } else { 0.0 };
        self.brier += (s.certainty - y).powi(2);
        let bin = ((s.certainty * BINS as f64) as usize).min(BINS - 1);
        self.bins[bin].0 += 1;
        self.bins[bin].1 += s.certainty;
        self.bins[bin].2 += usize::from(s.hit);
        if let Some(d) = s.distance {
            self.distances.push(d);
        }
    }

    fn ratio(&self, k: usize) -> f64 {
        if self.n == 0 {
            f64::NAN
        } else {
            k as f64 / self.n as f64
        }
    }

    pub fn hit_rate(&self) -> f64 {
        self.ratio(self.hits)
    }

    pub fn hit_any_rate(&self) -> f64 {
        self.ratio(self.hits_any)
    }

    pub fn retarget_rate(&self) -> f64 {
        self.ratio(self.retargeted)
    }

    pub fn fail_rate(&self) -> f64 {
        self.ratio(self.fails)
    }

    pub fn mean_certainty(&self) -> f64 {
        self.certainty / self.n.max(1) as f64
    }

    pub fn brier(&self) -> f64 {
        self.brier / self.n.max(1) as f64
    }

    /// Expected calibration error over ten equal-width certainty bins.
    pub fn ece(&self) -> f64 {
        self.bins.iter().map(|&(n, c, h)| if n == 0 { 0.0 } else { (c - h as f64).abs() }).sum::<f64>()
            / self.n.max(1) as f64
    }

    fn distance_quantile(&mut self, q: f64) -> f64 {
        if self.distances.is_empty() {
            return f64::NAN;
        }
        self.distances.sort_by(f64::total_cmp);
        self.distances[((self.distances.len() - 1) as f64 * q).round() as usize]
    }
}

fn pct(v: f64) -> String {
    if v.is_nan() {
        "–".into()
    } else {
        format!("{:.1}%", v * 100.0)
    }
}

fn num(v: f64, decimals: usize) -> String {
    if v.is_nan() {
        "–".into()
    } else {
        format!("{v:.decimals$}")
    }
}

fn tools(results: &Results) -> Vec<Tool> {
    Tool::ALL.into_iter().filter(|&t| t != Tool::Java || results.java_ran).collect()
}

struct Indexed<'a> {
    results: &'a Results,
    /// World index per scenario, to avoid searching.
    world_of: Vec<usize>,
}

impl<'a> Indexed<'a> {
    fn new(results: &'a Results) -> Self {
        let mut map = BTreeMap::new();
        for (i, w) in results.worlds.iter().enumerate() {
            map.insert((w.version, w.seed), i);
        }
        let world_of = results.scenarios.iter().map(|s| map[&(s.key.version, s.key.seed)]).collect();
        Self { results, world_of }
    }

    fn score(&self, e: &Evaluation, tool: Tool) -> Option<Score> {
        let s = &self.results.scenarios[e.scenario];
        let world = &self.results.worlds[self.world_of[e.scenario]];
        e.answer(tool).map(|a| score(a, s, e.eyes, world.strongholds(s.key.arm)))
    }

    fn scenario(&self, e: &Evaluation) -> &'a Scenario {
        &self.results.scenarios[e.scenario]
    }
}

fn group<K: Ord>(idx: &Indexed, tool: Tool, key: impl Fn(&Evaluation, &Scenario) -> Option<K>) -> BTreeMap<K, Acc> {
    let mut map: BTreeMap<K, Acc> = BTreeMap::new();
    for e in &idx.results.evaluations {
        let s = idx.scenario(e);
        if let (Some(k), Some(score)) = (key(e, s), idx.score(e, tool)) {
            map.entry(k).or_default().add(score);
        }
    }
    map
}

fn sigma_key(sigma: f64) -> u64 {
    (sigma * 1e6).round() as u64
}

pub fn markdown(results: &Results, title: &str) -> String {
    let idx = Indexed::new(results);
    let c = &results.config;
    let tools = tools(results);
    let mut md = String::new();
    let t = &results.timings;
    let _ = writeln!(md, "# {title}\n");
    let _ = writeln!(
        md,
        "Generated by `cargo run --release -p oxeye-seedtest`. {} seeds × versions {} × starts {} × σ {:?} × scenario kinds \
         {}. Ground truth: cubiomes {} (vendored). oxeye: both stronghold models, default preferences except σ and \
         version.{}\n",
        c.seeds,
        c.versions.iter().map(|v| format!("{} (`{}`)", v.label, v.cubiomes)).collect::<Vec<_>>().join(", "),
        c.starts.iter().map(|s| s.name()).collect::<Vec<_>>().join("/"),
        c.sigmas,
        c.kinds.iter().map(|k| k.name()).collect::<Vec<_>>().join("/"),
        include_str!("../vendor/cubiomes/COMMIT").trim().get(..12).unwrap_or("?"),
        if results.java_ran {
            format!(" Java: Ninjabrain Bot at `{}`.", c.java.as_ref().map_or("", |j| j.reference.as_str()))
        } else {
            " Java: not run (pass `--java`).".into()
        }
    );
    let _ = writeln!(
        md,
        "Runtime: worlds {:.1} s, oxeye {:.1} s ({} calculations), Java {:.1} s ({} calculations), {} threads.\n",
        t.worlds.as_secs_f64(),
        t.oxeye.as_secs_f64(),
        t.oxeye_calculations,
        t.java.as_secs_f64(),
        t.java_calculations,
        c.threads
    );
    let _ = writeln!(
        md,
        "**Hit**: the best prediction is the chunk of the stronghold the first eye flies to. **Any**: it is the chunk of \
         some stronghold. **Cert**: mean certainty of the best prediction. **ECE**: expected calibration error of \
         certainty against hit (10 bins). **Fail**: no prediction. **Err**: blocks from the predicted (4, 4) block to \
         the real staircase, median / 90th percentile over successful calculations. **Retargeted**: some eye flew to a \
         different stronghold than the first, because the player walked closer to another one; the classic model then \
         usually fails and **any** is the fairer hit measure.\n"
    );

    if results.java_ran {
        parity_section(&mut md, &idx);
    }

    let _ = writeln!(md, "## Good eyes, real seeds\n");
    for &tool in &tools {
        let _ = writeln!(md, "### {}\n", tool.name());
        let _ = writeln!(
            md,
            "| version | σ | eyes | n | hit | any | cert | ECE | Brier | fail | err median / p90 | retargeted |"
        );
        let _ = writeln!(md, "|---|---|---|---|---|---|---|---|---|---|---|---|");
        let mut map = group(&idx, tool, |e, s| {
            (s.key.kind == Kind::Good && s.key.arm == Arm::Real && e.eyes <= 3).then_some((
                s.key.version,
                sigma_key(s.key.sigma),
                e.eyes,
            ))
        });
        for ((v, sigma, eyes), acc) in map.iter_mut() {
            let (median, p90) = (acc.distance_quantile(0.5), acc.distance_quantile(0.9));
            let _ = writeln!(
                md,
                "| {} | {} | {eyes} | {} | {} | {} | {} | {} | {} | {} | {} / {} | {} |",
                v.label,
                *sigma as f64 / 1e6,
                acc.n,
                pct(acc.hit_rate()),
                pct(acc.hit_any_rate()),
                pct(acc.mean_certainty()),
                num(acc.ece(), 3),
                num(acc.brier(), 3),
                pct(acc.fail_rate()),
                num(median, 0),
                num(p90, 0),
                pct(acc.retarget_rate()),
            );
        }
        md.push('\n');
    }

    eyes_needed_section(&mut md, &idx, &tools);
    bad_eye_section(&mut md, &idx, &tools);
    start_section(&mut md, &idx, &tools);
    biome_section(&mut md, &idx);
    md
}

fn parity_section(md: &mut String, idx: &Indexed) {
    let mut total = 0;
    let mut success_mismatch = 0;
    let mut chunk_mismatch = 0;
    let mut max_diff: f64 = 0.0;
    let mut over = [0usize; 3];
    let mut by_group: BTreeMap<(GameVersion, u64), (usize, usize)> = BTreeMap::new();
    let mut examples = Vec::new();
    for e in &idx.results.evaluations {
        let Some(java) = e.java else { continue };
        let s = idx.scenario(e);
        total += 1;
        let classic = e.classic;
        let entry = by_group.entry((s.key.version, sigma_key(s.key.sigma))).or_default();
        entry.0 += 1;
        let mismatch = if classic.success != java.success {
            success_mismatch += 1;
            true
        } else if classic.success && classic.chunk != java.chunk {
            chunk_mismatch += 1;
            true
        } else {
            false
        };
        let diff = (classic.certainty - java.certainty).abs();
        max_diff = max_diff.max(diff);
        for (k, threshold) in [1e-9, 1e-6, 1e-3].iter().enumerate() {
            over[k] += usize::from(diff > *threshold);
        }
        if mismatch {
            entry.1 += 1;
            if examples.len() < MAX_PARITY_EXAMPLES {
                examples.push((e, s));
            }
        }
    }
    let _ = writeln!(md, "## Parity: oxeye classic vs Ninjabrain Bot\n");
    let _ = writeln!(
        md,
        "{total} identical F3+C inputs. Different best chunk: **{chunk_mismatch}**; success differs: \
         **{success_mismatch}**. Certainty difference: max {max_diff:.2e}; above 1e-9 in {}, above 1e-6 in {}, above \
         1e-3 in {}.\n",
        over[0], over[1], over[2]
    );
    let _ = writeln!(md, "| version | σ | calculations | disagreements |");
    let _ = writeln!(md, "|---|---|---|---|");
    for ((v, sigma), (n, bad)) in &by_group {
        let _ = writeln!(md, "| {} | {} | {n} | {bad} |", v.label, *sigma as f64 / 1e6);
    }
    md.push('\n');
    if !examples.is_empty() {
        let _ = writeln!(md, "Disagreements (first {}):\n", examples.len());
        for (e, s) in examples {
            let j = e.java.expect("java answer");
            let _ = writeln!(
                md,
                "- seed {} {} σ {} {} eyes {}: oxeye {:?} {:.6} (success {}), Java {:?} {:.6} (success {}), target {:?}",
                s.key.seed as i64,
                s.key.version.label,
                s.key.sigma,
                s.key.kind.name(),
                e.eyes,
                e.classic.chunk,
                e.classic.certainty,
                e.classic.success,
                j.chunk,
                j.certainty,
                j.success,
                s.target.chunk
            );
            for t in &s.throws[..e.eyes] {
                let _ = writeln!(md, "  - `{t}`");
            }
        }
        md.push('\n');
    }
}

/// Sum of eyes at the stop, runs that reached the threshold, runs, hits at the stop.
type StopCounts = (usize, usize, usize, usize);

fn eyes_needed_section(md: &mut String, idx: &Indexed, tools: &[Tool]) {
    let _ =
        writeln!(md, "## Eyes needed for {:.0}% certainty (good eyes, real seeds, cap 6)\n", STOP_CERTAINTY * 100.0);
    let _ = writeln!(
        md,
        "Good eyes are added until the best prediction reaches the threshold. **Eyes**: mean over runs that reached \
         it. **Reached**: share of runs that did within 6 eyes. **Hit at stop**: the prediction at that point (or after \
         6 eyes) is the target.\n"
    );
    let mut header = "| version | σ |".to_string();
    let mut sep = "|---|---|".to_string();
    for t in tools {
        let _ = write!(header, " {0} eyes | {0} reached | {0} hit at stop |", t.name());
        sep.push_str("---|---|---|");
    }
    let _ = writeln!(md, "{header}\n{sep}");
    // (version, sigma) -> per tool (sum eyes, reached, runs, hits at stop)
    let mut map: BTreeMap<(GameVersion, u64), Vec<StopCounts>> = BTreeMap::new();
    let evaluations = &idx.results.evaluations;
    let mut i = 0;
    while i < evaluations.len() {
        let scenario = evaluations[i].scenario;
        let mut j = i;
        while j < evaluations.len() && evaluations[j].scenario == scenario {
            j += 1;
        }
        let s = &idx.results.scenarios[scenario];
        if s.key.kind == Kind::Good && s.key.arm == Arm::Real {
            let entry =
                map.entry((s.key.version, sigma_key(s.key.sigma))).or_insert_with(|| vec![(0, 0, 0, 0); tools.len()]);
            for (k, &tool) in tools.iter().enumerate() {
                let scores: Vec<(usize, Score)> =
                    evaluations[i..j].iter().filter_map(|e| idx.score(e, tool).map(|sc| (e.eyes, sc))).collect();
                if scores.is_empty() {
                    continue;
                }
                let stop = scores.iter().find(|(_, sc)| !sc.failed && sc.certainty >= STOP_CERTAINTY);
                let acc = &mut entry[k];
                acc.2 += 1;
                match stop {
                    Some((eyes, sc)) => {
                        acc.0 += eyes;
                        acc.1 += 1;
                        acc.3 += usize::from(sc.hit);
                    }
                    None => acc.3 += usize::from(scores.last().expect("non-empty").1.hit),
                }
            }
        }
        i = j;
    }
    for ((v, sigma), per_tool) in &map {
        let mut row = format!("| {} | {} |", v.label, *sigma as f64 / 1e6);
        for &(eyes, reached, runs, hits) in per_tool {
            let _ = write!(
                row,
                " {} | {} | {} |",
                num(eyes as f64 / reached as f64, 2),
                pct(reached as f64 / runs as f64),
                pct(hits as f64 / runs as f64)
            );
        }
        let _ = writeln!(md, "{row}");
    }
    md.push('\n');
}

fn bad_eye_section(md: &mut String, idx: &Indexed, tools: &[Tool]) {
    let _ = writeln!(md, "## One bad eye among the first two (real seeds)\n");
    let _ = writeln!(
        md,
        "**moved**: measured while moving, 0.1–2° off (log-uniform). **other-sh**: the eye flew to the second-nearest \
         stronghold. Cells: hit / mean certainty / fail.\n"
    );
    let mut header = "| kind | version | σ | eyes |".to_string();
    let mut sep = "|---|---|---|---|".to_string();
    for t in tools {
        let _ = write!(header, " {} |", t.name());
        sep.push_str("---|");
    }
    let _ = writeln!(md, "{header}\n{sep}");
    let maps: Vec<_> = tools
        .iter()
        .map(|&t| {
            group(idx, t, |e, s| {
                (s.key.kind != Kind::Good && s.key.arm == Arm::Real).then_some((
                    s.key.kind,
                    s.key.version,
                    sigma_key(s.key.sigma),
                    e.eyes,
                ))
            })
        })
        .collect();
    for k in maps[0].keys() {
        let mut row = format!("| {} | {} | {} | {} |", k.0.name(), k.1.label, k.2 as f64 / 1e6, k.3);
        for m in &maps {
            let a = &m[k];
            let _ = write!(row, " {} / {} / {} |", pct(a.hit_rate()), pct(a.mean_certainty()), pct(a.fail_rate()));
        }
        let _ = writeln!(md, "{row}");
    }
    md.push('\n');
}

fn start_section(md: &mut String, idx: &Indexed, tools: &[Tool]) {
    let _ = writeln!(md, "## By start position (good eyes, real seeds, all σ pooled)\n");
    let _ = writeln!(
        md,
        "Cells: hit / ECE. The last column is how often one of these eyes flew to a different stronghold than the first (Minecraft retargets when the player walks closer to another one); classic models then usually fail, and **any** is the fairer hit measure.\n"
    );
    let mut header = "| start | version | eyes |".to_string();
    let mut sep = "|---|---|---|".to_string();
    for t in tools {
        let _ = write!(header, " {} |", t.name());
        sep.push_str("---|");
    }
    let _ = writeln!(md, "{header} target changed |\n{sep}---|");
    let key = |e: &Evaluation, s: &Scenario| {
        (s.key.kind == Kind::Good && s.key.arm == Arm::Real && (e.eyes == 1 || e.eyes == 2)).then_some((
            s.key.start,
            s.key.version,
            e.eyes,
        ))
    };
    let maps: Vec<_> = tools.iter().map(|&t| group(idx, t, key)).collect();
    let mut changed: BTreeMap<(Start, GameVersion, usize), (usize, usize)> = BTreeMap::new();
    for e in &idx.results.evaluations {
        let s = idx.scenario(e);
        if let Some(k) = key(e, s) {
            let entry = changed.entry(k).or_default();
            entry.0 += 1;
            entry.1 += usize::from(s.target_changed(e.eyes));
        }
    }
    for k in maps[0].keys() {
        let mut row = format!("| {} | {} | {} |", k.0.name(), k.1.label, k.2);
        for m in &maps {
            let a = &m[k];
            let _ = write!(row, " {} / {} |", pct(a.hit_rate()), num(a.ece(), 3));
        }
        let (n, ch) = changed[k];
        let _ = writeln!(md, "{row} {} |", pct(ch as f64 / n as f64));
    }
    md.push('\n');
}

/// Exact oxeye prior along the +x axis, in chunks: the prior is (very nearly) radial, so this gives every chunk's
/// prior weight by its distance from the origin.
fn radial_prior() -> Vec<f64> {
    let radius = (Ring::get(1).outer_radius_post_snapping as i32 + 20) / 2 + 1;
    let prior = Prior::new(radius, 0, radius, &DivineContext::default());
    let mut profile = vec![0.0; 2 * radius as usize + 1];
    for c in prior.chunks() {
        if c.z == 0 && c.x >= 0 && (c.x as usize) < profile.len() {
            profile[c.x as usize] = c.weight;
        }
    }
    profile
}

fn prior_at(profile: &[f64], chunk: (i32, i32)) -> f64 {
    let r = f64::from(chunk.0).hypot(f64::from(chunk.1));
    let i = r.floor() as usize;
    if i + 1 >= profile.len() {
        return 0.0;
    }
    let f = r - i as f64;
    profile[i] * (1.0 - f) + profile[i + 1] * f
}

fn biome_section(md: &mut String, idx: &Indexed) {
    let results = idx.results;
    let _ = writeln!(md, "## Biome snapping: real seeds vs every biome valid\n");
    let _ = writeln!(
        md,
        "Both priors assume the biome check can move a stronghold anywhere within ±7 chunks of its ring position with \
         (nearly) uniform probability, i.e. that every biome is valid. The **all-valid** arm keeps each seed's real ring \
         positions but snaps them that way, so the difference between the arms is the effect of real biomes alone.\n"
    );
    let profile = radial_prior();
    let ring_peak: Vec<f64> = (0..2)
        .map(|k| {
            let r = Ring::get(k);
            (r.inner_radius_post_snapping.max(0.0) as usize
                ..=(r.outer_radius_post_snapping as usize).min(profile.len() - 1))
                .map(|i| profile[i])
                .fold(0.0, f64::max)
        })
        .collect();
    let _ = writeln!(
        md,
        "**Unmoved**: the biome check left the stronghold in its ring-position chunk (in Minecraft this is also what \
         happens when no valid biome is within 112 blocks). **Mean |offset|**: chunks per axis. **Prior-unlikely**: the \
         oxeye prior's weight at the stronghold's chunk is below 10% of the ring's peak. **Rel. prior**: mean prior \
         weight at the stronghold relative to the ring's peak. Rings 1–2, 9 strongholds per seed.\n"
    );
    let _ = writeln!(
        md,
        "| version | arm | strongholds | unmoved | mean abs offset | max abs offset | prior-unlikely | rel. prior |"
    );
    let _ = writeln!(md, "|---|---|---|---|---|---|---|---|");
    for &v in &results.config.versions {
        for arm in [Arm::Real, Arm::AllBiomesValid] {
            let (mut n, mut unmoved, mut offset_sum, mut max_offset, mut unlikely, mut rel_sum) =
                (0, 0, 0.0, 0, 0, 0.0);
            for w in results.worlds.iter().filter(|w| w.version == v) {
                for (i, s) in w.strongholds(arm).iter().enumerate() {
                    let (dx, dz) = (s.chunk.0 - s.ring_chunk.0, s.chunk.1 - s.ring_chunk.1);
                    n += 1;
                    unmoved += usize::from(dx == 0 && dz == 0);
                    offset_sum += f64::from(dx.abs() + dz.abs()) / 2.0;
                    max_offset = max_offset.max(dx.abs()).max(dz.abs());
                    let rel = prior_at(&profile, s.chunk) / ring_peak[usize::from(i >= 3)];
                    rel_sum += rel;
                    unlikely += usize::from(rel < 0.1);
                }
            }
            let _ = writeln!(
                md,
                "| {} | {} | {n} | {} | {:.2} | {max_offset} | {} | {:.3} |",
                v.label,
                arm.name(),
                pct(unmoved as f64 / n as f64),
                offset_sum / n as f64,
                pct(unlikely as f64 / n as f64),
                rel_sum / n as f64
            );
        }
    }
    md.push('\n');
    if !results.config.all_valid_arm {
        return;
    }
    let _ = writeln!(md, "Accuracy on the same paths (good eyes): hit / mean certainty / ECE.\n");
    let _ =
        writeln!(md, "| version | σ | eyes | classic, real | classic, all-valid | robust, real | robust, all-valid |");
    let _ = writeln!(md, "|---|---|---|---|---|---|---|");
    let maps: Vec<_> = [
        (Tool::Classic, Arm::Real),
        (Tool::Classic, Arm::AllBiomesValid),
        (Tool::Robust, Arm::Real),
        (Tool::Robust, Arm::AllBiomesValid),
    ]
    .iter()
    .map(|&(t, arm)| {
        group(idx, t, |e, s| {
            (s.key.kind == Kind::Good && s.key.arm == arm && e.eyes <= 2).then_some((
                s.key.version,
                sigma_key(s.key.sigma),
                e.eyes,
            ))
        })
    })
    .collect();
    for k in maps[0].keys() {
        let mut row = format!("| {} | {} | {} |", k.0.label, k.1 as f64 / 1e6, k.2);
        for m in &maps {
            let a = &m[k];
            let _ = write!(row, " {} / {} / {} |", pct(a.hit_rate()), pct(a.mean_certainty()), num(a.ece(), 3));
        }
        let _ = writeln!(md, "{row}");
    }
    md.push('\n');
}

pub fn write_csv(results: &Results, path: &Path) -> std::io::Result<()> {
    let idx = Indexed::new(results);
    let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
    writeln!(
        w,
        "seed,version,start,sigma,kind,arm,eyes,bad_index,target_changed,target_chunk_x,target_chunk_z,tool,success,\
         chunk_x,chunk_z,certainty,hit,hit_any,distance"
    )?;
    for e in &results.evaluations {
        let s = idx.scenario(e);
        for tool in Tool::ALL {
            let (Some(a), Some(sc)) = (e.answer(tool), idx.score(e, tool)) else { continue };
            writeln!(
                w,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                s.key.seed as i64,
                s.key.version.label,
                s.key.start.name(),
                s.key.sigma,
                s.key.kind.name(),
                s.key.arm.name(),
                e.eyes,
                s.bad_index.map_or(String::new(), |b| b.to_string()),
                s.target_changed(e.eyes),
                s.target.chunk.0,
                s.target.chunk.1,
                match tool {
                    Tool::Classic => "classic",
                    Tool::Robust => "robust",
                    Tool::Java => "java",
                },
                a.success,
                a.chunk.0,
                a.chunk.1,
                a.certainty,
                sc.hit,
                sc.hit_any,
                sc.distance.map_or(String::new(), |d| format!("{d:.1}")),
            )?;
        }
    }
    w.flush()
}

/// Hit rate of a tool over good-eye real-seed calculations with the given number of eyes (for tests and summaries).
pub fn hit_rate(results: &Results, tool: Tool, eyes: usize) -> f64 {
    let idx = Indexed::new(results);
    group(&idx, tool, |e, s| (s.key.kind == Kind::Good && s.key.arm == Arm::Real && e.eyes == eyes).then_some(()))
        .get(&())
        .map_or(f64::NAN, Acc::hit_rate)
}
