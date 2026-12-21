use std::path::PathBuf;
use std::process::ExitCode;

use oxeye_seedtest::cubiomes::{self, GameVersion};
use oxeye_seedtest::harness::{self, Config, JavaConfig};
use oxeye_seedtest::java::{self, JavaRunner};
use oxeye_seedtest::player;
use oxeye_seedtest::report;
use oxeye_seedtest::scenario::{Kind, Start};

const USAGE: &str = "\
oxeye-seedtest: oxeye vs Ninjabrain Bot on real Minecraft seeds (cubiomes ground truth)

Options:
  --seeds N            seeds per version (default 2000)
  --seed-base N        first seed index (default 0)
  --versions LIST      e.g. 1.16,1.21 (known: 1.16 1.17 1.18 1.19 1.20 1.21 1.21.4)
  --sigmas LIST        angle noise and tool sigma, degrees (default 0.005,0.01,0.03,0.1)
  --starts LIST        spawn,nether (default both)
  --kinds LIST         good,moved,other-sh (default all)
  --no-all-valid       skip the every-biome-valid control arm
  --out DIR            output directory (default target/seedtest)
  --title TEXT         report title
  --threads N          worker threads (default: all cores)
  --java               also run the original Java Ninjabrain Bot (needs git, mvn and a JDK)
  --java-ref REF       commit to check out (default the pinned java-reference commit)
  --java-processes N   JVMs to split the Java batch over (default: threads / 2)
  --player-setup       only regenerate tests/data/player_setup.json, the real EyeZoom setup, with Java's answers
  --keep-java          keep the temporary checkout in OUT/java-reference for the next run
";

fn list<T>(value: &str, parse: impl Fn(&str) -> Option<T>) -> Result<Vec<T>, String> {
    value.split(',').map(|s| parse(s).ok_or_else(|| format!("unknown value {s:?}"))).collect()
}

fn parse_args() -> Result<(Config, PathBuf, String), String> {
    let mut config = Config::default();
    let mut out = PathBuf::from("target/seedtest");
    let mut title = "oxeye vs Ninjabrain Bot on real seeds".to_string();
    let mut java = false;
    let mut java_ref = java::DEFAULT_REFERENCE.to_string();
    let mut java_processes = None;
    let mut keep_java = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--seeds" => config.seeds = value()?.parse().map_err(|e| format!("--seeds: {e}"))?,
            "--seed-base" => config.seed_base = value()?.parse().map_err(|e| format!("--seed-base: {e}"))?,
            "--versions" => config.versions = list(&value()?, GameVersion::parse)?,
            "--sigmas" => config.sigmas = list(&value()?, |s| s.trim().parse().ok())?,
            "--starts" => config.starts = list(&value()?, Start::parse)?,
            "--kinds" => config.kinds = list(&value()?, |s| Kind::ALL.into_iter().find(|k| k.name() == s.trim()))?,
            "--no-all-valid" => config.all_valid_arm = false,
            "--out" => out = PathBuf::from(value()?),
            "--title" => title = value()?,
            "--threads" => config.threads = value()?.parse().map_err(|e| format!("--threads: {e}"))?,
            "--java" => java = true,
            "--java-ref" => java_ref = value()?,
            "--java-processes" => {
                java_processes = Some(value()?.parse().map_err(|e| format!("--java-processes: {e}"))?)
            }
            "--keep-java" => keep_java = true,
            "-h" | "--help" => return Err(String::new()),
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    if java {
        let repo = std::env::current_dir().map_err(|e| e.to_string())?;
        config.java = Some(JavaConfig {
            repo,
            work: out.clone(),
            reference: java_ref,
            keep_checkout: keep_java,
            processes: java_processes.unwrap_or((config.threads / 2).max(1)),
        });
    }
    Ok((config, out, title))
}

fn write_player_setup() -> Result<(), String> {
    let repo = std::env::current_dir().map_err(|e| e.to_string())?;
    let runner = JavaRunner::prepare(&repo, &repo.join("target/seedtest"), java::DEFAULT_REFERENCE, false)?;
    let mut setup = player::generate().ok_or("cubiomes is not available in this build")?;
    player::ask_java(&mut setup, &runner)?;
    let path = repo.join("crates/oxeye-seedtest/tests/data/player_setup.json");
    std::fs::write(&path, player::to_json(&setup)).map_err(|e| format!("{}: {e}", path.display()))
}

fn main() -> ExitCode {
    if std::env::args().skip(1).eq(["--player-setup"]) {
        return match write_player_setup() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let (config, out, title) = match parse_args() {
        Ok(v) => v,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("error: {e}\n");
            }
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if !cubiomes::available() {
        eprintln!("error: this build has no cubiomes (no working C compiler was found at build time)");
        return ExitCode::FAILURE;
    }
    let results = match harness::run(config) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::create_dir_all(&out) {
        eprintln!("error: {}: {e}", out.display());
        return ExitCode::FAILURE;
    }
    let md_path = out.join("report.md");
    let csv_path = out.join("seedtest.csv");
    let written = std::fs::write(&md_path, report::markdown(&results, &title))
        .and_then(|()| report::write_csv(&results, &csv_path));
    if let Err(e) = written {
        eprintln!("error: writing results: {e}");
        return ExitCode::FAILURE;
    }
    eprintln!("wrote {} and {}", md_path.display(), csv_path.display());
    ExitCode::SUCCESS
}
