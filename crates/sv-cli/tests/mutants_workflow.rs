//! The weekly run that changes the code deciding what a report concludes, one line at a time, to see whether a test
//! notices (backlog 0881; ADR-170): weekly and by hand, never on a pull request or a push, the owner's choice; a
//! pinned tool; a token that reads and nothing more; and a list that is red when a part of it is missing or a part
//! changed too few lines to have run. Since 28 December 2026 (backlog 0970) it takes in `sv-core`, applicability.rs,
//! `resolve`, and the seals, each a part with a floor of its own; since 30 December 2026 (backlog 0971), the code that
//! decides what ConfigVet concludes, and (backlog 0972) the rest of how a report is built.
//!
//! The last two are held by running the workflow's own scripts, with a stand-in for `cargo` that writes the files
//! `cargo mutants` writes and ends as it is told to. Nothing here runs `cargo mutants` or opens a connection.

#[cfg(unix)]
use std::path::Path;
use std::path::PathBuf;

#[cfg(unix)]
use sv_check::test_support::{Scratch, executable, scratch};

fn workflow() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/mutants.yml"),
    )
    .unwrap()
}

/// The lines of `text` from the line that is `key` (at the left margin) to the next line at the left margin,
/// trimmed, without comments and blank lines.
fn top_level_block<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    text.lines()
        .skip_while(|l| *l != key)
        .skip(1)
        .take_while(|l| l.is_empty() || l.starts_with([' ', '#']))
        .map(|l| l.split(" #").next().unwrap().trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// The script of the step named `name`: the lines under its `run: |`, with the script's own indentation taken off.
#[cfg(unix)]
fn script_of(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.trim_start().starts_with(&format!("- name: {name}")))
        .unwrap_or_else(|| panic!("the setup: no step named {name:?}"));
    let run = at
        + lines[at..]
            .iter()
            .position(|l| l.trim() == "run: |")
            .expect("the setup: the step has a script");
    let key_indent = lines[run].len() - lines[run].trim_start().len();
    let body: Vec<&str> = lines[run + 1..]
        .iter()
        .take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > key_indent)
        .copied()
        .collect();
    body.iter()
        .map(|l| l.get(key_indent + 2..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every part of the run, in the order the workflow names them: `status_of`, six parts of `av-record`, and, since
/// 28 December 2026 (backlog 0970), four parts of `sv-core`, three small pieces, and twelve parts of `sv-check`'s
/// seals; and since 30 December 2026 (backlog 0971), the code that decides what ConfigVet concludes,
/// and (backlog 0972) three parts of the rest of how a report is built.
const PARTS: [&str; 30] = [
    "status-of",
    "sv-report-1",
    "sv-report-2",
    "sv-report-3",
    "av-record-1",
    "av-record-2",
    "av-record-3",
    "av-record-4",
    "av-record-5",
    "av-record-6",
    "sv-core-1",
    "sv-core-2",
    "sv-core-3",
    "sv-core-4",
    "applicability",
    "resolve",
    "av-cli-seal",
    "cv-judges",
    "sv-check-seals-1",
    "sv-check-seals-2",
    "sv-check-seals-3",
    "sv-check-seals-4",
    "sv-check-seals-5",
    "sv-check-seals-6",
    "sv-check-seals-7",
    "sv-check-seals-8",
    "sv-check-seals-9",
    "sv-check-seals-10",
    "sv-check-seals-11",
    "sv-check-seals-12",
];

/// The words of `text` from just after `start` to `end`, whatever lines they are on, without commas and without
/// a shell's line-joining backslash.
fn words_between<'a>(text: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("the setup: no {start:?}"))
        + start.len();
    let to = from
        + text[from..]
            .find(end)
            .unwrap_or_else(|| panic!("the setup: no {end:?} after {start:?}"));
    text[from..to]
        .split([' ', '\n', ','])
        .filter(|w| !w.is_empty() && *w != "\\")
        .collect()
}

#[test]
fn it_runs_weekly_and_by_hand_and_never_on_a_pull_request_or_a_push() {
    let w = workflow();
    assert_eq!(
        top_level_block(&w, "on:"),
        ["schedule:", "- cron: '30 10 * * 1'", "workflow_dispatch:"],
        "what starts it is not a weekly schedule and a hand alone, as the owner chose on 26 December 2026"
    );
}

#[test]
fn its_token_only_reads_and_nothing_a_pull_request_wrote_reaches_a_script() {
    let w = workflow();
    assert_eq!(top_level_block(&w, "permissions:"), ["contents: read"]);
    assert_eq!(
        w.lines()
            .filter(|l| l.trim_start().starts_with("permissions:"))
            .count(),
        1,
        "a job gives itself permissions of its own"
    );
    assert!(w.contains("persist-credentials: false"));
    for never in ["secrets.", "github.token", "persist-credentials: true"] {
        assert!(!w.contains(never), "the workflow names {never:?}");
    }
    // Every `${{ }}` is one of these four, each set by the workflow's own text or by the runner. An event's
    // title, branch name, or description is none of them.
    let mut pieces = w.split("${{");
    let before = pieces.next().unwrap();
    assert!(
        !before.is_empty(),
        "the setup: the workflow's text was read"
    );
    let mut seen = 0;
    for piece in pieces {
        let inside = piece
            .split("}}")
            .next()
            .expect("the setup: it closes")
            .trim();
        assert!(
            ["matrix.part", "runner.temp", "!cancelled()"].contains(&inside),
            "the workflow reads ${{{{ {inside} }}}}"
        );
        seen += 1;
    }
    assert!(seen >= 5, "the setup: only {seen} expressions were found");
}

#[test]
fn the_tool_is_one_version_and_every_action_one_commit() {
    let w = workflow();
    let installs: Vec<&str> = w
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("cargo install") || l.contains("pip install"))
        .collect();
    // The other install is the one package two of `sv-check`'s tests need, each file of it pinned to its hash.
    assert_eq!(
        installs.len(),
        2,
        "the setup: the tool's install and one more: {installs:?}"
    );
    assert_eq!(
        installs[1],
        "run: python3 -m pip install --require-hashes -r tools/py7zr-requirements.txt"
    );
    let version = installs[0]
        .strip_prefix("run: cargo install cargo-mutants --locked --version ")
        .unwrap_or_else(|| panic!("not a locked install of one version: {}", installs[0]));
    assert!(
        version.split('.').count() == 3
            && version
                .split('.')
                .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
        "{version:?} is not an exact version"
    );
    let uses: Vec<&str> = w
        .lines()
        .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .collect();
    assert!(
        uses.len() >= 4,
        "the setup: only {} actions were found",
        uses.len()
    );
    for action in uses {
        let commit = action
            .split('@')
            .nth(1)
            .and_then(|c| c.split(' ').next())
            .unwrap_or("");
        assert!(
            commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
            "{action:?} is not pinned to a commit"
        );
    }
}

#[test]
fn the_list_waits_for_the_parts_the_jobs_run() {
    let w = workflow();
    let run = words_between(&w, "part: [", "]");
    let listed = words_between(&w, "for part in ", "; do");
    assert_eq!(run, listed, "the jobs' parts and the list's differ");
    assert_eq!(run, PARTS, "the parts are not the ones this test holds");
    // Six parts of `av-record`, four of `sv-core`, and twelve of `sv-check`'s seals, and the script deals each in
    // as many.
    assert_eq!(run.iter().filter(|p| p.starts_with("sv-core-")).count(), 4);
    assert!(w.contains("sv-core-[1-4])") && w.contains("- 1 ))/4\" --sharding round-robin"));
    assert_eq!(
        run.iter().filter(|p| p.starts_with("av-record-")).count(),
        6
    );
    assert_eq!(
        run.iter()
            .filter(|p| p.starts_with("sv-check-seals-"))
            .count(),
        12
    );
    assert_eq!(
        run.iter().filter(|p| p.starts_with("sv-report-")).count(),
        3
    );
    assert!(w.contains("sv-report-[1-3])") && w.contains("- 1 ))/3\" --sharding round-robin"));
    assert!(w.contains("av-record-[1-6])") && w.contains("- 1 ))/6\" --sharding round-robin"));
    assert!(
        w.contains("sv-check-seals-[1-9]|sv-check-seals-1[0-2])")
            && w.contains("- 1 ))/12\" --sharding round-robin")
    );
}

#[test]
fn what_the_tests_of_sv_check_need_is_installed_for_its_parts_before_a_line_is_changed() {
    let w = workflow();
    let lines: Vec<&str> = w.lines().map(str::trim).collect();
    let install = lines
        .iter()
        .position(|l| l.ends_with("--require-hashes -r tools/py7zr-requirements.txt"))
        .expect("the setup: the install");
    assert_eq!(
        lines[install - 1],
        "if: startsWith(matrix.part, 'sv-check-') || startsWith(matrix.part, 'sv-core-')",
        "the install is not for the parts that run the tests of sv-check, and those alone"
    );
    let change = lines
        .iter()
        .position(|l| l.starts_with("- name: Change each line of"))
        .expect("the setup: the step that changes lines");
    assert!(
        install < change,
        "the install comes after the lines are changed"
    );
}

/// The tool runs only the changed crate's tests before it starts, and `sv-core` has none. So the tests a change in
/// `sv-core` is tested by are run unchanged in a step of the workflow's own, or tests that already fail would be
/// read as every change caught; and the time one run may take is stated, or the tool reckons it from tests that
/// took no time and calls every change a run past its time (both seen in the trial of 28 December 2026).
#[test]
fn the_tests_that_hold_sv_core_are_run_unchanged_first_and_given_a_stated_time() {
    let w = workflow();
    let lines: Vec<&str> = w.lines().map(str::trim).collect();
    let step = lines
        .iter()
        .position(|l| l.starts_with("- name: Run the tests that hold sv-core"))
        .expect("the setup: the step");
    assert_eq!(lines[step + 1], "if: startsWith(matrix.part, 'sv-core-')");
    let unchanged = lines[step + 2]
        .strip_prefix("run: cargo test --locked ")
        .unwrap_or_else(|| panic!("not a locked run of the tests: {}", lines[step + 2]));
    let change = lines
        .iter()
        .position(|l| l.starts_with("- name: Change each line of"))
        .expect("the setup: the step that changes lines");
    let install = lines
        .iter()
        .position(|l| l.ends_with("--require-hashes -r tools/py7zr-requirements.txt"))
        .expect("the setup: the install");
    assert!(
        install < step && step < change,
        "the steps are out of order"
    );

    // The crates whose tests the tool is handed, other than `sv-core` itself, are the ones run unchanged.
    let asked = lines
        .iter()
        .find(|l| l.starts_with("set -- --package sv-core "))
        .expect("the setup: what the parts of sv-core ask for");
    let handed: Vec<&str> = asked
        .split(" --test-package ")
        .skip(1)
        .map(|p| p.split(' ').next().unwrap())
        .filter(|p| *p != "sv-core")
        .collect();
    assert_eq!(handed, ["sv-check", "sv-report"], "{asked}");
    let run_first: Vec<&str> = unchanged
        .split("--package ")
        .skip(1)
        .map(str::trim)
        .collect();
    assert_eq!(run_first, handed, "{unchanged}");
    assert!(
        w.contains("--timeout 1200 --shard \"$(( ${PART#sv-core-} - 1 ))/4\""),
        "the parts of sv-core state no time for a run of the tests"
    );
}

/// A folder to stand in for the runner's, with a `cargo` that writes `lists` (name, number of lines) under
/// `mutants.out` and ends with `status`.
#[cfg(unix)]
fn runner(lists: &[(&str, usize)], status: i32) -> Scratch {
    let dir = scratch("runner");
    std::fs::create_dir(dir.path().join("bin")).unwrap();
    let mut script = String::from("#!/bin/sh\nmkdir -p \"$RUNNER_TEMP/mutants.out\"\n");
    for (name, lines) in lists {
        script.push_str(&format!(
            "i=0; while [ $i -lt {lines} ]; do echo \"src/a.rs:$i:1: a change\"; i=$((i+1)); done \
             > \"$RUNNER_TEMP/mutants.out/{name}.txt\"\n"
        ));
    }
    script.push_str(&format!(
        "echo \"$@\" > \"$RUNNER_TEMP/asked.txt\"\nexit {status}\n"
    ));
    executable(&dir.path().join("bin/cargo"), &script);
    dir
}

/// Runs `script` as the runner does (`bash -e -o pipefail`) in `dir`, the stand-in `cargo` first on the path.
#[cfg(unix)]
fn run(dir: &Path, script: &str, part: &str) -> (bool, String) {
    let path = format!(
        "{}:{}",
        dir.join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let out = std::process::Command::new("bash")
        .args(["-e", "-o", "pipefail", "-c", script])
        .env("PATH", path)
        .env("RUNNER_TEMP", dir)
        .env("GITHUB_STEP_SUMMARY", dir.join("summary.md"))
        .env("PART", part)
        .output()
        .expect("the setup: bash runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr),
    )
}

#[cfg(unix)]
const CHANGE: &str = "Change each line of";

#[test]
#[cfg(unix)]
fn a_part_with_survivors_is_a_finished_run_and_asks_for_the_named_code() {
    let w = workflow();
    let script = script_of(&w, CHANGE);
    let dir = runner(&[("missed", 2), ("caught", 20), ("unviable", 1)], 2);
    let (ok, said) = run(dir.path(), &script, "status-of");
    assert!(ok, "{said}");
    let asked = std::fs::read_to_string(dir.path().join("asked.txt")).unwrap();
    assert!(
        asked.starts_with(
            "mutants --package sv-report --file crates/sv-report/src/lib.rs --re status_of --cargo-arg=--locked"
        ),
        "{asked}"
    );
    let part = dir.path().join("part");
    assert_eq!(
        std::fs::read_to_string(part.join("tried.txt"))
            .unwrap()
            .trim(),
        "23"
    );
    assert_eq!(
        std::fs::read_to_string(part.join("missed.txt"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    // A list the tool did not write is kept as an empty one, so the list job reads four files from every part.
    assert_eq!(
        std::fs::read_to_string(part.join("timeout.txt")).unwrap(),
        ""
    );
    assert!(
        std::fs::read_to_string(dir.path().join("summary.md"))
            .unwrap()
            .contains("status-of: 23 changed, 2 survived.")
    );

    // The third part of six is the tool's shard 2 of 6: it counts from 0.
    let dir = runner(&[("missed", 0), ("caught", 400)], 0);
    let (ok, said) = run(dir.path(), &script, "av-record-3");
    assert!(ok, "{said}");
    let asked = std::fs::read_to_string(dir.path().join("asked.txt")).unwrap();
    assert!(
        asked.starts_with("mutants --package av-record --shard 2/6 --sharding round-robin "),
        "{asked}"
    );
}

/// What each part added on 28 and 30 December 2026 asks the tool for, and the fewest changes it must find.
#[cfg(unix)]
const ADDED: [(&str, &str, usize); 11] = [
    // The first and the last of three are the tool's shards 0 and 2. `status_of` is in a part of its own.
    (
        "sv-report-1",
        "mutants --package sv-report --file crates/sv-report/src/lib.rs --exclude-re status_of \
         --shard 0/3 --sharding round-robin --cargo-arg=--locked",
        90,
    ),
    (
        "sv-report-3",
        "mutants --package sv-report --file crates/sv-report/src/lib.rs --exclude-re status_of \
         --shard 2/3 --sharding round-robin --cargo-arg=--locked",
        90,
    ),
    // The first and the last of four are the tool's shards 0 and 3: it counts from 0.
    (
        "sv-core-1",
        "mutants --package sv-core --test-package sv-core --test-package sv-check --test-package sv-report \
         --timeout 1200 --shard 0/4 --sharding round-robin --cargo-arg=--locked",
        10,
    ),
    (
        "sv-core-4",
        "mutants --package sv-core --test-package sv-core --test-package sv-check --test-package sv-report \
         --timeout 1200 --shard 3/4 --sharding round-robin --cargo-arg=--locked",
        10,
    ),
    (
        "applicability",
        "mutants --package sv-frameworks --file crates/sv-frameworks/src/applicability.rs --cargo-arg=--locked",
        25,
    ),
    (
        "resolve",
        "mutants --package sv-manifest --file crates/sv-manifest/src/lib.rs --re resolve --cargo-arg=--locked",
        8,
    ),
    (
        "av-cli-seal",
        "mutants --package av-cli --file crates/av-cli/src/seal.rs --cargo-arg=--locked",
        4,
    ),
    (
        "cv-judges",
        "mutants --package cv-rules --file crates/cv-rules/src/outcome.rs --package cv-live \
         --file crates/cv-live/src/judge.rs --file crates/cv-live/src/cloudflare_judge.rs \
         --file crates/cv-live/src/lib.rs --cargo-arg=--locked",
        60,
    ),
    // The first, the tenth, and the last of twelve are the tool's shards 0, 9, and 11: it counts from 0.
    (
        "sv-check-seals-1",
        "mutants --package sv-check --file crates/sv-check/src/seal.rs --file crates/sv-check/src/report_seal.rs \
         --file crates/sv-check/src/owner_seals.rs --shard 0/12 --sharding round-robin --cargo-arg=--locked",
        10,
    ),
    (
        "sv-check-seals-10",
        "mutants --package sv-check --file crates/sv-check/src/seal.rs --file crates/sv-check/src/report_seal.rs \
         --file crates/sv-check/src/owner_seals.rs --shard 9/12 --sharding round-robin --cargo-arg=--locked",
        10,
    ),
    (
        "sv-check-seals-12",
        "mutants --package sv-check --file crates/sv-check/src/seal.rs --file crates/sv-check/src/report_seal.rs \
         --file crates/sv-check/src/owner_seals.rs --shard 11/12 --sharding round-robin --cargo-arg=--locked",
        10,
    ),
];

#[test]
#[cfg(unix)]
fn each_added_part_asks_for_its_own_code_and_is_red_under_its_floor() {
    let w = workflow();
    let script = script_of(&w, CHANGE);
    for (part, asks, floor) in ADDED {
        // At its floor the part is a finished run, and asked for the code it is named for.
        let dir = runner(&[("missed", 1), ("caught", floor - 1)], 2);
        let (ok, said) = run(dir.path(), &script, part);
        assert!(ok, "{part}: {said}");
        let asked = std::fs::read_to_string(dir.path().join("asked.txt")).unwrap();
        assert!(asked.starts_with(&format!("{asks} ")), "{part}: {asked}");
        // One change under it, the filter no longer finds the code: red, and no result is kept.
        let dir = runner(&[("missed", 0), ("caught", floor - 1)], 0);
        let (ok, said) = run(dir.path(), &script, part);
        assert!(
            !ok && said.contains(&format!("fewer than its floor of {floor}")),
            "{part}: {said}"
        );
        assert!(!dir.path().join("part/tried.txt").exists(), "{part}");
    }
    // Every part of the seals has the one floor: the tool deals the changes evenly.
    for n in 1..=12 {
        let dir = runner(&[("missed", 0), ("caught", 9)], 0);
        let (ok, said) = run(dir.path(), &script, &format!("sv-check-seals-{n}"));
        assert!(
            !ok && said.contains("fewer than its floor of 10"),
            "part {n}: {said}"
        );
    }
}

/// A part of several files keeps above its floor when one of them is renamed, and would be green with that file's lines
/// no longer tried. So each file the workflow names has to be there, in the package named with it.
#[test]
fn every_file_the_parts_name_is_there() {
    let w = workflow();
    let words: Vec<&str> = w.split_whitespace().collect();
    let named: Vec<&str> = words
        .windows(2)
        .filter(|pair| pair[0] == "--file")
        .map(|pair| pair[1])
        .collect();
    assert!(named.len() >= 12, "the setup: only {named:?} were found");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in named {
        assert!(root.join(file).is_file(), "{file} is named and not there");
        let package = file.split('/').nth(1).unwrap();
        assert!(
            w.contains(&format!("--package {package} ")),
            "{file} is in {package}, which no part names"
        );
    }
}

#[test]
#[cfg(unix)]
fn a_part_that_could_not_do_its_work_is_red() {
    let w = workflow();
    let script = script_of(&w, CHANGE);
    // The setup: the same lists with a finished status pass, so each failure below is for its own reason.
    let enough = [("missed", 0), ("caught", 20)];
    let (ok, said) = run(runner(&enough, 0).path(), &script, "status-of");
    assert!(ok, "{said}");

    // The tests failed before any line was changed (the tool's status 4), or the tool itself failed.
    for (status, says) in [
        (4, "failed before any line was changed"),
        (1, "ended with status 1"),
        (101, "ended with status 101"),
    ] {
        let dir = runner(&enough, status);
        let (ok, said) = run(dir.path(), &script, "status-of");
        assert!(!ok && said.contains(says), "status {status}: {said}");
        assert!(!dir.path().join("part/tried.txt").exists());
    }
    // A filter that finds nothing: the tool ends with 0 and writes two empty lists, or a handful of lines.
    for lists in [
        &[("missed", 0), ("caught", 0)][..],
        &[("missed", 0), ("caught", 9)][..],
    ] {
        let dir = runner(lists, 0);
        let (ok, said) = run(dir.path(), &script, "status-of");
        assert!(
            !ok && said.contains("fewer than its floor of 10"),
            "{lists:?}: {said}"
        );
        assert!(!dir.path().join("part/tried.txt").exists());
    }
    let dir = runner(&[("missed", 0), ("caught", 299)], 0);
    let (ok, said) = run(dir.path(), &script, "av-record-1");
    assert!(
        !ok && said.contains("fewer than its floor of 300"),
        "{said}"
    );
    // A part nobody named, the tool's empty seventh shard among them, changes nothing and is red.
    for part in [
        "av-record-7",
        "av-record-0",
        "sv-report",
        "sv-check-seals-0",
        "sv-check-seals-13",
        "sv-check-seals-100",
        "sv-check",
        "sv-core",
        "sv-core-0",
        "sv-core-5",
    ] {
        let dir = runner(&enough, 0);
        let (ok, said) = run(dir.path(), &script, part);
        assert!(!ok && said.contains("No such part"), "{part}: {said}");
        assert!(
            !dir.path().join("asked.txt").exists(),
            "{part}: the tool was run"
        );
    }
}

/// Every part's result as the list job fetches them, `missed` survivors in each, without the parts in `leave_out`.
#[cfg(unix)]
fn fetched(missed: usize, leave_out: &[&str]) -> Scratch {
    let dir = scratch("fetched");
    for part in PARTS {
        if leave_out.contains(&part) {
            continue;
        }
        let at = dir
            .path()
            .join("parts")
            .join(format!("mutants-part-{part}"));
        std::fs::create_dir_all(&at).unwrap();
        let lines = |n: usize, what: &str| -> String {
            (0..n)
                .map(|i| format!("{part}.rs:{i}:1: {what}\n"))
                .collect()
        };
        std::fs::write(at.join("missed.txt"), lines(missed, "survived")).unwrap();
        std::fs::write(at.join("caught.txt"), lines(10, "caught")).unwrap();
        std::fs::write(at.join("timeout.txt"), "").unwrap();
        std::fs::write(at.join("unviable.txt"), lines(1, "unviable")).unwrap();
        std::fs::write(at.join("tried.txt"), format!("{}\n", missed + 11)).unwrap();
    }
    dir
}

/// The list job's two scripts, one after the other as the job runs them: whether the job is green, what it said,
/// and the summary it wrote.
#[cfg(unix)]
fn list(dir: &Path) -> (bool, String, String) {
    let w = workflow();
    let (listed, said) = run(dir, &script_of(&w, "List the survivors"), "");
    assert!(listed, "the list itself failed: {said}");
    let (green, said) = run(
        dir,
        &script_of(&w, "Red when a part's result is missing"),
        "",
    );
    let summary = std::fs::read_to_string(dir.join("summary.md")).unwrap();
    assert_eq!(
        summary,
        std::fs::read_to_string(dir.join("mutants/summary.md")).unwrap(),
        "the summary and the uploaded file differ"
    );
    (green, said, summary)
}

#[test]
#[cfg(unix)]
fn the_list_joins_every_part_and_survivors_do_not_make_it_red() {
    let dir = fetched(2, &[]);
    let (green, said, summary) = list(dir.path());
    assert!(green, "{said}");
    assert!(
        summary.starts_with("## Changed lines no test noticed: 60\n"),
        "{summary}"
    );
    assert!(
        // 30 parts, each with 2 survivors, 10 caught, and 1 that does not compile.
        summary.contains("390 changes were tried: 300 were caught by a test,")
            && summary.contains("60 survived")
            && summary.contains("and 30 did not compile"),
        "{summary}"
    );
    assert!(!summary.contains("not whole"));
    for part in PARTS {
        assert!(
            summary.contains(&format!("{part}.rs:1:1: survived")),
            "{part}"
        );
    }
    let kept = std::fs::read_to_string(dir.path().join("mutants/missed.txt")).unwrap();
    assert_eq!(kept.lines().count(), 60);

    // With nothing surviving, the list says none and shows no empty heading.
    let dir = fetched(0, &[]);
    let (green, _, summary) = list(dir.path());
    assert!(green);
    assert!(summary.starts_with("## Changed lines no test noticed: 0\n"));
    assert!(!summary.contains("### Survived"));
}

#[test]
#[cfg(unix)]
fn a_list_with_a_part_missing_says_so_and_is_red() {
    // The setup: with every part there, the same folder is green (the test above); here one, then all, are gone.
    let dir = fetched(2, &["av-record-4"]);
    let (green, said, summary) = list(dir.path());
    assert!(!green, "a list without one of its parts was green");
    assert!(
        said.contains("no result from av-record-4"),
        "the failure does not name the part: {said}"
    );
    assert!(
        summary.contains("**This list is not whole.** No result came from: av-record-4."),
        "{summary}"
    );
    // What did come is still listed, so a failed part does not hide the others' survivors.
    assert!(summary.starts_with("## Changed lines no test noticed: 58\n"));

    let dir = scratch("nothing-fetched");
    let (green, said, summary) = list(dir.path());
    assert!(
        !green && said.contains(&format!("no result from {}", PARTS.join(" "))),
        "{said}"
    );
    assert!(summary.contains("**This list is not whole.**"));
}
