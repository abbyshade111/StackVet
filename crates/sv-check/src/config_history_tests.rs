//! Reading the history through `secret_file_pathspecs` finds every secrets file that reading all
//! of it finds (backlog 0366): the pathspecs narrow what git compares, never what `sv` reports.

use super::*;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@example.com", "-c", "user.name=t"])
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "git {args:?} failed");
}

#[test]
fn the_narrowed_history_finds_every_secrets_file_the_whole_history_does() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return;
    }
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-config-pathspecs-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"]);

    // Every kind of name `is_secret_file` accepts, at the top and two folders down, beside files
    // that are not secrets; all committed, then all removed, so only the history holds them.
    let mut secrets: Vec<String> = SECRET_FILES.iter().map(|n| (*n).to_owned()).collect();
    secrets.extend([
        ".env.staging".to_owned(),
        "my-app-firebase-adminsdk-abc12-0123456789.json".to_owned(),
    ]);
    let others = ["app.py", ".env.example", "notes.json", "id_rsa.pub"];
    let mut written = Vec::new();
    for name in secrets.iter().map(String::as_str).chain(others) {
        for folder in ["", "deploy/keys/"] {
            let path = format!("{folder}{name}");
            let full = dir.join(&path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(&full, "x\n").unwrap();
            written.push(path);
        }
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "all"]);
    git(&dir, &["rm", "-q", "-r", "."]);
    git(&dir, &["commit", "-q", "-m", "none"]);

    let whole = crate::git::ever_added(&dir, &[]).expect("git answers");
    let narrowed = crate::git::ever_added(&dir, &secret_file_pathspecs()).expect("git answers");
    std::fs::remove_dir_all(&dir).ok();

    // The setup: the whole history holds every file written, the secrets among them.
    for path in &written {
        assert!(whole.contains(path), "{path} not in the history: {whole:?}");
    }
    let secret = |path: &&String| is_secret_file(path.rsplit('/').next().unwrap_or(path));
    let from_whole: Vec<&String> = whole.iter().filter(secret).collect();
    let from_narrowed: Vec<&String> = narrowed.iter().filter(secret).collect();
    assert_eq!(from_whole.len(), secrets.len() * 2, "{from_whole:?}");
    // The point: the narrowed history misses none of them.
    assert_eq!(from_narrowed, from_whole);
    // And it is narrowed: a file no pattern names is not compared.
    assert!(
        !narrowed.iter().any(|n| n.ends_with("app.py")),
        "{narrowed:?}"
    );
}

/// A file added on a branch and taken out again before the merge leaves the merged branch as it was, and git, told
/// which files to look at, passes over such a branch: until backlog 0890 a `.env` committed there was in no list, and
/// the check passed.
#[test]
fn a_secrets_file_taken_out_before_its_branch_was_merged_is_found() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return;
    }
    let dir = sv_frameworks::scratch::Scratch::new(format!(
        "sv-config-side-branch-{}",
        std::process::id()
    ));
    let commit = |file: &str, text: &str| {
        std::fs::write(dir.join(file), text).unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "a change"]);
    };
    git(&dir, &["init", "-q", "-b", "main"]);
    commit("app.py", "print(1)\n");
    git(&dir, &["checkout", "-q", "-b", "side"]);
    commit(".env", "A=1\n");
    commit(".npmrc", "//registry.example/:_authToken=placeholder\n");
    git(&dir, &["rm", "-q", ".env", ".npmrc"]);
    git(&dir, &["commit", "-q", "-m", "gone"]);
    git(&dir, &["checkout", "-q", "main"]);
    commit("other.py", "print(2)\n");
    git(&dir, &["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    git(&dir, &["branch", "-q", "-D", "side"]);

    let added = crate::git::ever_added(&dir, &secret_file_pathspecs()).expect("git answers");
    assert_eq!(added, [".env", ".npmrc"]);
    let versions = crate::git::every_version(&dir, ".npmrc").expect("git answers");
    assert_eq!(versions.len(), 1, "the one version ever committed");
    let Outcome::Failed(found) = secrets_file_committed(&dir) else {
        panic!("a `.env` in the history was not found");
    };
    assert!(found.title.contains("still in the history (`.env`)"));
}
