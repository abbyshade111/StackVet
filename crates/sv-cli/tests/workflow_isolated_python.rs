//! The scripts that judge the required checks run in Python's isolated mode, and import nothing a pull request can
//! change without the code owner's review (the deep review of 23 December 2026).
//!
//! `python3 tools/ci_scope.py` puts `tools/` first among the places Python looks for a module, before its own. So a
//! pull request that added `tools/re.py`, a file no one owns, had the scope script import it in place of Python's
//! `re`, and say a change to the Rust code needed no full run: tried, on Python 3.13. `python3 -I` leaves the
//! script's folder out. A script that needs a neighbor puts the folder last, after Python's own, and the neighbor is
//! code-owned as the script is.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each `python3` command in the workflows that runs a file in `tools/`: the workflow and line, the options before
/// the file, and the file.
fn script_runs() -> Vec<(String, Vec<String>, String)> {
    let mut found = Vec::new();
    let folder = repo().join(".github/workflows");
    for entry in std::fs::read_dir(&folder).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(entry.path()).unwrap();
        for (n, line) in text.lines().enumerate() {
            // A comment may show the command; only a line that runs it counts.
            if line.trim_start().starts_with('#') {
                continue;
            }
            for (at, _) in line.match_indices("python3 ") {
                let mut words = line[at..].split_whitespace().skip(1);
                let mut options = Vec::new();
                let script = loop {
                    match words.next() {
                        Some(word) if word.starts_with('-') => options.push(word.to_owned()),
                        other => break other.unwrap_or("").to_owned(),
                    }
                };
                if script.starts_with("tools/") {
                    found.push((format!("{name}:{}", n + 1), options, script));
                }
            }
        }
    }
    found
}

/// The paths `.github/CODEOWNERS` names.
fn code_owned() -> Vec<String> {
    std::fs::read_to_string(repo().join(".github/CODEOWNERS"))
        .unwrap()
        .lines()
        .filter_map(|line| line.split('#').next()?.split_whitespace().next())
        .map(|path| path.trim_start_matches('/').to_owned())
        .collect()
}

#[test]
fn every_script_a_workflow_runs_is_run_in_isolated_mode() {
    let runs = script_runs();
    // The setup: the scope, the shards, the credits, the image's drive, and the decision records are all found.
    for script in [
        "tools/ci_scope.py",
        "tools/ci_shards.py",
        "tools/coverage.py",
        "tools/image_smoke.py",
        "tools/adr_check.py",
        "tools/record_numbers.py",
    ] {
        assert!(
            runs.iter().any(|(_, _, s)| s == script),
            "{script} is not found in a workflow: {runs:?}"
        );
    }
    for (at, options, script) in &runs {
        assert!(
            options.iter().any(|o| o == "-I"),
            "{at}: python3 runs {script} without -I, so a file beside it is imported before Python's own"
        );
    }
}

#[test]
fn a_judge_imports_only_pythons_own_modules_and_code_owned_neighbors() {
    let owned = code_owned();
    // The scripts the two required checks run: `test` (rust.yml) and "Decision records".
    let judges: std::collections::BTreeSet<String> = script_runs()
        .into_iter()
        .filter(|(at, _, _)| at.starts_with("rust.yml") || at.starts_with("decision-records.yml"))
        .map(|(_, _, script)| script)
        .collect();
    assert!(judges.len() >= 6, "the setup: {judges:?}");
    let mut neighbors = 0;
    for script in &judges {
        assert!(
            owned.contains(script),
            "{script} judges a required check and is not code-owned"
        );
        let text = std::fs::read_to_string(repo().join(script)).unwrap();
        // With the script's folder first, a file beside it stands in for any module imported after that line.
        assert!(
            !text.contains("sys.path.insert(0"),
            "{script} puts a folder before Python's own modules"
        );
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let module = match (words.next(), words.next()) {
                (Some("import" | "from"), Some(module)) => module.split('.').next().unwrap_or(""),
                _ => continue,
            };
            let neighbor = format!("tools/{module}.py");
            if repo().join(&neighbor).is_file() {
                neighbors += 1;
                assert!(
                    owned.contains(&neighbor),
                    "{script} imports {neighbor}, which is not code-owned"
                );
            }
        }
    }
    // The setup: at least the credits and the image's drive import the shared helper.
    assert!(neighbors >= 2, "no judge was seen to import a neighbor");
}
