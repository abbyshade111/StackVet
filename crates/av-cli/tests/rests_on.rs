//! What AgentVet rests on in `sv-check` (backlog 0792; ADR-159, Later, 11 December 2026). The decision of
//! 21 November 2026 was that AgentVet would rest "never on `sv-check`'s checks", and the code could not do that
//! yet: the rules that cut a key out of text, git read safely, the bill of materials, and the owner's key all live
//! in `sv-check`. Until they are moved below it, this holds the next best thing: the parts AgentVet's two crates
//! name are a short list, written here, and none of them is one of `sv`'s checks. A new name fails this test, so
//! coming to rest on more of `sv-check` is something done on purpose, with the list and the record changed.
//!
//! What this cannot show: that a part on the list never changes. A change to the secrets rules still changes what
//! `av` cuts out of a command. It shows only which parts those are.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The parts of `sv-check` the two crates' own code may name, and what each is used for.
const THE_PROGRAM_USES: [(&str, &str); 10] = [
    (
        "Finding",
        "the shape of a finding, as the build-loop record and the bill-of-materials reader hold one",
    ),
    (
        "git",
        "git read with the settings that keep a repository's own configuration from running anything",
    ),
    (
        "owner_seals",
        "every seal in stackvet.toml, checked over its entry's fields as `sv report` checks it, to tell an entry the \
         owner sealed and the tool only committed from one the tool wrote in their name (backlog 0839)",
    ),
    (
        "report_seal",
        "the seal on a report folder, made and checked as sv's and cv's are, for `av report --out` and `av verify` \
         (backlog 0783)",
    ),
    (
        "review",
        "the fingerprint of a file and the owner's set-asides, read to tell a finding apart",
    ),
    (
        "sbom",
        "the bill of materials, read to say which packages a tool added",
    ),
    (
        "seal",
        "what checks a signature, and names the app it was made for",
    ),
    (
        "secrets",
        "the rules that cut a key out of a command or a sentence before it is kept or shown",
    ),
    (
        "signed",
        "the owner's signing key, which `av checkpoint` signs with and never makes",
    ),
    (
        "text",
        "cutting a long piece of text short and saying how much was cut",
    ),
];

/// What only the tests of the two crates may name besides: the other parts of a finding, to build one; the
/// scratch folders `sv-check`'s own tests use; and `sv`'s own code rules, which the standing set of sessions runs on
/// a real file to make the build-loop record a check would have written, since a fingerprint typed into a test
/// would match no line (backlog 0784, its sixth step). `av` itself runs none of them.
const TESTS_ALSO_USE: [&str; 6] = [
    "Confidence",
    "Location",
    "Severity",
    "ast",
    "finding",
    "test_support",
];

/// Every part of `sv-check` that `source` names: the first name after `sv_check::`, or each first name in a group.
fn named(source: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = source;
    while let Some(at) = rest.find("sv_check::") {
        rest = &rest[at + "sv_check::".len()..];
        let first = |path: &str| -> String {
            path.trim()
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        };
        if let Some(group) = rest.strip_prefix('{') {
            // A group may hold groups of its own: read to the brace that closes this one, and split at its top level.
            let (mut depth, mut item) = (1usize, String::new());
            for c in group.chars() {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth == 0 || (depth == 1 && c == ',') {
                    found.insert(first(&item));
                    item.clear();
                    if depth == 0 {
                        break;
                    }
                } else {
                    item.push(c);
                }
            }
        } else {
            found.insert(first(rest));
        }
    }
    found.remove("");
    found
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Whether a file is a test's: under a `tests` folder, or named as this workspace names a module's tests.
fn is_a_test(path: &Path) -> bool {
    let name = path.file_name().unwrap().to_string_lossy();
    name == "tests.rs"
        || name.ends_with("_tests.rs")
        || path.components().any(|c| c.as_os_str() == "tests")
}

#[test]
fn the_reader_of_names_finds_each_first_name_alone_or_in_a_group() {
    let names = |source: &str| named(source).into_iter().collect::<Vec<_>>().join(" ");
    assert_eq!(
        names("let r = sv_check::secrets::SecretRules::shared();"),
        "secrets"
    );
    assert_eq!(names("use sv_check::Finding;"), "Finding");
    assert_eq!(
        names("use sv_check::{Confidence, Finding};"),
        "Confidence Finding"
    );
    assert_eq!(
        names("use sv_check::{\n    ast::{Tree, walk},\n    seal::Checker,\n    signed,\n};"),
        "ast seal signed"
    );
    assert_eq!(
        names("sv_check::git::changes(a); sv_check::text::cut_with_count(b)"),
        "git text"
    );
    assert_eq!(
        names("nothing of it here, and sv_checks::other is another crate"),
        ""
    );
}

#[test]
fn agentvet_names_only_the_listed_parts_of_sv_check_and_none_of_its_checks() {
    let av_cli = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for folder in [
        av_cli.join("src"),
        av_cli.join("tests"),
        av_cli.join("../av-record/src"),
    ] {
        rust_files(&folder, &mut files);
    }
    let this_file = Path::new(file!()).file_name().unwrap();
    let (mut program, mut tests): (BTreeMap<String, String>, BTreeMap<String, String>) =
        Default::default();
    for path in &files {
        // This file names parts of `sv-check` to test its own reader.
        if path.file_name() == Some(this_file) {
            continue;
        }
        let said = path
            .strip_prefix(av_cli.join(".."))
            .unwrap_or(path)
            .display()
            .to_string();
        let into = if is_a_test(path) {
            &mut tests
        } else {
            &mut program
        };
        for name in named(&std::fs::read_to_string(path).unwrap()) {
            into.entry(name).or_insert_with(|| said.clone());
        }
    }
    // The setup: the search found the files and the names, so an empty answer is not a search that read nothing.
    assert!(files.len() > 60, "only {} files were read", files.len());
    assert!(
        program.contains_key("secrets") && tests.contains_key("secrets"),
        "{program:?} {tests:?}"
    );

    let listed: BTreeSet<&str> = THE_PROGRAM_USES.iter().map(|(name, _)| *name).collect();
    for (name, file) in &program {
        assert!(
            listed.contains(name.as_str()),
            "{file} names sv_check::{name}, which is not on the list of what AgentVet rests on. Resting on more of \
             sv-check is a decision (ADR-159; backlog 0792): add it to the list here with what it is for, and say \
             so in the record."
        );
    }
    for (name, file) in &tests {
        assert!(
            listed.contains(name.as_str()) || TESTS_ALSO_USE.contains(&name.as_str()),
            "{file}, a test, names sv_check::{name}, which is on neither list here"
        );
    }
    // A name nothing uses any more comes off the list, so the list stays what is true.
    for name in &listed {
        assert!(
            program.contains_key(*name),
            "nothing in AgentVet's own code names sv_check::{name} now: take it off the list"
        );
    }
    for name in TESTS_ALSO_USE {
        assert!(
            tests.contains_key(name) && !program.contains_key(name),
            "sv_check::{name} is listed as a name only tests use: it is used by no test now, or by the program too"
        );
    }
    // And every use is said for.
    for (name, what_for) in THE_PROGRAM_USES {
        assert!(
            what_for.len() > 20,
            "{name} is listed with no word on what it is for"
        );
    }
}
