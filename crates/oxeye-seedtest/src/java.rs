//! The original Ninjabrain Bot: a temporary `git worktree` of the reference commit, built with Maven, and the
//! headless runner from `tools/java-runner` fed JSON lines.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use oxeye_core::version::McVersion;
use serde::{Deserialize, Serialize};

use crate::oxeye::Answer;

/// `java-reference` at the time the harness was written.
pub const DEFAULT_REFERENCE: &str = "96ddfdd8bc4483162e55330672a6f114c1b8152c";

pub struct JavaRunner {
    classpath: String,
    checkout: PathBuf,
    repo: PathBuf,
    keep: bool,
}

#[derive(Serialize)]
pub struct Request<'a> {
    pub id: usize,
    pub version: &'static str,
    pub sigma: f64,
    pub throws: &'a [String],
    /// Presses of the angle hotkeys after each throw, with the tall resolution adjustment.
    #[serde(skip_serializing_if = "<[i32]>::is_empty")]
    pub corrections: &'a [i32],
}

#[derive(Deserialize)]
struct Response {
    id: usize,
    success: Option<bool>,
    x: Option<i32>,
    z: Option<i32>,
    weight: Option<f64>,
    error: Option<String>,
}

pub fn version_name(version: McVersion) -> &'static str {
    match version {
        McVersion::Pre119 => "PRE_119",
        McVersion::Post119 => "POST_119",
    }
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let output = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "{cmd:?} failed:\n{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl JavaRunner {
    /// Checks out `reference` into `work/java-reference` (unless it is already there), builds it and compiles the
    /// runner against its classes.
    pub fn prepare(repo: &Path, work: &Path, reference: &str, keep: bool) -> Result<JavaRunner, String> {
        std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
        let work = work.canonicalize().map_err(|e| e.to_string())?;
        let checkout = work.join("java-reference");
        if !checkout.join("pom.xml").exists() {
            eprintln!("java: checking out {reference} into {}", checkout.display());
            run(Command::new("git")
                .current_dir(repo)
                .args(["worktree", "add", "--detach"])
                .arg(&checkout)
                .arg(reference))?;
        }
        eprintln!("java: building with Maven");
        run(Command::new(mvn()).current_dir(&checkout).args(["-q", "-DskipTests", "compile"]))?;
        let cp_file = work.join("maven-classpath.txt");
        run(Command::new(mvn())
            .current_dir(&checkout)
            .args(["-q", "dependency:build-classpath"])
            .arg(format!("-Dmdep.outputFile={}", cp_file.display())))?;
        let dependencies = std::fs::read_to_string(&cp_file).map_err(|e| e.to_string())?;
        let runner_classes = work.join("java-runner-classes");
        let mut paths = vec![checkout.join("target/classes")];
        paths.extend(std::env::split_paths(dependencies.trim()));
        let compile_cp = std::env::join_paths(&paths).map_err(|e| e.to_string())?;
        run(Command::new("javac")
            .args(["-nowarn", "-encoding", "UTF-8", "-d"])
            .arg(&runner_classes)
            .arg("-cp")
            .arg(&compile_cp)
            .arg(repo.join("tools/java-runner/SeedtestRunner.java")))?;
        paths.insert(0, runner_classes);
        let classpath = std::env::join_paths(&paths).map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        Ok(JavaRunner { classpath, checkout, repo: repo.to_path_buf(), keep })
    }

    /// Runs every request, split over `processes` JVMs that each handle their share in one batch.
    pub fn answer(&self, requests: &[Request], processes: usize) -> Result<Vec<Answer>, String> {
        let shard = requests.len().div_ceil(processes.max(1)).max(1);
        let results: Vec<Result<Vec<Answer>, String>> = std::thread::scope(|scope| {
            let handles: Vec<_> =
                requests.chunks(shard).map(|chunk| scope.spawn(move || self.run_batch(chunk))).collect();
            handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("java worker panicked".into()))).collect()
        });
        let mut answers = Vec::with_capacity(requests.len());
        for r in results {
            answers.extend(r?);
        }
        Ok(answers)
    }

    fn run_batch(&self, requests: &[Request]) -> Result<Vec<Answer>, String> {
        let mut child = Command::new("java")
            .args(["-Xss16m", "-cp", &self.classpath, "SeedtestRunner"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("java: {e}"))?;
        let mut stdin = child.stdin.take().expect("piped stdin");
        let lines: Vec<String> = requests.iter().map(|r| serde_json::to_string(r).expect("serializable")).collect();
        let writer = std::thread::spawn(move || -> std::io::Result<()> {
            let mut w = std::io::BufWriter::new(&mut stdin);
            for line in lines {
                writeln!(w, "{line}")?;
            }
            w.flush()
        });
        let stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
        let mut answers = Vec::with_capacity(requests.len());
        for (request, line) in requests.iter().zip(stdout.lines()) {
            let line = line.map_err(|e| e.to_string())?;
            let r: Response = serde_json::from_str(&line).map_err(|e| format!("bad runner output {line:?}: {e}"))?;
            if r.id != request.id {
                return Err(format!("runner answered {} for request {}", r.id, request.id));
            }
            if let Some(e) = r.error {
                return Err(e);
            }
            answers.push(match (r.success, r.x, r.z, r.weight) {
                (Some(true), Some(x), Some(z), Some(w)) => Answer { success: true, chunk: (x, z), certainty: w },
                _ => Answer::FAILED,
            });
        }
        writer.join().map_err(|_| "writer panicked".to_string())?.map_err(|e| e.to_string())?;
        let status = child.wait().map_err(|e| e.to_string())?;
        if !status.success() || answers.len() != requests.len() {
            return Err(format!(
                "java runner exited with {status} after {} of {} answers",
                answers.len(),
                requests.len()
            ));
        }
        Ok(answers)
    }
}

impl Drop for JavaRunner {
    fn drop(&mut self) {
        if !self.keep {
            let _ = Command::new("git")
                .current_dir(&self.repo)
                .args(["worktree", "remove", "--force"])
                .arg(&self.checkout)
                .output();
        }
    }
}

fn mvn() -> &'static str {
    if cfg!(windows) {
        "mvn.cmd"
    } else {
        "mvn"
    }
}
