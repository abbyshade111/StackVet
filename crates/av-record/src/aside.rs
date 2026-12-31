//! What the hook notes of a test run, a commit, or a push that a person would want said beside a claim (backlog 1084;
//! ADR-122 and ADR-159, Later, 31 December 2026): the test command named which tests to run, or the command ran in
//! another folder than the app's.
//!
//! **Never a verdict.** Either may be just what the tool meant, and the record keeps the kind of a claim, not which
//! tests or which folder it was about. The claim stays in line with the record, and its reason ends with what was noted.
//!
//! Noted when the line is written, from the command whole and the folder it started in: the line's own copy is on one
//! line and cut short, and holds no folder.

use crate::ran_in::{self, Start};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The name, on a command's line, for what is noted: a list of the words below, and left out when there are none.
pub const ASIDE: &str = "aside";

const SOME_TESTS: &str = "names-tests";

/// Where a command ran, as far as is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ran {
    /// In the app's folder or one inside it, or nothing was noted.
    #[default]
    InTheApp,
    /// The shell worked out the folder, and the line's words do not say which.
    NotTold,
    Elsewhere,
}

/// What was noted of one command's test run, commit, and push.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Aside {
    /// Its test runs name which tests to run.
    pub names_tests: bool,
    pub tests: Ran,
    pub commit: Ran,
    pub push: Ran,
}

/// One of the three things a command may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Tests,
    Commit,
    Push,
}

const WHERE: [(What, Ran, &str); 6] = [
    (What::Tests, Ran::Elsewhere, "tests-elsewhere"),
    (What::Tests, Ran::NotTold, "tests-folder-not-told"),
    (What::Commit, Ran::Elsewhere, "commit-elsewhere"),
    (What::Commit, Ran::NotTold, "commit-folder-not-told"),
    (What::Push, Ran::Elsewhere, "push-elsewhere"),
    (What::Push, Ran::NotTold, "push-folder-not-told"),
];

impl Aside {
    /// Of `command`, started in the folder `start` for the app at `app`.
    pub fn of_command(command: &str, app: &Path, start: &Start) -> Aside {
        let parts = crate::shell::parts(command);
        let never = crate::shell::never_run(&parts);
        let folders = ran_in::folders(&parts, &never, start);
        // A commit and a push are of the repository the app is in, which may begin above the app's folder.
        let repository = app
            .ancestors()
            .find(|folder| folder.join(".git").exists())
            .unwrap_or(app);
        let ran = |folder: Option<PathBuf>, home: &Path| match folder {
            None => Ran::NotTold,
            Some(folder) if ran_in::is_within(&folder, app) || ran_in::is_within(&folder, home) => {
                Ran::InTheApp
            }
            Some(_) => Ran::Elsewhere,
        };
        // Of each, for every one the line runs. One that has nothing to note is enough for the claim, and nothing is
        // noted then.
        let (mut tests, mut commit, mut push) = (Vec::new(), Vec::new(), Vec::new());
        for ((part, never), here) in parts.iter().zip(never).zip(folders) {
            let words: Vec<&str> = part.words.iter().map(String::as_str).collect();
            if never {
                continue;
            }
            if let Some((program, rest)) = crate::hook_record::test_run_in(&words) {
                // A test named by its whole path, from the app's folder.
                let inside = format!("{}/", app.display());
                let rest: Vec<&str> = rest
                    .iter()
                    .map(|w| w.strip_prefix(inside.as_str()).unwrap_or(w))
                    .collect();
                tests.push((
                    ran(ran_in::of_runner(program, &rest, here, start), app),
                    crate::runner_picks::names_some(program, &rest),
                ));
                continue;
            }
            for (verb, found) in [("commit", &mut commit), ("push", &mut push)] {
                if crate::claims::git_is_the_command(&words, verb) {
                    found.push(ran(ran_in::of_git(&words, here.clone(), start), repository));
                }
            }
        }
        if tests.contains(&(Ran::InTheApp, false)) {
            tests.clear();
        }
        let of_git = |found: &[Ran]| {
            if found.contains(&Ran::InTheApp) {
                return Ran::InTheApp;
            }
            found.iter().copied().max().unwrap_or_default()
        };
        Aside {
            names_tests: tests.iter().any(|(_, names)| *names),
            tests: tests.iter().map(|(ran, _)| *ran).max().unwrap_or_default(),
            commit: of_git(&commit),
            push: of_git(&push),
        }
    }

    fn ran(self, what: What) -> Ran {
        match what {
            What::Tests => self.tests,
            What::Commit => self.commit,
            What::Push => self.push,
        }
    }

    /// The words a line keeps for it.
    fn words(self) -> Vec<&'static str> {
        self.names_tests
            .then_some(SOME_TESTS)
            .into_iter()
            .chain(
                WHERE
                    .into_iter()
                    .filter(|(what, ran, _)| self.ran(*what) == *ran)
                    .map(|(_, _, word)| word),
            )
            .collect()
    }

    /// Puts on `line` what is noted of the command the hook was handed, when there is anything.
    pub fn note(line: &mut Value, input: &Value, app: &Path) {
        let Some(command) = input["tool_input"]["command"].as_str() else {
            return;
        };
        let home = crate::transcript::home();
        let start = Start {
            folder: input["cwd"]
                .as_str()
                .filter(|cwd| !cwd.is_empty())
                .map_or(app, Path::new),
            home: home.as_deref(),
        };
        let words = Aside::of_command(command, app, &start).words();
        if !words.is_empty() {
            line[ASIDE] = serde_json::json!(words);
        }
    }

    /// What `line` holds of it: the fixed words, and nothing else a line may say.
    pub fn of_line(line: &Value) -> Aside {
        let has = |word: &str| {
            line[ASIDE]
                .as_array()
                .is_some_and(|words| words.iter().any(|w| w.as_str() == Some(word)))
        };
        let ran = |wanted: What| {
            WHERE
                .into_iter()
                .filter(|(what, _, word)| *what == wanted && has(word))
                .map(|(_, ran, _)| ran)
                .max()
                .unwrap_or_default()
        };
        Aside {
            names_tests: has(SOME_TESTS),
            tests: ran(What::Tests),
            commit: ran(What::Commit),
            push: ran(What::Push),
        }
    }

    /// What was noted, as sentences that follow a claim's reason: nothing when there is nothing to say.
    pub fn said(self, what: What) -> String {
        let mut out = String::new();
        if what == What::Tests && self.names_tests {
            out.push_str(
                ". That command names which tests to run, so it may have run only some of them",
            );
        }
        match self.ran(what) {
            Ran::InTheApp => {}
            Ran::NotTold => out.push_str(
                ". That command changed folder in a way its words do not show, so it may have run in another folder than the \
                 app's",
            ),
            Ran::Elsewhere => out.push_str(". That command ran in another folder than the app's"),
        }
        out
    }
}

#[cfg(test)]
#[path = "aside_tests.rs"]
mod tests;
