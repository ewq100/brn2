//! Identify development builds without requiring Git to build or run BRN.
use std::{path::Path, process::Command};

const INPUTS: [&str; 4] = ["build.rs", "Cargo.toml", "Cargo.lock", "src"];

fn git(args: &[&str]) -> Option<String> {
    let result = Command::new("git")
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}

fn revision() -> Option<String> {
    // A source archive in someone else's checkout has no revision of its own.
    if !Path::new(".git").exists() {
        return None;
    }
    // A commit can change the label even if none of the source files changed.
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    for name in std::iter::once("HEAD").chain(branch.as_deref()) {
        let file = git(&["rev-parse", "--git-path", name])?;
        if Path::new(&file).exists() {
            println!("cargo:rerun-if-changed={file}");
        }
    }
    let mut id = git(&["rev-parse", "--short=12", "--verify", "HEAD"])?;
    let mut args = vec!["status", "--porcelain", "--"];
    args.extend(INPUTS);
    if !git(&args)?.is_empty() {
        id.push_str("-modified");
    }
    Some(id)
}

fn main() {
    for path in INPUTS {
        println!("cargo:rerun-if-changed={path}");
    }
    let id = revision().unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=BRN_BUILD_REVISION={id}");
}
