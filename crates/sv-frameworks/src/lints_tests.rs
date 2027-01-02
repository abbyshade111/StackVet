//! Every crate's root refuses `unwrap()`, `dbg!`, `todo!`, and `unimplemented!` outside tests (the review of 23
//! December 2026). The refusal is a line at each root, so a new crate, or a root that loses the line, would go
//! unguarded without a word: this reads each root and fails when one does not say it.

use std::path::Path;

const REFUSED: [&str; 4] = [
    "clippy::unwrap_used",
    "clippy::dbg_macro",
    "clippy::todo",
    "clippy::unimplemented",
];

#[test]
fn every_crate_root_refuses_unwrap_and_its_kin_outside_tests() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut roots = Vec::new();
    for entry in std::fs::read_dir(crates).unwrap().flatten() {
        for name in ["lib.rs", "main.rs"] {
            let root = entry.path().join("src").join(name);
            if root.is_file() {
                roots.push(root);
            }
        }
    }
    assert!(
        roots.len() >= 15
            && roots
                .iter()
                .any(|r| r.ends_with("sv-frameworks/src/lib.rs")),
        "the setup: the crates' roots are found: {roots:?}"
    );
    for root in roots {
        let text = std::fs::read_to_string(&root).unwrap();
        // The attribute, however `cargo fmt` lays it out.
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let at = squeezed
            .find("#![cfg_attr(not(test),deny(")
            .unwrap_or_else(|| panic!("{} does not refuse them outside tests", root.display()));
        let end = squeezed[at..].find(")]").map_or(squeezed.len(), |n| at + n);
        for lint in REFUSED {
            assert!(
                squeezed[at..end].contains(lint),
                "{} does not refuse {lint}",
                root.display()
            );
        }
    }
}

/// Backlog 1101: a library gives what it has to say back to the program, and only the three programs speak to a person.
/// A line left in for finding a fault then does not build, instead of printing what a run was reading. `dbg!` was
/// refused already, and the line that got through was an `eprintln!`.
#[test]
fn a_crate_with_no_program_in_it_prints_nothing() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut libraries, mut programs) = (0, Vec::new());
    for (name, roots, src) in roots_by_crate() {
        if crates.join(&name).join("src").join("main.rs").is_file() {
            programs.push(name);
            continue;
        }
        libraries += 1;
        for root in roots {
            let at = root.find("#![cfg_attr(not(test),deny(").unwrap();
            let end = root[at..].find(")]").map_or(root.len(), |n| at + n);
            for lint in ["clippy::print_stderr", "clippy::print_stdout"] {
                assert!(
                    root[at..end].contains(lint),
                    "{} does not refuse {lint}",
                    src.display()
                );
            }
        }
    }
    assert!(libraries >= 11, "the setup: the libraries are found");
    assert_eq!(programs, ["av-cli", "cv-cli", "sv-cli"]);
}

/// The crates, and the files of others, that read text somebody else wrote and take nothing by its position in it
/// (backlog 0883). Each was gone through place by place; one added here is another gone through, and none comes off.
const NOTHING_BY_POSITION: [&str; 8] = [
    "cv-rules/src/lib.rs",
    "sv-core/src/lib.rs",
    "sv-manifest/src/lib.rs",
    "sv-scan/src/lib.rs",
    "sv-yaml/src/lib.rs",
    "av-record/src/passthrough.rs",
    "av-record/src/proxy_seen.rs",
    "av-record/src/transcript.rs",
];

#[test]
fn what_reads_outside_text_takes_nothing_by_its_position() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for file in NOTHING_BY_POSITION {
        let text = std::fs::read_to_string(crates.join(file)).unwrap();
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let at = squeezed
            .find("#![cfg_attr(not(test),deny(")
            .unwrap_or_else(|| panic!("{file} refuses nothing outside tests"));
        let end = squeezed[at..].find(")]").map_or(squeezed.len(), |n| at + n);
        for lint in ["clippy::indexing_slicing", "clippy::string_slice"] {
            assert!(
                squeezed[at..end].contains(lint),
                "{file} does not refuse {lint}"
            );
        }
    }
}

/// The crates that call the operating system directly, each with what for. Every other crate forbids `unsafe`.
const KEEPS_UNSAFE: [(&str, &str); 4] = [
    ("sv-run", "ending a process group, and Windows job objects"),
    (
        "av-record",
        "turning the terminal's echo off for a typed passphrase",
    ),
    (
        "sv-cli",
        "asking what standard output is, and dropping typed-ahead input",
    ),
    (
        "sv-frameworks",
        "registering the removal of scratch folders at exit",
    ),
];

/// Each crate's name with the text of its roots, white space taken out.
fn roots_by_crate() -> Vec<(String, Vec<String>, std::path::PathBuf)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(crates).unwrap().flatten() {
        let mut roots = Vec::new();
        for name in ["lib.rs", "main.rs"] {
            if let Ok(text) = std::fs::read_to_string(entry.path().join("src").join(name)) {
                roots.push(text.chars().filter(|c| !c.is_whitespace()).collect());
            }
        }
        if !roots.is_empty() {
            found.push((
                entry.file_name().to_string_lossy().into_owned(),
                roots,
                entry.path().join("src"),
            ));
        }
    }
    found.sort();
    found
}

/// Whether any Rust file under `dir` that is not a test's has an `unsafe` block or declaration.
fn has_unsafe(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return has_unsafe(&path);
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name.ends_with("tests.rs") {
            return false;
        }
        std::fs::read_to_string(&path).unwrap().lines().any(|line| {
            let line = line.trim_start();
            !line.starts_with("//") && (line.contains("unsafe {") || line.contains("unsafe extern"))
        })
    })
}

/// Backlog 0925: a crate either forbids `unsafe`, so none can be added to it without a build error, or is one of
/// the four named above, and those say why each `unsafe` block is sound.
#[test]
fn every_crate_forbids_unsafe_code_or_is_named_as_one_that_calls_the_system() {
    let crates = roots_by_crate();
    assert!(
        crates.len() >= 14 && crates.iter().any(|(name, ..)| name == "sv-yaml"),
        "the setup: the crates are found: {}",
        crates.len()
    );
    let mut kept = 0;
    for (name, roots, src) in &crates {
        let keeps = KEEPS_UNSAFE.iter().find(|(krate, _)| krate == name);
        for root in roots {
            let forbids = root.contains("#![forbid(unsafe_code)]")
                || root.contains("#![cfg_attr(not(test),forbid(unsafe_code))]");
            match keeps {
                None => assert!(
                    forbids,
                    "{name} does not forbid unsafe code. Add `#![forbid(unsafe_code)]` to its root, or name it in \
                     KEEPS_UNSAFE with what it calls the system for"
                ),
                Some(_) => {
                    assert!(
                        !forbids,
                        "{name} forbids unsafe code and is named as keeping it"
                    );
                    assert!(
                        root.contains("clippy::undocumented_unsafe_blocks"),
                        "{name} keeps unsafe code and does not refuse a block that does not say why it is sound"
                    );
                }
            }
        }
        if let Some((_, what_for)) = keeps {
            kept += 1;
            // The list does not go stale: a crate whose last system call is gone takes the forbid line.
            assert!(
                has_unsafe(src),
                "{name} is named as keeping unsafe code ({what_for}) and has none: forbid it there too"
            );
        }
    }
    assert_eq!(
        kept,
        KEEPS_UNSAFE.len(),
        "a crate named in KEEPS_UNSAFE was not found"
    );
}

#[test]
fn a_line_of_unsafe_is_seen_and_a_comment_or_a_test_file_is_not() {
    let dir = crate::scratch::Scratch::new(format!("sv-lints-unsafe-{}", std::process::id()));
    std::fs::write(dir.join("a.rs"), "// unsafe { nothing }\nfn f() {}\n").unwrap();
    std::fs::write(dir.join("a_tests.rs"), "fn t() { unsafe { g() } }\n").unwrap();
    assert!(!has_unsafe(&dir));
    std::fs::create_dir_all(dir.join("deeper")).unwrap();
    std::fs::write(
        dir.join("deeper").join("b.rs"),
        "fn f() {\n    unsafe { g() };\n}\n",
    )
    .unwrap();
    assert!(has_unsafe(&dir));
}
