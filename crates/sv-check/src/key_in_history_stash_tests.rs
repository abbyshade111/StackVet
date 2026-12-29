//! What a stash holds, which no copy of the repository carries, and a file that took the place of a link (backlog
//! 0983; ADR-172, Later, 29 December 2026).

use super::*;

#[test]
fn what_only_a_stash_holds_is_not_said_to_be_in_every_copy() {
    if no_git() {
        return;
    }
    let app = app("stash");
    // One staged, one in a file git does not track, and one changed and not staged: the three parts of a stash.
    app.write("staged.py", &line(1));
    git(&app.dir, &["add", "staged.py"]);
    app.write("untracked.py", &line(2));
    app.write("app.py", &line(3));
    git(&app.dir, &["stash", "push", "-q", "-u"]);
    let all = git(&app.dir, &["log", "--all", "-p", "-m", "--format=%H"]);
    assert!(
        (1..=3).all(|n| all.contains(&key(n))),
        "the setup: git shows all three to whoever asks for every reference"
    );
    let report = app.read();
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert_eq!(report.passed.len(), 1, "{:?}", report.not_assessed);

    // The control: the same change committed is found.
    git(&app.dir, &["stash", "pop", "-q", "--index"]);
    git(&app.dir, &["add", "-A"]);
    git(&app.dir, &["commit", "-qm", "kept"]);
    git(&app.dir, &["rm", "-q", "staged.py", "untracked.py"]);
    git(&app.dir, &["commit", "-qm", "gone"]);
    assert_eq!(app.read().findings.len(), 2);
}

#[test]
fn a_secrets_file_only_a_stash_holds_was_never_committed() {
    if no_git() {
        return;
    }
    let app = app("stash-env");
    app.write(".env", "PASSWORD=x\n");
    git(&app.dir, &["stash", "push", "-q", "-u"]);
    let ever = || crate::git::ever_added(&app.dir, &[]).expect("git answers");
    assert_eq!(ever(), ["app.py"]);
    assert_eq!(
        crate::git::every_version(&app.dir, ".env").unwrap().len(),
        0
    );
    git(&app.dir, &["stash", "pop", "-q"]);
    app.commit(".env", "PASSWORD=x\n");
    assert_eq!(ever(), [".env", "app.py"], "the control: committed, it is");
}

#[cfg(unix)]
#[test]
fn a_key_in_a_file_that_took_the_place_of_a_link_is_found() {
    if no_git() {
        return;
    }
    let app = app("was-a-link");
    std::os::unix::fs::symlink("app.py", app.dir.join("settings.py")).unwrap();
    git(&app.dir, &["add", "-A"]);
    git(&app.dir, &["commit", "-qm", "a link"]);
    std::fs::remove_file(app.dir.join("settings.py")).unwrap();
    let commit = app.commit("settings.py", &line(4));
    assert!(
        git(&app.dir, &["show", "--raw", "--format=", &commit]).contains(" T\t"),
        "the setup: git calls it a change of type"
    );
    app.commit("settings.py", "DEBUG = False\n");
    let report = app.read();
    let title = &one(&report).title;
    assert!(title.contains(&commit[..8]), "{title}");
    assert!(title.contains("`settings.py`, line 1"), "{title}");
}
