//! Every test folder in the system's temporary folder is made through the shared guard (backlog 0813), so a test that
//! passes leaves nothing behind. Before it, the tests made their folders with `std::env::temp_dir()` and most never
//! removed them: 114,236 folders, 10.8 GB, from four days of runs on the owner's Mac. A new test that reaches for
//! `temp_dir()` itself fails here, with the guard to use instead.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The files that may name `temp_dir()`, and how many times each: the guard itself, `sv`'s own private folders,
/// which remove themselves, and two tests that name the temporary folder as a place without making anything there.
const ALLOWED: &[(&str, usize, &str)] = &[
    ("crates/sv-frameworks/src/scratch.rs", 2, "the guard"),
    (
        "crates/sv-frameworks/src/scratch_tests.rs",
        1,
        "the guard's own tests, which check where it put its folder",
    ),
    (
        "crates/sv-check/src/adapters.rs",
        1,
        "`sv`'s own: where its private folders are made",
    ),
    (
        "crates/sv-cli/src/lib.rs",
        1,
        "`sv`'s own private folder, removed when dropped",
    ),
    (
        "crates/cv-cli/src/tools.rs",
        1,
        "`cv`'s own private folder, removed when dropped",
    ),
    (
        "crates/cv-live/src/lib.rs",
        1,
        "`cv`'s own folder for answers, removed when dropped",
    ),
    (
        "crates/sv-cli/tests/connect.rs",
        1,
        "runs `sv` from the temporary folder, makes nothing",
    ),
    (
        "crates/sv-cli/tests/examined.rs",
        1,
        "a link that points at the temporary folder",
    ),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// Each Rust file under `crates/` that names `temp_dir()`, with how many times, as a path from the repository's root.
fn uses() -> BTreeMap<String, usize> {
    let root = root();
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    assert!(
        files.len() > 500,
        "the setup: the workspace's files were found ({})",
        files.len()
    );
    let mut uses = BTreeMap::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let n = text.matches("temp_dir()").count();
        if n > 0 && !file.ends_with("tests/scratch_everywhere.rs") {
            let name = file
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            uses.insert(name, n);
        }
    }
    uses
}

#[test]
fn no_test_makes_a_folder_in_the_temporary_folder_except_through_the_guard() {
    let uses = uses();
    assert!(
        uses.contains_key("crates/sv-frameworks/src/scratch.rs"),
        "the setup: the guard's own use was found: {uses:?}"
    );
    let allowed: BTreeMap<&str, usize> = ALLOWED.iter().map(|(f, n, _)| (*f, *n)).collect();
    let wrong: Vec<String> = uses
        .iter()
        .filter(|(file, n)| allowed.get(file.as_str()) != Some(n))
        .map(|(file, n)| format!("{file}: {n}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "`temp_dir()` named where it is not expected (file: times). A test makes its folder with \
         `sv_frameworks::scratch::Scratch::new` (or `sv_check::test_support::scratch`), which removes it when the test \
         is done: {wrong:#?}"
    );
}

#[test]
fn every_allowed_use_is_still_there() {
    // An entry left after its use was removed would let a new one in, unseen.
    let uses = uses();
    for (file, n, why) in ALLOWED {
        assert_eq!(
            uses.get(*file),
            Some(n),
            "{file} ({why}) no longer names `temp_dir()` {n} times"
        );
    }
}
