//! Records the commit `cv` was built from, so `cv --version` and its report can say which `cv` made them (backlog
//! 0738), as `av`'s and `sv`'s build scripts do for theirs. A build with no `.git` beside it (a source archive, as
//! Homebrew builds from) is given the commit as `SV_GIT_COMMIT`, the same name `sv`'s build reads, so one setting
//! serves both. Given neither, it says `unknown` rather than guessing.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// A commit given from outside: hexadecimal, and long enough to be one. Anything else is not taken for a commit.
fn given_commit() -> Option<String> {
    let given = std::env::var("SV_GIT_COMMIT").ok()?;
    let given = given.trim();
    (given.len() >= 7 && given.len() <= 64 && given.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| given.to_ascii_lowercase())
}

/// What this build calls itself (ADR-198): `Cargo.toml`'s version, and, when that has the mark of a build made between
/// releases, the commit's first seven characters after it (`0.5.0-dev+904046d`). A release has no mark and keeps its
/// bare number. With no commit to be had the mark stands alone: none is made up.
pub fn named(version: &str, commit: &str) -> String {
    match commit.get(..7) {
        Some(short)
            if version.ends_with("-dev") && commit.chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            format!("{version}+{short}")
        }
        _ => version.to_owned(),
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=SV_GIT_COMMIT");
    // Another checkout sharing this target folder is at a commit of its own (`.cargo/config.toml`, backlog 1004).
    println!("cargo:rerun-if-env-changed=SV_CHECKOUT");
    let commit = given_commit()
        .or_else(|| git(&["rev-parse", "HEAD"]))
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=CV_GIT_COMMIT={commit}");
    println!(
        "cargo:rustc-env=CV_VERSION={}",
        named(env!("CARGO_PKG_VERSION"), &commit)
    );
    // Run again when the checkout moves: the HEAD file changes on a switch, and the branch's own file on a commit.
    if let Some(head) = git(&["rev-parse", "--git-path", "HEAD"]) {
        println!("cargo:rerun-if-changed={head}");
    }
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"])
        && let Some(path) = git(&["rev-parse", "--git-path", &branch])
    {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
