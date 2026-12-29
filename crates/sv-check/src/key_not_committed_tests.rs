//! A key in a file git ignores and no commit holds (backlog 0994), in real repositories: what is said of it, and each
//! thing that could make a key look as if it had stayed on this computer when it had not. Every key is built from
//! pieces when the test runs.

use super::*;
use std::process::Command;
use sv_frameworks::scratch::Scratch;

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A key in the shape of Anthropic's, made here.
fn key() -> String {
    format!("{}-{}-api03-{}", "sk", "ant", "Zq7Rk2Vx9Lm4".repeat(4))
}

/// A folder whose `.gitignore` names `keys/`, committed when `repository`.
fn app(name: &str, repository: bool) -> Scratch {
    let dir = Scratch::new(format!("sv-key-not-committed-{name}"));
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    std::fs::write(dir.join(".gitignore"), "keys/\n.env\n").unwrap();
    std::fs::write(dir.join("app.py"), "print('hello')\n").unwrap();
    if repository {
        git(&dir, &["init", "-q", "-b", "main"]);
        commit(&dir, "first");
    }
    dir
}

fn commit(dir: &Path, why: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", why]);
}

fn write(dir: &Path, file: &str) {
    std::fs::write(dir.join(file), format!("KEY = \"{}\"\n", key())).unwrap();
}

/// The one finding about the key in `file`, as `sv check` and `sv report` read it.
fn found(dir: &Path, file: &str) -> Finding {
    let rules = SecretRules::shared().unwrap();
    let mut findings = crate::secrets::scan_dir(rules, dir).findings;
    say_so(dir, rules, &mut findings);
    let mut there: Vec<Finding> = findings
        .into_iter()
        .filter(|f| f.location.file == file)
        .collect();
    assert_eq!(there.len(), 1, "the setup: one key in {file}");
    there.remove(0)
}

#[test]
fn a_key_git_ignores_and_no_commit_holds_is_said_to_be_on_this_computer_and_still_counts() {
    if no_git() {
        return;
    }
    let dir = app("ignored", true);
    write(&dir, "keys/signing.py");
    write(&dir, ".env");
    write(&dir, "config.py");
    let plain = found(&dir, "config.py");
    assert!(!plain.key_only_on_this_computer(), "{}", plain.fix);
    assert!(plain.description.contains("kept in the app's code"));
    for file in ["keys/signing.py", ".env"] {
        let f = found(&dir, file);
        assert!(f.key_only_on_this_computer(), "{file}: {}", f.fix);
        assert!(
            f.description
                .contains("git ignores this file, and no commit here holds it"),
            "{}",
            f.description
        );
        assert!(
            !f.description.contains("the app's code"),
            "{}",
            f.description
        );
        // `sv check` prints the advice and not the description, so the advice says it too.
        assert!(f.fix.contains("no commit here holds it"), "{}", f.fix);
        // The rest is as it was: how bad, what it cites, and what a key that did get out needs.
        assert_eq!(f.severity, plain.severity);
        assert_eq!(f.requirement_ids, plain.requirement_ids);
        assert!(f.fix.ends_with(&plain.fix), "{}", f.fix);
    }
}

#[test]
fn a_key_that_may_have_left_this_computer_keeps_the_words_it_had() {
    if no_git() {
        return;
    }
    let file = "keys/signing.py";
    let as_before = |dir: &Path, why: &str| {
        let f = found(dir, file);
        assert!(!f.key_only_on_this_computer(), "{why}: {}", f.fix);
        assert!(f.description.contains("kept in the app's code"), "{why}");
    };

    let dir = app("no-repository", false);
    write(&dir, file);
    as_before(&dir, "there is no repository to ask");

    let dir = app("forced", true);
    write(&dir, file);
    git(&dir, &["add", "-f", file]);
    as_before(&dir, "it is about to be committed");
    git(&dir, &["commit", "-qm", "forced in"]);
    as_before(&dir, "it is committed, whatever .gitignore says");
    git(&dir, &["rm", "-q", "--cached", file]);
    git(&dir, &["commit", "-qm", "out again"]);
    assert_eq!(git(&dir, &["ls-files", "keys"]), "", "the setup");
    as_before(&dir, "an earlier commit holds it");

    let dir = app("side-branch", true);
    write(&dir, file);
    git(&dir, &["checkout", "-qb", "side"]);
    git(&dir, &["add", "-f", file]);
    git(&dir, &["commit", "-qm", "on the side"]);
    let kept = std::fs::read(dir.join(file)).unwrap();
    git(&dir, &["checkout", "-q", "main"]);
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    std::fs::write(dir.join(file), kept).unwrap();
    as_before(&dir, "another branch holds it");

    let dir = app("not-ignored", true);
    std::fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
    write(&dir, file);
    as_before(&dir, "the next `git add` takes it");
}

/// A commit that joins two branches can add a file neither had, and git shows nothing of such a commit unless asked.
/// Here it stands on a branch that is not the one checked out, so no later commit shows the file either.
#[test]
fn a_key_only_a_merge_added_was_committed() {
    if no_git() {
        return;
    }
    let dir = app("merge", true);
    let file = "keys/signing.py";
    git(&dir, &["checkout", "-qb", "side"]);
    std::fs::write(dir.join("side.py"), "x = 1\n").unwrap();
    commit(&dir, "side");
    git(&dir, &["checkout", "-qb", "joined", "main"]);
    std::fs::write(dir.join("main.py"), "x = 1\n").unwrap();
    commit(&dir, "main");
    git(&dir, &["merge", "-q", "--no-commit", "--no-ff", "side"]);
    write(&dir, file);
    git(&dir, &["add", "-f", file]);
    git(&dir, &["commit", "-qm", "joined"]);
    git(&dir, &["checkout", "-q", "main"]);
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    write(&dir, file);
    assert_eq!(
        git(
            &dir,
            &["log", "--all", "--name-only", "--format=", "--", file]
        ),
        "",
        "the setup: git says nothing of it by itself"
    );
    assert!(
        git(&dir, &["ls-tree", "-r", "--name-only", "joined"]).contains(file),
        "the setup: the merge holds it"
    );
    assert!(!found(&dir, file).key_only_on_this_computer());
}

/// A shallow copy does not hold the commits that would tell.
#[test]
fn a_repository_holding_only_its_newest_commits_cannot_say() {
    if no_git() {
        return;
    }
    let whole = app("whole", true);
    std::fs::write(whole.join("b.py"), "x = 1\n").unwrap();
    commit(&whole, "second");
    let copies = Scratch::new("sv-key-not-committed-shallow");
    let from = format!("file://{}", whole.display());
    git(&copies, &["clone", "-q", "--depth", "1", &from, "copy"]);
    let copy = copies.join("copy");
    std::fs::create_dir_all(copy.join("keys")).unwrap();
    write(&copy, "keys/signing.py");
    assert_eq!(crate::git::is_shallow(&copy), Some(true), "the setup");
    assert!(!found(&copy, "keys/signing.py").key_only_on_this_computer());
}

/// The usual mistake: a key committed in the code, then moved to an ignored file and not changed. The file it is in now
/// was never committed, and the key was.
#[test]
fn a_committed_key_moved_to_an_ignored_file_is_still_found_in_the_history() {
    if no_git() {
        return;
    }
    let dir = app("moved", true);
    write(&dir, "config.py");
    commit(&dir, "with a key");
    std::fs::write(dir.join("config.py"), "import os\n").unwrap();
    commit(&dir, "taken out");
    write(&dir, "keys/signing.py");
    assert!(found(&dir, "keys/signing.py").key_only_on_this_computer());
    let mut report = crate::config::ConfigReport::default();
    let listing = sv_scan::files::Listing::of(&dir);
    crate::key_in_history::check(&listing, SecretRules::shared().unwrap(), &mut report);
    assert_eq!(report.findings.len(), 1, "{:?}", report.not_assessed);
}
