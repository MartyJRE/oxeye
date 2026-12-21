use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/oxeye.ico");
    embed_build_commit();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/oxeye.ico");
        res.set("ProductName", "oxeye");
        res.set("FileDescription", "oxeye");
        res.compile().expect("failed to embed the Windows icon");
    }
}

/// `OXEYE_BUILD_COMMIT` for the run-mode badge: set by CI, else the checkout's short commit, else "dev".
fn embed_build_commit() {
    println!("cargo:rerun-if-env-changed=OXEYE_BUILD_COMMIT");
    let from_env = std::env::var("OXEYE_BUILD_COMMIT").ok().filter(|c| !c.trim().is_empty());
    let commit = from_env.or_else(git_short_commit).unwrap_or_else(|| "dev".to_owned());
    println!("cargo:rustc-env=OXEYE_BUILD_COMMIT={}", commit.trim());
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    (output.status.success() && !text.trim().is_empty()).then(|| text.trim().to_owned())
}

fn git_short_commit() -> Option<String> {
    let commit = git(&["rev-parse", "--short", "HEAD"])?;
    // Rebuild when HEAD moves: a checkout changes HEAD, a commit changes the branch's ref.
    for path in ["HEAD", "packed-refs"] {
        if let Some(file) = git(&["rev-parse", "--git-path", path]) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        if let Some(file) = git(&["rev-parse", "--git-path", &branch]) {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    Some(commit)
}
