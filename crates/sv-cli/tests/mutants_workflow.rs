//! The weekly run that changes the code deciding what a report concludes, one line at a time, to see whether a test
//! notices (backlog 0881; ADR-170): weekly and by hand, never on a pull request or a push, the owner's choice; a
//! pinned tool; a token that reads and nothing more; and a list that is red when a part of it is missing or a part
//! changed too few lines to have run.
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
        .filter(|l| l.contains("cargo install"))
        .collect();
    assert_eq!(installs.len(), 1, "{installs:?}");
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
    let matrix = w
        .lines()
        .find_map(|l| l.trim().strip_prefix("part: ["))
        .expect("the setup: the jobs' parts")
        .trim_end_matches(']');
    let run: Vec<&str> = matrix.split(", ").collect();
    let listed: Vec<&str> = w
        .lines()
        .find_map(|l| l.trim().strip_prefix("for part in "))
        .expect("the setup: the list's parts")
        .trim_end_matches("; do")
        .split(' ')
        .collect();
    assert_eq!(run, listed);
    assert_eq!(run.len(), 7, "{run:?}");
    // Six parts of `av-record`, and the script deals it in six.
    assert_eq!(
        run.iter().filter(|p| p.starts_with("av-record-")).count(),
        6
    );
    assert!(w.contains("av-record-[1-6])") && w.contains("- 1 ))/6\" --sharding round-robin"));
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
    for part in ["av-record-7", "av-record-0", "sv-report"] {
        let dir = runner(&enough, 0);
        let (ok, said) = run(dir.path(), &script, part);
        assert!(!ok && said.contains("No such part"), "{part}: {said}");
        assert!(
            !dir.path().join("asked.txt").exists(),
            "{part}: the tool was run"
        );
    }
}

/// Seven parts' results as the list job fetches them, `missed` survivors in each, without the parts in `leave_out`.
#[cfg(unix)]
fn fetched(missed: usize, leave_out: &[&str]) -> Scratch {
    let dir = scratch("fetched");
    for part in [
        "status-of",
        "av-record-1",
        "av-record-2",
        "av-record-3",
        "av-record-4",
        "av-record-5",
        "av-record-6",
    ] {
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
        summary.starts_with("## Changed lines no test noticed: 14\n"),
        "{summary}"
    );
    assert!(
        summary.contains("91 changes were tried: 70 were caught by a test,")
            && summary.contains("14 survived")
            && summary.contains("and 7 did not compile"),
        "{summary}"
    );
    assert!(!summary.contains("not whole"));
    for part in ["status-of", "av-record-1", "av-record-6"] {
        assert!(
            summary.contains(&format!("{part}.rs:1:1: survived")),
            "{part}"
        );
    }
    let kept = std::fs::read_to_string(dir.path().join("mutants/missed.txt")).unwrap();
    assert_eq!(kept.lines().count(), 14);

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
    assert!(summary.starts_with("## Changed lines no test noticed: 12\n"));

    let dir = scratch("nothing-fetched");
    let (green, said, summary) = list(dir.path());
    assert!(!green && said.contains("status-of av-record-1"), "{said}");
    assert!(summary.contains("**This list is not whole.**"));
}
