//! Generates worlds and scenarios, and runs every tool on them.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use oxeye_core::divine::DivineContext;

use crate::cubiomes::GameVersion;
use crate::java::{self, JavaRunner};
use crate::oxeye::{self, Answer, Model};
use crate::rng::Rng;
use crate::scenario::{self, Arm, Kind, Scenario, ScenarioKey, Start, World};

#[derive(Debug, Clone)]
pub struct JavaConfig {
    /// The git repository holding the reference commit and `tools/java-runner`.
    pub repo: PathBuf,
    /// Where the temporary checkout and compiled runner go.
    pub work: PathBuf,
    pub reference: String,
    pub keep_checkout: bool,
    pub processes: usize,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub seeds: usize,
    pub seed_base: u64,
    pub versions: Vec<GameVersion>,
    pub sigmas: Vec<f64>,
    pub starts: Vec<Start>,
    pub kinds: Vec<Kind>,
    /// Also run oxeye on the all-biomes-valid control layout.
    pub all_valid_arm: bool,
    pub threads: usize,
    pub java: Option<JavaConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seeds: 2000,
            seed_base: 0,
            versions: vec![GameVersion::parse("1.16").unwrap(), GameVersion::parse("1.21").unwrap()],
            sigmas: vec![0.005, 0.01, 0.03, 0.1],
            starts: Start::ALL.to_vec(),
            kinds: Kind::ALL.to_vec(),
            all_valid_arm: true,
            threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
            java: None,
        }
    }
}

/// Every tool's answer to one prefix of a scenario's throws.
#[derive(Debug, Clone, Copy)]
pub struct Evaluation {
    pub scenario: usize,
    pub eyes: usize,
    pub classic: Answer,
    pub robust: Answer,
    /// Only for the real arm with `--java`.
    pub java: Option<Answer>,
}

impl Evaluation {
    pub fn answer(&self, tool: Tool) -> Option<Answer> {
        match tool {
            Tool::Classic => Some(self.classic),
            Tool::Robust => Some(self.robust),
            Tool::Java => self.java,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tool {
    Classic,
    Robust,
    Java,
}

impl Tool {
    pub const ALL: [Tool; 3] = [Tool::Classic, Tool::Robust, Tool::Java];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Classic => "oxeye classic",
            Tool::Robust => "oxeye robust",
            Tool::Java => "Ninjabrain Bot (Java)",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Timings {
    pub worlds: Duration,
    pub oxeye: Duration,
    pub java: Duration,
    pub oxeye_calculations: usize,
    pub java_calculations: usize,
}

pub struct Results {
    pub config: Config,
    pub worlds: Vec<World>,
    pub scenarios: Vec<Scenario>,
    pub evaluations: Vec<Evaluation>,
    pub timings: Timings,
    pub java_ran: bool,
}

pub fn seed(base: u64, i: usize) -> u64 {
    Rng::new(base.wrapping_add(i as u64)).next_u64()
}

/// Maps in parallel, keeping order.
pub fn par_map<T: Sync, R: Send>(items: &[T], threads: usize, label: &str, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let chunk = (items.len() / (threads.max(1) * 32)).clamp(1, 256);
    let mut parts: Vec<(usize, Vec<R>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads.max(1))
            .map(|_| {
                scope.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let start = next.fetch_add(chunk, Ordering::Relaxed);
                        if start >= items.len() {
                            break;
                        }
                        let end = (start + chunk).min(items.len());
                        out.push((start, items[start..end].iter().map(&f).collect::<Vec<R>>()));
                        let d = done.fetch_add(end - start, Ordering::Relaxed) + end - start;
                        let step = (items.len() / 10).max(1);
                        if !label.is_empty() && d / step != (d - (end - start)) / step {
                            eprintln!("{label}: {d}/{}", items.len());
                        }
                    }
                    out
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("worker panicked")).collect()
    });
    parts.sort_by_key(|(start, _)| *start);
    parts.into_iter().flat_map(|(_, v)| v).collect()
}

pub fn run(config: Config) -> Result<Results, String> {
    let mut timings = Timings::default();
    let t = Instant::now();
    let jobs: Vec<(GameVersion, u64)> =
        config.versions.iter().flat_map(|&v| (0..config.seeds).map(move |i| (v, seed(config.seed_base, i)))).collect();
    let worlds: Vec<World> = par_map(&jobs, config.threads, "worlds", |&(v, s)| World::generate(v, s))
        .into_iter()
        .collect::<Option<_>>()
        .ok_or("cubiomes is not available in this build")?;
    timings.worlds = t.elapsed();

    let arms: &[Arm] = if config.all_valid_arm { &[Arm::Real, Arm::AllBiomesValid] } else { &[Arm::Real] };
    let mut keys = Vec::new();
    for (w, world) in worlds.iter().enumerate() {
        for &start in &config.starts {
            for (si, &sigma) in config.sigmas.iter().enumerate() {
                for &kind in &config.kinds {
                    for &arm in arms {
                        keys.push((
                            w,
                            si,
                            ScenarioKey { seed: world.seed, version: world.version, start, sigma, kind, arm },
                        ));
                    }
                }
            }
        }
    }
    let scenarios: Vec<Scenario> = keys.iter().map(|&(w, si, key)| scenario::generate(&worlds[w], key, si)).collect();

    let t = Instant::now();
    let indices: Vec<usize> = (0..scenarios.len()).collect();
    let evaluations: Vec<Evaluation> = par_map(&indices, config.threads, "oxeye", |&i| {
        let s = &scenarios[i];
        let divine = DivineContext::default();
        let throws = oxeye::parse_throws(&s.throws);
        let mc = s.key.version.mc();
        let [classic, robust] = Model::ALL.map(|m| oxeye::calculator(mc, s.key.sigma, m));
        s.key
            .kind
            .evaluated_eyes()
            .iter()
            .map(|&eyes| Evaluation {
                scenario: i,
                eyes,
                classic: oxeye::evaluate(&classic, &throws[..eyes], &divine),
                robust: oxeye::evaluate(&robust, &throws[..eyes], &divine),
                java: None,
            })
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    timings.oxeye = t.elapsed();
    timings.oxeye_calculations = evaluations.len() * 2;

    let mut results = Results { config, worlds, scenarios, evaluations, timings, java_ran: false };
    if let Some(java_config) = results.config.java.clone() {
        run_java(&mut results, &java_config)?;
    }
    Ok(results)
}

fn run_java(results: &mut Results, java_config: &JavaConfig) -> Result<(), String> {
    let runner =
        JavaRunner::prepare(&java_config.repo, &java_config.work, &java_config.reference, java_config.keep_checkout)?;
    let t = Instant::now();
    let selected: Vec<usize> = (0..results.evaluations.len())
        .filter(|&i| results.scenarios[results.evaluations[i].scenario].key.arm == Arm::Real)
        .collect();
    let requests: Vec<java::Request> = selected
        .iter()
        .map(|&i| {
            let e = &results.evaluations[i];
            let s = &results.scenarios[e.scenario];
            java::Request {
                id: i,
                version: java::version_name(s.key.version.mc()),
                sigma: s.key.sigma,
                throws: &s.throws[..e.eyes],
                corrections: &[],
            }
        })
        .collect();
    eprintln!("java: {} calculations in {} processes", requests.len(), java_config.processes);
    let answers = runner.answer(&requests, java_config.processes)?;
    for (&i, answer) in selected.iter().zip(answers) {
        results.evaluations[i].java = Some(answer);
    }
    results.timings.java = t.elapsed();
    results.timings.java_calculations = selected.len();
    results.java_ran = true;
    Ok(())
}
