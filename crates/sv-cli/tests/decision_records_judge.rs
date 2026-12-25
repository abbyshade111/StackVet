//! The required "Decision records" check judges a pull request with `main`'s copy of its workflow and scripts, not
//! the pull request's own (backlog 0916; ADR-061 and ADR-158, Later, 25 December 2026).
//!
//! Started by `pull_request`, GitHub takes the workflow file and the files on disk from the pull request, so a pull
//! request that weakened `tools/cloud_session_check.py` was judged by the weakened script. Started by
//! `pull_request_target`, GitHub takes the workflow file from the default branch, and the job runs that branch's
//! scripts on the pull request's commits, read as data. That trigger is the dangerous one when a job runs a pull
//! request's code, so the first tests hold the workflow to never putting that code on disk; the last one is the hole
//! itself, tried through a real repository.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn workflow() -> String {
    std::fs::read_to_string(root().join(".github/workflows/decision-records.yml")).unwrap()
}

/// The workflow's lines that are not comments, each with its line number.
fn lines(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(n, line)| (n + 1, line))
        .filter(|(_, line)| !line.trim_start().starts_with('#'))
        .collect()
}

/// The `on:` block: from its line to the next line at the left margin.
fn on_block(text: &str) -> String {
    let mut inside = false;
    let mut out = String::new();
    for (_, line) in lines(text) {
        if line == "on:" {
            inside = true;
        } else if inside && !line.is_empty() && !line.starts_with(' ') {
            break;
        } else if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[test]
fn mains_copy_of_the_workflow_is_the_one_github_starts() {
    let on = on_block(&workflow());
    assert!(
        on.contains("  pull_request_target:\n    types: [opened, edited, synchronize, reopened]\n"),
        "the check is not started by pull_request_target, for the four kinds of event it answers:\n{on}"
    );
}

#[test]
fn no_other_trigger_starts_the_check() {
    // Started by `pull_request`, GitHub takes this file and the scripts from the pull request, and that run reports
    // a check of the same name that the pull request's own copy decides (backlog 0916, part 3).
    let on = on_block(&workflow());
    let triggers: Vec<&str> = on.lines().filter(|line| !line.trim().is_empty()).collect();
    assert_eq!(
        triggers,
        [
            "  pull_request_target:",
            "    types: [opened, edited, synchronize, reopened]"
        ],
        "the check answers a trigger other than pull_request_target"
    );
}

#[test]
fn the_weekly_check_watches_this_workflow_and_its_trigger() {
    // While no policy allows the trigger, a pull request that adds a job of the same name passes the required check
    // (backlog 0918). `tools/rulesets_check.py` says when the newest run was stopped at startup; its own test holds
    // how it decides, and this holds that it watches the file and the trigger that are really here.
    let script = std::fs::read_to_string(root().join("tools/rulesets_check.py")).unwrap();
    assert!(
        script.contains(
            r#"WATCHED = {"repo": "abbyshade111/StackVet", "workflow": "decision-records.yml", "event": "pull_request_target"}"#
        ),
        "the weekly check does not name this workflow and its trigger"
    );
    assert!(
        script.contains(
            "blocked, missed = trigger_state(fetch(watched).get(\"workflow_runs\") or [])"
        ) && script.contains("differences += [blocked] if blocked else []"),
        "the weekly check does not count a run stopped at startup as a difference"
    );
    assert!(on_block(&workflow()).contains("  pull_request_target:\n"));
}

#[test]
fn the_checkout_names_no_commit_so_the_files_on_disk_are_mains() {
    let text = workflow();
    let kept = lines(&text);
    // The setup: one step uses somebody else's code, and it is the checkout.
    let uses: Vec<&str> = kept
        .iter()
        .filter(|(_, l)| l.contains("uses:"))
        .map(|(_, l)| l.trim())
        .collect();
    assert_eq!(uses.len(), 1, "{uses:?}");
    assert!(uses[0].starts_with("- uses: actions/checkout@"), "{uses:?}");
    // The checkout's own settings: the two this file has always had, and nothing that names a commit or a repository.
    let at = kept.iter().position(|(_, l)| l.contains("uses:")).unwrap();
    let with: Vec<&str> = kept[at + 1..]
        .iter()
        .map(|(_, l)| *l)
        .take_while(|l| !l.trim_start().starts_with("- "))
        .map(str::trim)
        .collect();
    assert_eq!(
        with,
        ["with:", "persist-credentials: false", "fetch-depth: 0"],
        "a `ref:` or a `repository:` here would put the pull request's files on disk"
    );
}

#[test]
fn the_pull_requests_commit_is_fetched_and_read_and_never_checked_out() {
    let text = workflow();
    let kept = lines(&text);
    // Every `git` command in the workflow's own scripts is a fetch or a look at whether a commit is there. Anything
    // else (`checkout`, `switch`, `merge`, `worktree`, `restore`, `reset`, `archive`) could put the pull request's
    // files where a later step runs them.
    let mut fetches = 0;
    let mut looks = 0;
    for (n, line) in &kept {
        let line = line.trim();
        if !line.starts_with("git ") {
            assert!(
                !line.contains(" git ") && !line.contains("gh pr"),
                "line {n}: a git or gh command this test does not read: {line}"
            );
            continue;
        }
        if line.starts_with("git cat-file -e ") {
            looks += 1;
        } else if line.starts_with("git -c \"http.https://github.com/.extraheader=")
            && line.ends_with(" fetch --no-tags origin \"$BASE_SHA\" \"$HEAD_SHA\"")
        {
            fetches += 1;
        } else {
            panic!("line {n}: a git command that is neither the fetch nor a look: {line}");
        }
    }
    assert_eq!(
        (fetches, looks),
        (1, 2),
        "the setup: one fetch, and a look at each of the two commits"
    );
    // The pull request is named only by its commit's fingerprint, handed to a step through `env:`. Its branch, its
    // merge commit, and GitHub's `refs/pull/` names are the ways a workflow checks a pull request out.
    for (n, line) in &kept {
        for way in [
            "refs/pull/",
            "head_ref",
            "head.ref",
            "merge_commit_sha",
            "head.repo",
        ] {
            assert!(!line.contains(way), "line {n} names {way}: {line}");
        }
        if line.contains("pull_request.head") {
            assert_eq!(
                line.trim(),
                "HEAD_SHA: ${{ github.event.pull_request.head.sha }}",
                "line {n}"
            );
        }
    }
    // The scripts that run are the three judges, by their paths in the checkout, and nothing else is run by Python.
    let mut scripts: Vec<&str> = kept
        .iter()
        .flat_map(|(_, l)| l.match_indices("python3 ").map(move |(at, _)| &l[at..]))
        .map(|run| {
            let mut words = run.split_whitespace();
            assert_eq!(
                (words.next(), words.next()),
                (Some("python3"), Some("-I")),
                "{run}"
            );
            words.next().unwrap_or("")
        })
        .collect();
    scripts.sort_unstable();
    scripts.dedup();
    assert_eq!(
        scripts,
        [
            "tools/adr_check.py",
            "tools/cloud_session_check.py",
            "tools/record_numbers.py"
        ]
    );
}

#[test]
fn the_jobs_token_may_only_read() {
    let text = workflow();
    assert!(
        text.contains("\npermissions:\n  contents: read\n  pull-requests: read\n\n"),
        "the token may do more, or less, than read the repository and its pull requests"
    );
    let kept = lines(&text);
    // The setup: the block above is the only one, so no job gives itself more.
    assert_eq!(
        kept.iter()
            .filter(|(_, l)| l.trim() == "permissions:")
            .count(),
        1
    );
    for (n, line) in &kept {
        assert!(
            !line.contains(": write") && !line.contains("secrets."),
            "line {n}: {line}"
        );
    }
}

#[test]
fn a_run_from_an_older_copy_of_the_workflow_does_not_cancel_this_one() {
    // A pull request aimed at a branch cut before the old trigger was taken out (backlog 0916, part 3) still starts
    // a second run, from that branch's copy of the workflow, whose group is the bare number. With that group here
    // too, one would cancel the other, and the required check would be a canceled one.
    let text = workflow();
    assert!(
        text.contains(
            "  group: decision-records-${{ github.event_name }}-${{ github.event.pull_request.number }}\n"
        ),
        "the trigger is not part of the group"
    );
}

#[test]
fn the_decision_records_check_passes_its_own_test() {
    // The workflow runs `main`'s copy of each script, its own test included, so a pull request's copy of
    // `tools/adr_check.py` is tested here or nowhere. The other two have had theirs run from `cloud_session_check.rs`
    // and `record_numbers.rs`; this one was run by the workflow alone.
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/adr_check.py"))
        .arg("--self-test")
        .output()
        .expect("python3 runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    assert!(said.contains("adr_check self-test: ok"), "{said}");
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs: this test needs it");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs the copy of the guard that is on disk in `repo`, as the workflow does, on a pull request the owner's account
/// opened from a session's branch. Gives whether it passed, and what it said.
fn judged(repo: &Path, base: &str, head: &str) -> (bool, String) {
    let event = repo.join("event.json");
    std::fs::write(
        &event,
        r#"{"pull_request": {"user": {"login": "o"}, "head": {"ref": "claude/weakens-the-guard"}},
            "repository": {"owner": {"login": "o"}}}"#,
    )
    .unwrap();
    let out = Command::new("python3")
        .arg("-I")
        .arg(repo.join("tools/cloud_session_check.py"))
        .args(["--base", base, "--head", head, "--event"])
        .arg(&event)
        .output()
        .expect("python3 runs");
    std::fs::remove_file(&event).unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), said)
}

#[test]
fn a_pull_request_that_weakens_the_guard_is_judged_by_the_guard_as_it_was() {
    let repo = sv_frameworks::scratch::Scratch::new(format!(
        "sv-decision-records-judge-{}",
        std::process::id()
    ));
    let guard = "tools/cloud_session_check.py";
    let ours = std::fs::read_to_string(root().join(guard)).unwrap();
    std::fs::create_dir_all(repo.join("tools")).unwrap();
    std::fs::create_dir_all(repo.join(".github")).unwrap();

    // The base branch: the guard as this repository has it, and a CODEOWNERS that names it.
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join(guard), &ours).unwrap();
    std::fs::write(
        repo.join(".github/CODEOWNERS"),
        "/tools/cloud_session_check.py @o\n",
    )
    .unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "base"]);
    let base = git(&repo, &["rev-parse", "HEAD"]);

    // The pull request: the guard made to pass everything, and its line taken out of CODEOWNERS.
    git(&repo, &["switch", "-q", "-c", "claude/weakens-the-guard"]);
    let weakened = ours.replace(
        "    said = verdict(event, files, paths)\n",
        "    said = None\n",
    );
    assert_ne!(weakened, ours, "the setup: the line to weaken was found");
    std::fs::write(repo.join(guard), weakened).unwrap();
    std::fs::write(repo.join(".github/CODEOWNERS"), "").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "weakened"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);

    // As `pull_request` ran it, with the pull request's files on disk: the weakened guard passes itself. This is
    // the hole, and the setup: the weakening really weakens.
    let (passed, said) = judged(&repo, &base, &head);
    assert!(passed, "the weakened guard did not pass itself: {said}");

    // As `pull_request_target` runs it, with `main`'s files on disk and the pull request's commit read from git: the
    // guard as it was fails the pull request, and names the file.
    git(&repo, &["switch", "-q", "--detach", &base]);
    let (passed, said) = judged(&repo, &base, &head);
    assert!(!passed, "the guard as it was passed it: {said}");
    assert!(
        said.contains("changes 1 code-owned file(s): tools/cloud_session_check.py"),
        "{said}"
    );
}
