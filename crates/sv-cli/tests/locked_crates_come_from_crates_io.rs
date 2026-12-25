//! Every crate `sv`, `cv`, and `av` are built from comes from crates.io, with its fingerprint in the lock, and the
//! locks are code-owned (the deep review of 23 December 2026; ADR-051, Later, 25 December 2026).
//!
//! A dependency taken from a git address or another registry is code no list of known vulnerabilities covers, and
//! one the `Audit` workflow cannot compare. Nothing held that none is: the locks named crates.io for all of them
//! only because nobody had written otherwise. A crate's version moved, or a crate added, changes a lock, and the
//! locks wait for the code owner's review.

use std::path::{Path, PathBuf};

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each package of a lock: its name, where it comes from, and whether its fingerprint is there.
fn packages(lock: &str) -> Vec<(String, Option<String>, bool)> {
    let value = |block: &str, key: &str| {
        block.lines().find_map(|line| {
            line.strip_prefix(&format!("{key} = \""))
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_owned)
        })
    };
    lock.split("[[package]]")
        .skip(1)
        .map(|block| {
            (
                value(block, "name").expect("a package has a name"),
                value(block, "source"),
                value(block, "checksum").is_some(),
            )
        })
        .collect()
}

#[test]
fn every_locked_crate_is_from_crates_io_with_its_fingerprint() {
    for lock in ["Cargo.lock", "fuzz/Cargo.lock"] {
        let text = std::fs::read_to_string(root().join(lock)).unwrap();
        let all = packages(&text);
        // The setup: the lock was read, and holds crates from outside as well as this repository's own.
        assert!(all.len() > 50, "{lock}: {} packages read", all.len());
        let mut own = 0;
        for (name, source, fingerprint) in &all {
            match source.as_deref() {
                Some(CRATES_IO) => assert!(fingerprint, "{lock}: {name} has no fingerprint"),
                Some(other) => panic!(
                    "{lock}: {name} comes from {other}, not crates.io: the Audit workflow cannot compare it"
                ),
                None => {
                    // No source means a crate of this repository's own: it is in a folder here.
                    own += 1;
                    assert!(
                        root().join("crates").join(name).exists() || name == "sv-fuzz",
                        "{lock}: {name} has no source and no folder here"
                    );
                }
            }
        }
        assert!(
            own >= 1,
            "{lock}: no crate of this repository's own was read"
        );
    }
}

#[test]
fn the_reader_tells_another_source_and_a_missing_fingerprint() {
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nsource = \"git+https://example.com/a#abc\"\n\n\
                [[package]]\nname = \"b\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n\
                [[package]]\nname = \"c\"\nversion = \"0.1.0\"\n";
    let read = packages(lock);
    assert_eq!(read.len(), 3);
    assert_eq!(read[0].1.as_deref(), Some("git+https://example.com/a#abc"));
    assert_eq!((read[1].1.as_deref(), read[1].2), (Some(CRATES_IO), false));
    assert_eq!(read[2].1, None);
}

#[test]
fn the_locks_and_the_workspace_manifest_are_code_owned() {
    let owners = std::fs::read_to_string(root().join(".github/CODEOWNERS")).unwrap();
    for path in [
        "/Cargo.toml",
        "/Cargo.lock",
        "/fuzz/Cargo.toml",
        "/fuzz/Cargo.lock",
    ] {
        assert!(
            owners
                .lines()
                .any(|l| l.split_whitespace().next() == Some(path) && l.contains('@')),
            "CODEOWNERS does not name {path}"
        );
    }
}
