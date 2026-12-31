//! `tools/local_tests.py`, which lists the tests to run on the Mac before a push (backlog 1087; ADR-051, Later, 31
//! December 2026). GitHub runs the full suite whatever it says, so a test it leaves out is found there and not lost. But
//! a list that is quietly too short looks the same as a good one, so what it leaves out is held here.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

const SLOW: [&str; 5] = [
    "docs_page",
    "docs_page_tabs",
    "hostile_folders",
    "one_protection_out",
    "started_apps",
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(args: &[&str]) -> (String, String) {
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo().join("tools/local_tests.py"))
        .args(args)
        .output()
        .expect("python3 runs");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{args:?}: {said}");
    (String::from_utf8_lossy(&out.stdout).into_owned(), said)
}

/// What the tool lists for these changed files: the crates tested whole, and the test programs named one by one.
struct Listed {
    whole: BTreeSet<String>,
    programs: BTreeSet<(String, String)>,
    /// Unit tests asked for by name, with their crate.
    units: BTreeSet<(String, String)>,
    said: String,
}

impl Listed {
    fn has(&self, name: &str) -> bool {
        self.whole.contains("sv-cli") || self.programs.contains(&("sv-cli".into(), name.into()))
    }
}

fn listed(changed: &[&str]) -> Listed {
    let (commands, said) = run(&[&["--files"], changed].concat());
    let mut out = Listed {
        whole: BTreeSet::new(),
        programs: BTreeSet::new(),
        units: BTreeSet::new(),
        said,
    };
    for line in commands.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        assert_eq!(words[..3], ["cargo", "test", "--no-fail-fast"], "{line}");
        let after = |option: &str| -> Vec<String> {
            words
                .windows(2)
                .filter(|w| w[0] == option)
                .map(|w| w[1].to_owned())
                .collect()
        };
        let (crates, tests) = (after("-p"), after("--test"));
        assert!(!crates.is_empty(), "{line}");
        if let Some((_, names)) = line.split_once(" --lib -- ") {
            let named = names.split(' ').map(|n| (crates[0].clone(), n.to_owned()));
            out.units.extend(named);
        } else if tests.is_empty() && !line.ends_with("--doc") {
            out.whole.extend(crates);
        } else {
            out.programs
                .extend(tests.into_iter().map(|t| (crates[0].clone(), t)));
        }
    }
    out
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// Every crate, by its folder.
fn crates() -> BTreeSet<String> {
    let found: BTreeSet<String> = std::fs::read_dir(repo().join("crates"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("Cargo.toml").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(found.len() > 10, "the setup: the crates were found");
    found
}

/// Every one of `sv-cli`'s test programs, as the tool that deals them to GitHub's jobs names them.
fn programs() -> BTreeSet<String> {
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo().join("tools/ci_shards.py"))
        .arg("list")
        .output()
        .unwrap();
    let found: BTreeSet<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    assert!(found.len() > 300, "the setup: the programs were found");
    found
}

#[test]
fn the_tool_passes_its_own_checks() {
    assert!(
        run(&["--self-test"])
            .0
            .contains("local_tests self-test: ok")
    );
}

#[test]
fn a_crates_change_lists_the_crates_that_need_it_and_the_tests_that_read_the_code() {
    let rules = listed(&["crates/cv-rules/src/rules.rs"]);
    assert_eq!(rules.whole, set(&["cv-cli", "cv-live", "cv-rules"]));
    // These read every crate's source, which no dependency says. They reach it in different ways: by the folder above
    // their own crate's, or by the repository's root.
    for reader in [
        "left_out_kinds",
        "no_transcript",
        "sv_started_with_its_own_home",
        "decision_records",
    ] {
        assert!(rules.has(reader), "{reader} is not listed");
    }
    for (name, reader) in [
        ("sv-frameworks", "one_real_place"),
        ("av-record", "one_shell_reader"),
    ] {
        assert!(
            rules.programs.contains(&(name.into(), reader.into())),
            "{reader} is not listed"
        );
    }
    // And some unit tests do, which run only with their own crate's unless they are asked for by name.
    for (name, file) in [
        ("sv-check", "src/test_support/absent_tests.rs"),
        ("sv-frameworks", "src/lints_tests.rs"),
        ("sv-frameworks", "src/must_use_tests.rs"),
    ] {
        let code = std::fs::read_to_string(repo().join("crates").join(name).join(file)).unwrap();
        let mut held = 0;
        for after in code.split("#[test]\n").skip(1) {
            let test = after
                .split_once("fn ")
                .unwrap()
                .1
                .split_once('(')
                .unwrap()
                .0;
            assert!(
                rules.units.contains(&(name.into(), test.into())),
                "{name}'s {test} is not listed: {:?}",
                rules.units
            );
            held += 1;
        }
        assert!(held > 0, "the setup: {file} has tests");
    }
    for name in SLOW {
        assert!(!rules.has(name), "{name} is listed");
        assert!(rules.said.contains(name), "{name} is left out unsaid");
    }
    // Through another crate: `sv-core` is needed by crates that are needed in turn.
    let core = listed(&["crates/sv-core/src/lib.rs"]);
    for name in ["sv-check", "sv-run", "cv-cli", "av-cli"] {
        assert!(core.whole.contains(name), "{name} is not listed");
    }
}

#[test]
fn with_everything_reached_only_the_slow_five_are_left_out() {
    // The lock file, a file no rule places, and a rule's data each reach every crate.
    for changed in ["Cargo.lock", "something-new/x.y", "data/ast-rules.json"] {
        let all = listed(&[changed]);
        let mut others = crates();
        others.remove("sv-cli");
        assert_eq!(all.whole, others, "{changed}");
        let named: BTreeSet<String> = all.programs.iter().map(|(_, t)| t.clone()).collect();
        let left: BTreeSet<String> = programs().difference(&named).cloned().collect();
        assert_eq!(left, set(&SLOW), "{changed}");
        assert!(all.programs.iter().all(|(c, _)| c == "sv-cli"), "{changed}");
    }
}

#[test]
fn a_document_lists_its_readers_and_a_crate_whose_unit_tests_read_it() {
    let record = listed(&["docs/adr/ADR-051.md"]);
    assert_eq!(record.whole, set(&[]));
    assert!(record.has("decision_records"));
    assert_eq!(record.units, BTreeSet::new(), "no code changed");
    // `sv-report`'s unit tests read the mark in `docs/brand`, and `sv-run`'s read `rust.yml`.
    let brand = listed(&["docs/brand/new.svg"]);
    assert_eq!(brand.whole, set(&["sv-report"]));
    let workflow = listed(&[".github/workflows/rust.yml"]);
    assert!(workflow.whole.contains("sv-run"));
    assert!(workflow.has("publish_tries_again"));
}

#[test]
fn a_test_file_lists_itself_and_a_file_tests_share_lists_the_crate() {
    // One that is listed for no other reason.
    let itself = ("cv-cli".to_owned(), "mcp".to_owned());
    let other = listed(&["docs/adr/ADR-051.md"]);
    assert!(!other.programs.contains(&itself), "the setup");
    let one = listed(&["crates/cv-cli/tests/mcp.rs"]);
    assert_eq!(one.whole, set(&[]));
    assert!(one.programs.contains(&itself));
    // A part of a program made of several files.
    let part = listed(&["crates/cv-cli/tests/one_unsafe_setting/samples.rs"]);
    assert_eq!(part.whole, set(&[]));
    assert!(
        part.programs
            .contains(&("cv-cli".into(), "one_unsafe_setting".into()))
    );
    let shared = listed(&["crates/sv-scan/tests/fixtures/new.txt"]);
    assert_eq!(shared.whole, set(&["sv-scan"]));
}

#[test]
fn a_slow_test_is_listed_when_what_it_tests_changed() {
    for (changed, names) in [
        ("tools/docs_page.py", &["docs_page", "docs_page_tabs"][..]),
        ("crates/sv-scan/src/lib.rs", &["hostile_folders"]),
        (
            "examples/notes-with-users/app.py",
            &["one_protection_out", "started_apps"],
        ),
        (
            "crates/sv-check/src/signed_in/mod.rs",
            &["one_protection_out", "started_apps"],
        ),
        ("crates/sv-cli/tests/docs_page.rs", &["docs_page"]),
        (
            "crates/sv-cli/tests/started_apps/seen_record.rs",
            &["started_apps"],
        ),
    ] {
        assert!(repo().join(changed).is_file(), "the setup: {changed}");
        let all = listed(&[changed]);
        for name in SLOW {
            assert_eq!(all.has(name), names.contains(&name), "{changed}: {name}");
        }
    }
}

#[test]
fn a_change_to_the_test_tools_or_to_docker_gets_the_full_suite() {
    for changed in [
        ".cargo/config.toml",
        "crates/sv-check/src/test_support.rs",
        "crates/sv-run/src/docker.rs",
    ] {
        assert!(repo().join(changed).is_file(), "the setup: {changed}");
        let all = listed(&["docs/BACKLOG.md", changed]);
        assert_eq!(all.whole, crates(), "{changed}");
        assert!(all.said.contains("This is the full suite"), "{}", all.said);
        assert!(!all.said.contains("Left to GitHub"), "{}", all.said);
    }
}

#[test]
fn it_says_which_tests_start_containers() {
    let run = listed(&["crates/sv-run/src/services.rs"]).said;
    let line = run
        .lines()
        .find(|l| l.contains("start containers"))
        .expect("a line that says so");
    for name in ["fence", "services", "started_apps"] {
        assert!(line.contains(name), "{name}: {line}");
    }
}

#[test]
fn it_sees_what_is_committed_what_is_not_and_what_is_new() {
    let dir = sv_check::test_support::scratch("sv-local-tests");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir.path())
            .output();
        out.is_ok_and(|o| o.status.success())
    };
    if !git(&["init", "-q", "-b", "main"]) {
        sv_check::test_support::git_may_be_absent();
        eprintln!("no git here, so this did not run");
        return;
    }
    let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
    for name in ["committed", "edited", "same", "gone", ".gitignore"] {
        write(name, "ignored\n");
    }
    assert!(git(&["add", "-A"]) && git(&["commit", "-qm", "one"]));
    assert!(git(&["checkout", "-qb", "work"]));
    write("committed", "2");
    std::fs::remove_file(dir.path().join("gone")).unwrap();
    assert!(git(&["commit", "-qam", "two"]));
    // `main` moves on after the branch left it, which is no change of the branch's.
    assert!(git(&["checkout", "-q", "main"]));
    write("theirs", "3");
    assert!(git(&["add", "-A"]) && git(&["commit", "-qm", "three"]));
    assert!(git(&["checkout", "-q", "work"]));
    write("edited", "4");
    write("new é", "5");
    write("ignored", "6");
    let ask = "import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); import local_tests; \
               local_tests.ROOT = Path(sys.argv[2]); \
               sys.stdout.buffer.write('|'.join(local_tests.changed_since('main')).encode())";
    let out = Command::new("python3")
        .args(["-B", "-c", ask])
        .arg(repo().join("tools"))
        .arg(dir.path())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "committed|edited|gone|new é",
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
