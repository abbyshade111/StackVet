//! What a git command's options say it does, set beside what git itself then does (backlog 1081): each line here is run
//! by the real program, and where it ends without an error, the reader must say it was done exactly when it was.

use super::{asks_git_itself, does_it, is_a_dry_run};
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs git in `dir` with none of the computer's own settings, and says whether it ended without an error, and what
/// it printed.
fn git(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-such-settings"))
        .env("GIT_EDITOR", "true")
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("the setup: git runs");
    let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success(), said)
}

/// The same, where it must end without an error.
fn sets_up(dir: &Path, args: &[&str]) -> String {
    let (ended_well, said) = git(dir, args);
    assert!(ended_well, "the setup: git {args:?}");
    said
}

/// A checkout with one commit, `main`, and a second change ready to be committed.
fn checkout(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-git-options-{name}-{}",
        std::process::id()
    ));
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    sets_up(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("a.txt"), "1").unwrap();
    sets_up(&app, &["add", "a.txt"]);
    sets_up(&app, &["commit", "-qm", "one"]);
    std::fs::write(app.join("a.txt"), "2").unwrap();
    sets_up(&app, &["add", "a.txt"]);
    dir
}

#[test]
fn a_commit_is_read_as_made_exactly_when_git_makes_it() {
    let dir = checkout("commit");
    let app = dir.join("app");
    let first = sets_up(&app, &["rev-parse", "HEAD"]);
    let (mut made, mut not_made) = (0, 0);
    for line in [
        "-m x",
        "-am x",
        "-qm x",
        "-mz",
        "-n -m x",
        "-nm x",
        "-m --dry-run",
        "-m -z",
        "--message --short",
        "--mess --short",
        "--message=--short",
        "-m x --branch",
        "-m x --dry-run --no-dry-run",
        "-m x --short --no-short",
        "-m x --porcelain --no-long",
        "-m x -z --no-null",
        "-m x -uno",
        "-m x --author --short<t@t>",
        "--dry-run",
        "-m x --dry-run",
        "-m x --no-dry-run --dry-run",
        "-m x --dry",
        "-m x --dr",
        "-m x --short",
        "-m x --sh",
        "-am x --short",
        "-m x --porcelain",
        "-m x --porcelain=v2",
        "-m x --por",
        "-m x --long",
        "-m x --lo",
        "-m x --null",
        "-zm x",
        "-az",
        "-m x --short --no-dry-run",
    ] {
        let words: Vec<&str> = line.split(' ').collect();
        let (ended_well, _) = git(&app, &[&["commit"], &words[..]].concat());
        let moved = sets_up(&app, &["rev-parse", "HEAD"]) != first;
        sets_up(&app, &["reset", "-q", "--soft", &first]);
        // A git this shortening is unclear to ends with an error, and the record then holds that.
        if !ended_well {
            assert!(!moved, "git commit {line}");
            continue;
        }
        assert_eq!(does_it("commit", &words), moved, "git commit {line}");
        if moved {
            made += 1;
        } else {
            not_made += 1;
        }
    }
    assert!(
        made >= 15 && not_made >= 12,
        "the setup: {made}, {not_made}"
    );
}

#[test]
fn a_push_is_read_as_made_exactly_when_git_sends_something() {
    let dir = checkout("push");
    let app = dir.join("app");
    let first = sets_up(&app, &["rev-parse", "HEAD"]);
    sets_up(&app, &["commit", "-qm", "two"]);
    let bare = dir.join("bare.git");
    std::fs::create_dir_all(&bare).unwrap();
    sets_up(&bare, &["init", "-q", "--bare", "-b", "main"]);
    sets_up(&app, &["remote", "add", "origin", "../bare.git"]);
    sets_up(&app, &["push", "-q", "origin", "main"]);
    let (mut sent, mut not_sent) = (0, 0);
    for line in [
        "origin main",
        "-q origin main",
        "-u origin main",
        "--repo origin origin main",
        "origin main --dry-run --no-dry-run",
        "--exec git-receive-pack origin main",
        "origin :old main",
        "origin main --no-delete",
        "origin main:new",
        "-n origin main",
        "-nq origin main",
        "-qn origin main",
        "origin main -n",
        "--dry-run origin main",
        "--dry origin main",
        "--dr origin main",
        "origin main --no-dry-run --dry-run",
        "--delete origin old",
        "--del origin old",
        "-d origin old",
        "-qd origin old",
        "origin :old",
        "origin +:old",
    ] {
        // Each starts from the first commit on the remote's `main`, with a branch there to take away.
        for (branch, at) in [("main", Some(&first)), ("old", Some(&first)), ("new", None)] {
            let branch = format!("refs/heads/{branch}");
            match at {
                Some(at) => sets_up(&bare, &["update-ref", &branch, at]),
                None => sets_up(&bare, &["update-ref", "-d", &branch]),
            };
        }
        let words: Vec<&str> = line.split(' ').collect();
        let (ended_well, _) = git(&app, &[&["push"], &words[..]].concat());
        let two = sets_up(&app, &["rev-parse", "HEAD"]);
        let holds_it = sets_up(&bare, &["for-each-ref", "--format=%(objectname)"]).contains(&two);
        if !ended_well {
            assert!(!holds_it, "git push {line}");
            continue;
        }
        assert_eq!(does_it("push", &words), holds_it, "git push {line}");
        if holds_it {
            sent += 1;
        } else {
            not_sent += 1;
        }
    }
    assert!(sent >= 7 && not_sent >= 12, "the setup: {sent}, {not_sent}");
}

/// Read, and not run: a page of help can open a window, and `:` alone sends whatever branches both sides have.
#[test]
fn what_is_not_run_here_is_read_as_git_s_manual_has_it() {
    assert!(!does_it("push", &["--help"]));
    assert!(!does_it("commit", &["--help"]));
    assert!(does_it("push", &[]));
    assert!(does_it("push", &["origin"]));
    assert!(does_it("push", &["origin", ":"]));
    assert!(does_it("push", &["-o", "-n", "origin", "main"]));
    assert!(does_it("push", &["-onotify", "origin", "main"]));
    // Where its output goes is the shell's, and names no branch to send.
    for to in ["2>&1", "2>/dev/null", "> log", "&> log"] {
        let words = |line: &str| {
            does_it(
                "push",
                &format!("{line} {to}").split(' ').collect::<Vec<_>>(),
            )
        };
        assert!(!words("origin :old"), "{to}");
        assert!(!words("-n origin main"), "{to}");
        assert!(words("origin main"), "{to}");
    }
    // After `--` nothing is an option.
    assert!(does_it("commit", &["-m", "x", "--", "--dry-run"]));
}

#[test]
fn a_dry_run_of_clean_is_not_a_letter_of_what_it_leaves_alone() {
    assert!(is_a_dry_run("clean", &["-nfd"]));
    assert!(is_a_dry_run("clean", &["-fd", "-e", "logs", "-n"]));
    assert!(is_a_dry_run("rm", &["-n", "a.txt"]));
    for words in [
        &["-fd", "-enotes"][..],
        &["-fd", "-e", "-n"],
        &["-fd", "--exclude", "--dry-run"],
        &["-fd", "--", "-n"],
        &["-fd", "-n", "--no-dry-run"],
    ] {
        assert!(!is_a_dry_run("clean", words), "{words:?}");
    }
    // A commit's `-n` steps around the hooks.
    assert!(!is_a_dry_run("commit", &["-n", "-m", "x"]));
}

#[test]
fn git_asked_about_itself_runs_no_verb() {
    use crate::claims::runs_git;
    for word in ["--help", "-h", "--version", "-v", "--exec-path"] {
        assert!(asks_git_itself(word));
        assert!(!runs_git(&format!("git {word} push"), "push"), "{word}");
    }
    for line in [
        "git --no-pager push",
        "git -C app push",
        "git -c a.b=c push",
        "git --exec-path=/x push",
        "git -p push",
    ] {
        assert!(runs_git(line, "push"), "{line}");
    }
}
