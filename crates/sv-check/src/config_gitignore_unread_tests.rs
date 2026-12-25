//! Backlog 0876: a `.gitignore` that is there and cannot be read is not assessed, with why. Until 25 December 2026 it
//! was reported as an app with no `.gitignore`, which in a repository is a finding that says something untrue.

use super::*;
use crate::test_support::scratch;

/// A folder that is the top of a repository, as `repository_root` reads one: it holds a `.git`.
fn repository() -> sv_frameworks::scratch::Scratch {
    let dir = scratch("");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".env"), "PORT=8000\n").unwrap();
    dir
}

fn not_assessed(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::NotAssessed(why) => why,
        other => panic!("not assessed, not {other:?}"),
    }
}

#[test]
fn a_gitignore_that_is_not_text_is_not_assessed_and_not_called_missing() {
    let dir = repository();
    // The setup: with none, this folder is a finding that says so, and with one that leaves .env out it passes.
    match gitignore_covers_env(&dir) {
        Outcome::Failed(f) => assert!(
            f.description.contains("has no .gitignore"),
            "{}",
            f.description
        ),
        other => panic!("a finding, not {other:?}"),
    }
    std::fs::write(dir.join(".gitignore"), ".env\n").unwrap();
    assert!(matches!(gitignore_covers_env(&dir), Outcome::Passed(_)));

    // The same line as PowerShell's `echo .env > .gitignore` has written it: UTF-16, which git does not read either.
    let utf16: Vec<u8> = [0xff, 0xfe]
        .into_iter()
        .chain(".env\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    std::fs::write(dir.join(".gitignore"), utf16).unwrap();
    let outcome = gitignore_covers_env(&dir);
    let why = not_assessed(&outcome);
    assert!(
        why.contains("There is a .gitignore here") && why.contains("not UTF-8 text"),
        "{why}"
    );
}

#[test]
fn a_gitignore_that_is_a_folder_is_not_assessed() {
    let dir = repository();
    std::fs::create_dir(dir.join(".gitignore")).unwrap();
    let outcome = gitignore_covers_env(&dir);
    assert!(
        not_assessed(&outcome).contains("it is not a plain file"),
        "{outcome:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_gitignore_that_is_a_link_is_not_assessed() {
    let dir = repository();
    std::fs::write(dir.join("ignore-list"), ".env\n").unwrap();
    std::os::unix::fs::symlink("ignore-list", dir.join(".gitignore")).unwrap();
    let outcome = gitignore_covers_env(&dir);
    assert!(
        not_assessed(&outcome).contains("it is a link"),
        "{outcome:?}"
    );
}
