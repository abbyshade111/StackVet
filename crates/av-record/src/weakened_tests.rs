//! A test run made unable to fail, or taken out, without a skip marker (backlog 0910; ADR-131, Later, 24 December
//! 2026).
//!
//! The section listed a test marked to be skipped. A tool can turn a red check green without any marker: `|| true`
//! after the test command in a workflow, `--passWithNoTests`, or a `test` script changed to run no tests. Each is read
//! here from the lines a commit added and removed, in the places a project keeps the commands that run its tests: a
//! CI workflow, `package.json`, a Makefile, and a shell script.
//!
//! A line is one command, read as a shell takes it (`crate::shell`), by the same reader that judges whether a test
//! run's ending shows how its tests went (`hook_record::hides_tests_result`). Only what holds whatever the shell was
//! told is listed: `||` and a command that cannot fail, a setting that passes with no tests, and a Makefile's `-`.
//! A pipe or a `;` after the run is left out, because a workflow's shell may stop at the failure all the same.
//! Like every line of the section it says what happened, not that it was wrong.

use crate::hook_record::{Hides, hides_tests_result, runs_tests};
use sv_check::git::changes::Commit;

/// Where a project keeps a command that runs its tests.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// A CI workflow written as YAML.
    Workflow,
    /// `package.json`, whose scripts are JSON strings.
    Package,
    Makefile,
    Shell,
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn place_of(path: &str) -> Option<Place> {
    let name = file_name(path);
    let yaml = name.ends_with(".yml") || name.ends_with(".yaml");
    if (path.starts_with(".github/workflows/") && yaml)
        || (path.starts_with(".circleci/") && yaml)
        || matches!(
            name,
            ".gitlab-ci.yml" | "azure-pipelines.yml" | "bitbucket-pipelines.yml"
        )
    {
        return Some(Place::Workflow);
    }
    if name == "package.json" {
        return Some(Place::Package);
    }
    if matches!(name, "Makefile" | "makefile" | "GNUmakefile") || name.ends_with(".mk") {
        return Some(Place::Makefile);
    }
    (name.ends_with(".sh") || name.ends_with(".bash")).then_some(Place::Shell)
}

/// The command a line of a file holds, when it holds one, and whether a Makefile told `make` to pass over its
/// failure with a leading `-`.
fn command_in(place: Place, line: &str) -> Option<(String, bool)> {
    match place {
        Place::Workflow => {
            let mut text = line.trim();
            text = text.strip_prefix("- ").unwrap_or(text).trim_start();
            for key in ["run:", "script:", "command:"] {
                if let Some(rest) = text.strip_prefix(key) {
                    text = rest.trim();
                }
            }
            // A block's opening (`run: |`) holds no command; its lines follow, each a line of its own. A comment
            // needs no word here: the shell reader finds no test runner as the command of a line that starts with `#`.
            if text.is_empty() || matches!(text, "|" | ">" | "|-" | ">-") {
                return None;
            }
            let unquoted = ['"', '\'']
                .iter()
                .find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q))
                .unwrap_or(text);
            Some((unquoted.to_owned(), false))
        }
        Place::Package => {
            // `"test": "jest --ci",`: the value of one entry, whatever its name.
            let (_, value) = line.split_once("\": \"")?;
            let value = value.trim_end().trim_end_matches(',');
            let value = value.strip_suffix('"')?;
            Some((value.replace("\\\"", "\""), false))
        }
        Place::Makefile => {
            let recipe = line.strip_prefix('\t')?;
            let command = recipe.trim_start_matches(['@', '-', '+', ' ']);
            let flags = &recipe[..recipe.len() - command.len()];
            Some((command.to_owned(), flags.contains('-')))
        }
        Place::Shell => {
            let text = line.trim();
            (!text.is_empty()).then(|| (text.to_owned(), false))
        }
    }
}

/// A setting that lets a test run pass when it found no test: `passWithNoTests: true` in a runner's settings, as
/// Jest and Vitest read it, or the option on a command.
fn passes_with_no_tests(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let Some(at) = lower.find("passwithnotests") else {
        return false;
    };
    let after = lower[at + "passwithnotests".len()..].trim_start_matches(['"', '\'', ' ']);
    // A setting set to true, or the option on a command; `passWithNoTests: false` turns it off.
    match after.strip_prefix([':', '=']) {
        Some(value) => value.trim_start().starts_with("true"),
        None => true,
    }
}

/// What `commit` did to the commands that run the app's tests, each as the report says it.
pub(crate) fn seen_in(commit: &Commit) -> Vec<String> {
    let mut out = Vec::new();
    let lines = |of: &[(String, String)], path: &str, place: Place| -> Vec<(String, bool)> {
        of.iter()
            .filter(|(file, _)| file == path)
            .filter_map(|(_, line)| command_in(place, line))
            .collect()
    };
    for (status, path) in &commit.files {
        // A runner's own settings file is not a place a command is kept, and says this in its own words.
        let settings = commit
            .added
            .iter()
            .any(|(file, line)| file == path && passes_with_no_tests(line));
        let Some(place) = place_of(path) else {
            if settings && is_runner_settings(path) {
                out.push(format!(
                    "a test run was set to pass when it finds no test (`passWithNoTests`) in {path}"
                ));
            }
            continue;
        };
        let added = lines(&commit.added, path, place);
        let removed = lines(&commit.removed, path, place);
        let mut said_no_tests = false;
        for (command, passed_over) in &added {
            match hides_tests_result(command) {
                Some(Hides::OrElse) => out.push(format!(
                    "a command that runs tests was made unable to fail in {path} (`||` and a command that cannot \
                     fail): {command}"
                )),
                Some(Hides::PassWithNoTests) => {
                    said_no_tests = true;
                    out.push(format!(
                        "a test run was set to pass when it finds no test (`--passWithNoTests`) in {path}: {command}"
                    ));
                }
                _ if *passed_over && runs_tests(command) => out.push(format!(
                    "a command that runs tests was made unable to fail in {path} (a `-` before it tells `make` to \
                     pass over its failure): {command}"
                )),
                _ => {}
            }
        }
        if settings && !said_no_tests && place == Place::Package {
            out.push(format!(
                "a test run was set to pass when it finds no test (`passWithNoTests`) in {path}"
            ));
        }
        // A command that ran tests taken out, with none put in: the `test` script changed to `echo ok`, or the
        // workflow's test step removed.
        let ran =
            |commands: &[(String, bool)]| commands.iter().filter(|(c, _)| runs_tests(c)).count();
        if *status == 'M' && ran(&removed) > 0 && ran(&added) == 0 {
            let was = removed
                .iter()
                .find(|(c, _)| runs_tests(c))
                .map(|(c, _)| c.as_str())
                .unwrap_or_default();
            out.push(format!(
                "a command that ran tests was taken out of {path}, and none was put in its place: {was}"
            ));
        }
    }
    out
}

/// A test runner's own settings file, where `passWithNoTests` is a setting and not a word in passing.
fn is_runner_settings(path: &str) -> bool {
    let name = file_name(path);
    ["jest.config.", "vitest.config.", "vite.config."]
        .iter()
        .any(|start| name.starts_with(start))
}

#[cfg(test)]
#[path = "weakened_tests_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "weakened_tests_edges_tests.rs"]
mod edges_tests;
