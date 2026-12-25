//! A commit the hook's record shows the tool made is read as the tool's only when git agrees (backlog 0906), and the
//! question that asks git runs nothing the repository names (ADR-032: a git command is tried against a planted
//! program before it is used).

use super::*;
use std::process::{Command, Stdio};

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup"
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return true;
    }
    false
}

/// A checkout with a person's commit and, on top of it, a commit whose message names no tool. Returns the folder
/// and the two commits' names, oldest first.
fn two_commits(name: &str) -> (sv_frameworks::scratch::Scratch, String, String) {
    let dir = crate::test_support::scratch(name);
    run(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("app.py"), "one\n").unwrap();
    run(&dir, &["add", "app.py"]);
    run(&dir, &["commit", "-qm", "one"]);
    let first = run(&dir, &["rev-parse", "HEAD"]);
    std::fs::write(dir.join("app.py"), "two\n").unwrap();
    run(&dir, &["commit", "-qam", "two"]);
    let second = run(&dir, &["rev-parse", "HEAD"]);
    (dir, first, second)
}

fn noted(after: &str, before: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(after.to_owned(), before.to_owned())])
}

fn tool_of(dir: &Path, hash: &str, noted: &BTreeMap<String, String>) -> Option<String> {
    let (commits, _) = since_with(dir, None, 30, noted).expect("git answers");
    commits
        .into_iter()
        .find(|c| c.hash == hash)
        .expect("the commit is read")
        .tool
}

#[test]
fn a_noted_commit_is_the_tool_s_only_when_git_says_it_was_made_on_the_one_before() {
    if no_git() {
        return;
    }
    let (dir, first, second) = two_commits("follows");
    assert_eq!(
        tool_of(&dir, &second, &noted(&second, &first)).as_deref(),
        Some(BY_RECORD)
    );
    // Not noted, noted against itself, and noted against a commit it was not made on.
    assert_eq!(tool_of(&dir, &second, &BTreeMap::new()), None);
    assert_eq!(tool_of(&dir, &second, &noted(&second, &second)), None);
    std::fs::write(dir.join("app.py"), "three\n").unwrap();
    run(&dir, &["commit", "-qam", "three"]);
    let third = run(&dir, &["rev-parse", "HEAD"]);
    assert_eq!(tool_of(&dir, &third, &noted(&third, &first)), None);
    // What a record holds is text that could be anything: only a commit's full name is handed to git.
    for before in ["main", "HEAD~1", "--output=ran", &first[..12], ""] {
        assert_eq!(
            tool_of(&dir, &third, &noted(&third, before)),
            None,
            "{before}"
        );
    }
    assert!(!dir.join("ran").exists());
    // The first commit has none before it, and a note cannot make it one made on another.
    assert_eq!(tool_of(&dir, &first, &noted(&first, &second)), None);
}

#[test]
fn asking_git_what_a_noted_commit_was_made_on_runs_nothing_the_repository_names() {
    if no_git() {
        return;
    }
    let (dir, first, second) = two_commits("planted");
    // The same commit with a signature on it, so a `git show` that checked signatures would start the program the
    // repository names for that. It is put on the branch in the plain commit's place.
    let plain = run(&dir, &["cat-file", "commit", &second]);
    let (head, body) = plain.split_once("\n\n").expect("a commit has a message");
    let signed_text = format!(
        "{head}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n iQEzBAABCAAdFiEE\n -----END PGP SIGNATURE-----\n\n{body}\n"
    );
    let mut child = Command::new("git")
        .arg("-C")
        .arg(&*dir)
        .args(["hash-object", "-t", "commit", "-w", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("git runs");
    {
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(signed_text.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "the setup: git wrote the signed commit"
    );
    let signed = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    run(&dir, &["update-ref", "refs/heads/main", &signed]);

    let mark = dir.join("ran");
    let program = dir.join("mark.sh");
    crate::test_support::executable(
        &program,
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", mark.display()),
    );
    let program = program.display().to_string();
    for setting in [
        "gpg.program",
        "core.fsmonitor",
        "core.pager",
        "diff.external",
    ] {
        run(&dir, &["config", setting, &program]);
    }
    run(&dir, &["config", "log.showSignature", "true"]);

    // The setup: without sv's overrides, this very question starts the program.
    let asked = Command::new("git")
        .arg("-C")
        .arg(&*dir)
        .args(["show", "-s", "--format=%P", &signed, "--"])
        .output()
        .expect("git runs");
    assert_eq!(
        String::from_utf8_lossy(&asked.stdout).trim(),
        first,
        "the setup"
    );
    if !mark.exists() {
        println!(
            "this git does not start a signature program for `git show`; the planted program is no test here"
        );
        return;
    }
    std::fs::remove_file(&mark).unwrap();

    assert_eq!(first_parent(&dir, &signed), Some(Some(first.clone())));
    assert_eq!(
        tool_of(&dir, &signed, &noted(&signed, &first)).as_deref(),
        Some(BY_RECORD),
        "the read itself ran, so the planted program is a real test of it"
    );
    assert!(
        !mark.exists(),
        "the repository's own program ran during the read"
    );
}
