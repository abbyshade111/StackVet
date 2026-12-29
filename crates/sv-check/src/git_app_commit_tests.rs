//! Which commit an app is at, when git has a checkout around it and none of the app in it (backlog 1023).

use super::*;
use crate::ci_codeql::AppCommit;
use sv_frameworks::scratch::Scratch;

fn run(dir: &Path, args: &[&str]) {
    let run = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A checkout with `tracked/app.py` in its commit, and `apart/app.py` beside it that git does not hold.
fn checkout(label: &str) -> Scratch {
    let dir = Scratch::unmade(format!("sv-app-commit-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for folder in ["tracked", "apart"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join("app.py"), "x = 1\n").unwrap();
    }
    run(&dir, &["init", "-q"]);
    run(&dir, &["add", "tracked"]);
    run(&dir, &["commit", "-q", "-m", "one"]);
    dir
}

#[test]
fn an_app_that_is_not_in_the_commit_is_not_at_it() {
    let dir = checkout("apart");
    let apart = dir.join("apart");
    let commit = head_commit(&apart);
    assert!(commit.is_some(), "the setup: git gives a commit there");
    assert_eq!(app_commit(&apart), None);
    // CodeQL's results for the project around it are not the app's.
    assert_eq!(AppCommit::of(&apart), AppCommit::Unknown);
}

#[test]
fn an_app_in_a_folder_of_the_checkout_is_at_its_commit() {
    let dir = checkout("tracked");
    let tracked = dir.join("tracked");
    let commit = head_commit(&dir).unwrap();
    assert_eq!(app_commit(&tracked), Some((commit.clone(), Some(false))));
    assert_eq!(app_commit(&dir), Some((commit.clone(), Some(false))));
    std::fs::write(tracked.join("app.py"), "x = 2\n").unwrap();
    assert_eq!(app_commit(&tracked), Some((commit, Some(true))));
}

#[test]
fn a_folder_with_no_checkout_around_it_is_at_none() {
    let dir = Scratch::unmade(format!("sv-app-commit-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(app_commit(&dir), None);
}
