//! One setting at a time is made unsafe in a deployment file `cv check` finds nothing wrong with, and `cv` must notice
//! (backlog 0974; ADR-169, Later, 31 December 2026). It is the matching thing to `sv`'s `one_protection_out.rs`, for the
//! files an app is deployed with.
//!
//! A file `cv` could no longer read would have no credit either, and prove nothing. So each clean app must first be read
//! whole with nothing found, and each change must be named by the rule it is for, by no other, and in the file that was
//! changed. Where the file cannot say (no `USER` in a Dockerfile, whose base image may set one), the credit must go and
//! the setting must be said to be not assessed.
//!
//! The last test holds that every rule `cv check` has stands here, so a new rule comes with a file it must notice.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// Files that run nothing unsafe `cv` has a rule for, and what is changed in them, one row at a time.
struct Sample {
    name: &'static str,
    files: &'static [(&'static str, &'static str)],
    rows: &'static [Row],
}

struct Row {
    /// Which of the sample's files is changed.
    file: &'static str,
    then: Then,
    /// What is there exactly once, and what is put in its place: one change at a time.
    changes: &'static [(&'static str, &'static str)],
}

#[derive(Clone, Copy)]
enum Then {
    /// This rule finds it, in the file that was changed, and no other rule finds anything.
    Found(&'static str),
    /// This rule credited it, credits it no longer, and says it is not assessed; nothing is found.
    NotAssessed(&'static str),
}
use Then::{Found, NotAssessed};

const fn row(
    file: &'static str,
    then: Then,
    changes: &'static [(&'static str, &'static str)],
) -> Row {
    Row {
        file,
        then,
        changes,
    }
}

#[path = "one_unsafe_setting/samples.rs"]
mod samples;
use samples::SAMPLES;

/// What `cv check` says of `files`, as its `report.json` holds it.
fn checked(name: &str, files: &[(&str, String)]) -> Value {
    let root = sv_frameworks::scratch::Scratch::new(format!("cv-one-unsafe-{name}"));
    let (app, out) = (root.path().join("app"), root.path().join("out"));
    for (file, text) in files {
        let path = app.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["check", "--no-tools", "--out"])
        .arg(&out)
        .arg(&app)
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("{name}: {e}: {}", String::from_utf8_lossy(&ran.stderr)));
    serde_json::from_str::<Value>(&report).unwrap()["checked"].clone()
}

fn list<'a>(checked: &'a Value, what: &str) -> &'a [Value] {
    checked[what]
        .as_array()
        .unwrap_or_else(|| panic!("no {what}: {checked}"))
}

/// How many credits a rule gave.
fn credits(checked: &Value, rule: &str) -> usize {
    list(checked, "verified")
        .iter()
        .filter(|v| v["check_id"] == rule)
        .count()
}

fn changed(sample: &Sample, row: &Row, from: &str, to: &str) -> Vec<(&'static str, String)> {
    let mut files: Vec<(&str, String)> = sample
        .files
        .iter()
        .map(|(file, text)| (*file, (*text).to_owned()))
        .collect();
    let (_, text) = files
        .iter_mut()
        .find(|(file, _)| *file == row.file)
        .unwrap_or_else(|| panic!("the setup: {} has no {}", sample.name, row.file));
    assert_eq!(
        text.matches(from).count(),
        1,
        "the setup: {}: {:?} is in {} once",
        sample.name,
        from,
        row.file
    );
    *text = text.replacen(from, to, 1);
    files
}

#[test]
fn each_unsafe_setting_put_into_a_clean_file_is_noticed() {
    let mut missed = Vec::new();
    for sample in SAMPLES {
        let clean: Vec<(&str, String)> = sample
            .files
            .iter()
            .map(|(file, text)| (*file, (*text).to_owned()))
            .collect();
        let before = checked(sample.name, &clean);
        assert!(
            list(&before, "findings").is_empty() && list(&before, "unread").is_empty(),
            "the setup: {} is not clean: {before:#}",
            sample.name
        );
        let changes = sample
            .rows
            .iter()
            .flat_map(|row| row.changes.iter().map(move |change| (row, change)));
        for (n, (row, (from, to))) in changes.enumerate() {
            let what = format!("{}: {from:?} -> {to:?}", sample.name);
            let files = changed(sample, row, from, to);
            let after = checked(&format!("{}-{n}", sample.name), &files);
            let findings = list(&after, "findings");
            let found: BTreeSet<&str> = findings
                .iter()
                .map(|f| f["rule_id"].as_str().unwrap())
                .collect();
            let (Found(rule) | NotAssessed(rule)) = row.then;
            let (was, is) = (credits(&before, rule), credits(&after, rule));
            let wrong = match row.then {
                Found(_) if found != BTreeSet::from([rule]) => format!("found {found:?}"),
                Found(_) if !findings.iter().any(|f| f["location"]["file"] == row.file) => {
                    format!("not placed in {}: {findings:?}", row.file)
                }
                Found(_) if was > 0 && is >= was => format!("credited {was} times, still {is}"),
                NotAssessed(_) if !found.is_empty() => format!("found {found:?}"),
                NotAssessed(_) if was == 0 || is >= was => {
                    format!("credited {was} times before and {is} after")
                }
                NotAssessed(_)
                    if !list(&after, "assessed")
                        .iter()
                        .any(|a| a["rule_id"] == rule && a["outcome"] == "unknown") =>
                {
                    "not said to be not assessed".to_owned()
                }
                _ => continue,
            };
            missed.push(format!("{what}\n    for {rule}: {wrong}"));
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

/// Judged from the live account's settings and the app's files together, so no file alone sets it off.
const NOT_FROM_FILES_ALONE: [&str; 1] = ["cv.cloudflare-flexible-under-django-hsts"];

/// Never a finding, only a credit, so what is held is that the credit goes.
const NEVER_A_FINDING: [&str; 1] = ["cv.compose-read-only"];

#[test]
fn every_rule_cv_check_has_is_tried_here() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cv-rules/src");
    let mut rules = BTreeSet::new();
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.to_string_lossy().ends_with("_tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines() {
            if let Some(id) = line.trim().strip_prefix("id: \"")
                && let Some(id) = id.strip_suffix("\",")
            {
                rules.insert(id.to_owned());
            }
        }
    }
    assert!(
        rules.len() >= 40,
        "the setup: the rules are read: {rules:?}"
    );
    let found: BTreeSet<String> = SAMPLES
        .iter()
        .flat_map(|sample| sample.rows)
        .filter_map(|row| match row.then {
            Found(rule) => Some(rule.to_owned()),
            NotAssessed(rule) => NEVER_A_FINDING.contains(&rule).then(|| rule.to_owned()),
        })
        .chain(NOT_FROM_FILES_ALONE.map(str::to_owned))
        .collect();
    assert_eq!(rules, found, "every rule has a file it must notice");
}
