//! Every question put to git comes to an end (backlog 0879; ADR-032). Every test here makes a pipe or a link, so on
//! Windows none runs.
#![cfg(unix)]

use super::ask::{Git, not_asked};
use super::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use sv_frameworks::scratch::Scratch;

fn run_git(dir: &Path, args: &[&str]) {
    let ran = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(ran.status.success(), "the setup: git {args:?}: {ran:?}");
}

fn repository() -> (Scratch, PathBuf) {
    let place = Scratch::new("sv-git-ask");
    let app = place.join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(app.join("a.txt"), "a\n").unwrap();
    run_git(&app, &["init", "-q", "-b", "main"]);
    run_git(&app, &["add", "."]);
    run_git(&app, &["commit", "-q", "-m", "one"]);
    (place, app)
}

fn pipe_at(path: &Path) {
    if std::fs::symlink_metadata(path).is_ok() {
        std::fs::remove_file(path).unwrap();
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    assert!(Command::new("mkfifo").arg(path).status().unwrap().success());
}

/// Each was seen to keep git waiting for good, one command or another (29 December 2026).
#[test]
fn a_repository_that_would_keep_git_waiting_is_not_asked_about_and_the_file_is_named() {
    for name in [
        "HEAD",
        "config",
        "index",
        "packed-refs",
        "shallow",
        "commondir",
        "objects/info/alternates",
        "refs/heads/main",
    ] {
        let (_place, app) = repository();
        assert_eq!(not_asked(&app), None, "the setup: an ordinary repository");
        assert!(ls_files(&app).is_some() && head_commit(&app).is_some());
        pipe_at(&app.join(".git").join(name));
        let started = Instant::now();
        assert!(ls_files(&app).is_none(), "{name}");
        assert!(head_commit(&app).is_none(), "{name}");
        assert!(started.elapsed() < Duration::from_secs(20), "{name}");
        let why = not_asked(&app).unwrap_or_default();
        assert!(why.contains(&format!("`.git/{name}`")), "{name}: {why}");
        // From a folder inside the repository too.
        let inside = app.join("inside");
        std::fs::create_dir(&inside).unwrap();
        assert!(not_asked(&inside).is_some(), "{name}");
    }
}

#[test]
fn a_file_without_end_and_a_git_that_is_itself_a_pipe_are_not_asked_about() {
    let (_place, app) = repository();
    let config = app.join(".git/config");
    std::fs::remove_file(&config).unwrap();
    std::os::unix::fs::symlink("/dev/zero", &config).unwrap();
    assert!(not_asked(&app).is_some_and(|why| why.contains("`.git/config`")));

    let place = Scratch::new("sv-git-ask-pipe");
    pipe_at(&place.join(".git"));
    assert!(not_asked(&place).is_some_and(|why| why.contains("`.git`")));
}

/// A worktree's `.git` is a file that names a folder, and that folder names the one it shares with the others.
#[test]
fn a_pipe_is_found_in_the_folder_a_worktree_shares() {
    let (place, app) = repository();
    let tree = place.join("tree");
    run_git(&app, &["worktree", "add", "-q", tree.to_str().unwrap()]);
    assert!(tree.join(".git").is_file() && ls_files(&tree).is_some());
    assert_eq!(not_asked(&tree), None);
    pipe_at(&app.join(".git/packed-refs"));
    assert!(not_asked(&tree).is_some_and(|why| why.contains("packed-refs")));
}

/// A socket (git's own file monitor keeps one there) and a link to an ordinary file keep nobody waiting.
#[test]
fn a_repository_git_can_read_is_still_asked_about() {
    let (place, app) = repository();
    let socket = place.join("s");
    let _kept = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    std::fs::rename(&socket, app.join(".git/fsmonitor--daemon.ipc")).unwrap();
    std::fs::rename(app.join(".git/config"), place.join("config")).unwrap();
    std::os::unix::fs::symlink(place.join("config"), app.join(".git/config")).unwrap();
    std::os::unix::fs::symlink("/dev/null", app.join(".git/description2")).unwrap();
    assert_eq!(not_asked(&app), None);
    assert_eq!(ls_files(&app), Some(vec!["a.txt".to_owned()]));
}

fn a_script(app: &Path, script: &str) -> Git {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    Git::new(command, app)
}

/// The limit on time, for whatever else keeps git from answering: `sh` stands for git.
#[test]
fn a_question_with_no_answer_is_given_up_and_not_asked_again() {
    let place = Scratch::new("sv-git-ask-slow");
    let short = Duration::from_millis(400);
    let answer = a_script(&place, "echo yes").for_at_most(short).answer();
    assert_eq!(answer.unwrap().stdout, b"yes\n");
    assert_eq!(not_asked(&place), None);

    let started = Instant::now();
    assert!(
        a_script(&place, "echo half; exec sleep 60")
            .for_at_most(short)
            .answer()
            .is_none()
    );
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(not_asked(&place).is_some_and(|why| why.contains("gave no answer")));
    // Not asked again: the script would leave a file.
    let leave = format!("touch '{}'", place.join("asked").display());
    assert!(a_script(&place, &leave).answer().is_none());
    assert!(!place.join("asked").exists());
}

/// Read as it comes, a long answer goes on for as long as more of it comes, and one that stops coming is ended.
#[test]
fn an_answer_read_as_it_comes_ends_when_nothing_more_comes() {
    use std::io::Read as _;
    let place = Scratch::new("sv-git-ask-streamed");
    let short = Duration::from_millis(1500);
    let mut text = String::new();
    let steady = "for i in 1 2 3 4 5 6 7 8 9 10 11 12; do echo $i; sleep 0.25; done";
    let mut reading = a_script(&place, steady).for_at_most(short).read().unwrap();
    reading
        .as_it_comes()
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert!(
        reading.end(false).unwrap().success() && text.ends_with("12\n"),
        "{text}"
    );
    assert_eq!(not_asked(&place), None);

    let started = Instant::now();
    let mut reading = a_script(&place, "echo half; exec sleep 60")
        .for_at_most(short)
        .read()
        .unwrap();
    text.clear();
    reading
        .as_it_comes()
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    assert_eq!(text, "half\n");
    assert!(!reading.end(false).unwrap().success());
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(not_asked(&place).is_some());
}
