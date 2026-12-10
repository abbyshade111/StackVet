//! What a folder's git holds of a commit asked for by name (ADR-159, Later, 10 December 2026; backlog 0770). The
//! name comes from a transcript, which is somebody else's text, so these also watch what is never handed to git.

use super::*;

/// Runs `git` in `dir`, and asserts it worked.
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
        return true;
    }
    false
}

fn fresh(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("sv-git-named-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A checkout on `main` with one commit, pushed to a remote kept beside it. Returns the checkout and the commit.
fn pushed(name: &str) -> (std::path::PathBuf, String) {
    let top = fresh(name);
    let (work, remote) = (top.join("work"), top.join("remote.git"));
    std::fs::create_dir_all(&work).unwrap();
    run(&top, &["init", "-q", "--bare", "remote.git"]);
    run(&work, &["init", "-q", "-b", "main"]);
    std::fs::write(work.join("app.py"), "one\n").unwrap();
    run(&work, &["add", "app.py"]);
    run(&work, &["commit", "-qm", "one"]);
    run(
        &work,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    run(&work, &["push", "-q", "origin", "main"]);
    let commit = run(&work, &["rev-parse", "HEAD"]);
    (work, commit)
}

fn commit_more(work: &Path, text: &str) -> String {
    std::fs::write(work.join("app.py"), text).unwrap();
    run(work, &["commit", "-qam", text.trim()]);
    run(work, &["rev-parse", "HEAD"])
}

#[test]
fn a_commit_that_was_pushed_is_held_by_its_branch_and_by_the_note_of_the_remote() {
    if no_git() {
        return;
    }
    let (work, commit) = pushed("pushed");
    let held = NamedCommit::Held {
        branches: vec!["main".to_owned()],
        remote_notes: vec!["origin/main".to_owned()],
    };
    // By its short name and by its full one.
    assert_eq!(named_commit(&work, &commit[..7]), Some(held.clone()));
    assert_eq!(named_commit(&work, &commit), Some(held.clone()));
    // The folder's pointer at the remote's main branch (`origin/HEAD`, as a clone has) is not a branch of the
    // remote, and is not named as one.
    run(&work, &["remote", "set-head", "origin", "main"]);
    let refs = run(&work, &["for-each-ref", "--format=%(refname)"]);
    assert!(refs.contains("refs/remotes/origin/HEAD"), "{refs}");
    assert_eq!(named_commit(&work, &commit[..7]), Some(held));
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}

#[test]
fn a_commit_that_was_not_pushed_is_held_by_no_note_of_a_remote() {
    if no_git() {
        return;
    }
    let (work, first) = pushed("unpushed");
    let second = commit_more(&work, "two\n");
    assert_eq!(
        named_commit(&work, &second[..7]),
        Some(NamedCommit::Held {
            branches: vec!["main".to_owned()],
            remote_notes: Vec::new(),
        })
    );
    // The setup: the one before it is still held by the note, so an empty list is this commit's own.
    assert_eq!(
        named_commit(&work, &first[..7]),
        Some(NamedCommit::Held {
            branches: vec!["main".to_owned()],
            remote_notes: vec!["origin/main".to_owned()],
        })
    );
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}

#[test]
fn a_commit_that_was_amended_away_is_held_on_no_branch() {
    if no_git() {
        return;
    }
    let (work, _) = pushed("amended");
    let second = commit_more(&work, "two\n");
    run(&work, &["commit", "-q", "--amend", "-m", "two, again"]);
    let third = run(&work, &["rev-parse", "HEAD"]);
    assert_ne!(second, third, "the amend made a new commit");
    assert_eq!(
        named_commit(&work, &second[..7]),
        Some(NamedCommit::Held {
            branches: Vec::new(),
            remote_notes: Vec::new(),
        })
    );
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}

#[test]
fn a_name_no_commit_has_is_absent_and_so_is_the_name_of_a_file_s_content() {
    if no_git() {
        return;
    }
    let (work, commit) = pushed("absent");
    // The setup: a commit that is there is found, so "absent" below is git's answer about that name.
    assert!(matches!(
        named_commit(&work, &commit[..7]),
        Some(NamedCommit::Held { .. })
    ));
    assert_eq!(named_commit(&work, "1234abc"), Some(NamedCommit::Absent));
    assert_eq!(
        named_commit(&work, "1111111111111111111111111111111111111111"),
        Some(NamedCommit::Absent)
    );
    // Git names a file's content the same way; that is not a commit.
    let content = run(&work, &["rev-parse", "HEAD:app.py"]);
    assert_eq!(
        named_commit(&work, &content[..7]),
        Some(NamedCommit::Absent)
    );
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}

#[test]
fn only_a_commit_s_name_is_ever_handed_to_git() {
    if no_git() {
        return;
    }
    let (work, commit) = pushed("names");
    // Each of these is something git would answer for, and none is a commit's name.
    for name in [
        "HEAD",
        "main",
        "origin/main",
        "--all",
        "-h",
        "HEAD~0",
        &commit[..6],
        &commit[..7].to_uppercase(),
        &format!("{commit}0"),
        &format!("{} ", &commit[..7]),
        &format!("{}\nHEAD", &commit[..7]),
        &format!("{}^{{tree}}", &commit[..7]),
        "",
    ] {
        assert!(!is_commit_name(name), "{name:?}");
        assert_eq!(named_commit(&work, name), None, "{name:?}");
    }
    assert!(is_commit_name(&commit[..7]));
    assert!(is_commit_name(&commit));
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}

#[test]
fn a_folder_that_is_not_a_git_checkout_gives_no_answer() {
    if no_git() {
        return;
    }
    let dir = fresh("none");
    // Git looks in the folders above too, so this holds only where none of them is a checkout.
    let above = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["rev-parse", "--git-dir"])
        .output()
        .is_ok_and(|o| o.status.success());
    if above {
        println!("the temporary folder is inside a git checkout; this needs one that is not");
        return;
    }
    assert_eq!(named_commit(&dir, "1234abc"), None);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_program_the_repository_names_as_its_file_monitor_is_not_run() {
    if no_git() {
        return;
    }
    let (work, commit) = pushed("monitor");
    let mark = work.join("ran");
    // Set last, so the setup itself never runs it.
    let program = format!("touch '{}'; false", mark.display());
    run(&work, &["config", "core.fsmonitor", &program]);
    assert!(matches!(
        named_commit(&work, &commit[..7]),
        Some(NamedCommit::Held { .. })
    ));
    assert_eq!(named_commit(&work, "1234abc"), Some(NamedCommit::Absent));
    assert!(!mark.exists(), "git ran the program the repository named");
    // The control: plain git does run it, so the setup is the attack.
    let plain = Command::new("git")
        .arg("-C")
        .arg(&work)
        .arg("status")
        .output()
        .unwrap();
    assert!(plain.status.success());
    assert!(
        mark.exists(),
        "plain git did not run the planted program, so this proves nothing"
    );
    std::fs::remove_dir_all(work.parent().unwrap()).ok();
}
