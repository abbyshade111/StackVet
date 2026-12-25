//! `tools/session_token.py run` starts no program of the caller's choosing (the deep review of 23 December 2026).
//!
//! `git push --receive-pack=<command>` was taken, since the script looked only at the word `push`: with a remote that
//! is a folder, `git` ran the command on this computer with the App's token in its environment. These stop in
//! `plan`, before the keychain is read, so this test asks nothing of the owner's Mac. The script's own test, run by
//! `session_token.rs`, holds the rest: what the command keeps of the caller's environment, where `gh` and `git` are
//! found, and that `git` reaches a remote over HTTPS only.

#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

fn run(argv: &[&str]) -> (Option<i32>, String, bool) {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/session_token.py");
    let out = Command::new("python3")
        .arg("-I")
        .arg(script)
        .args(["run", "--"])
        .args(argv)
        .output()
        .expect("python3 runs");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.stdout.is_empty(),
    )
}

#[test]
fn an_option_that_names_a_program_for_git_to_run_is_refused() {
    for argv in [
        &["git", "push", "--receive-pack=sh -c x", "origin"][..],
        &["git", "push", "--rec=x", "origin"],
        &["git", "push", "--exec=x", "origin"],
        &["git", "fetch", "--upload-pack=x", "origin"],
        &["git", "ls-remote", "-u", "x", "origin"],
    ] {
        let (code, said, quiet) = run(argv);
        assert_eq!(code, Some(3), "{argv:?}: {said}");
        assert!(
            said.contains("program for git to run") && quiet,
            "{argv:?}: {said}"
        );
    }
}

#[test]
fn a_remote_that_is_not_origin_is_refused() {
    for argv in [
        &["git", "push", "/tmp/somewhere"][..],
        &["git", "push", "ext::sh -c x"],
        &["git", "push", "https://example.com/x.git", "main"],
        &["git", "push", "--repo=https://example.com/x.git"],
        &["git", "fetch", "upstream"],
    ] {
        let (code, said, quiet) = run(argv);
        assert_eq!(code, Some(3), "{argv:?}: {said}");
        assert!(
            (said.contains("no other remote") || said.contains("another repository")) && quiet,
            "{argv:?}: {said}"
        );
    }
}
