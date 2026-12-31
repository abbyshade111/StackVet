//! What a test runner's own options say it does (backlog 1081; ADR-159, Later, 31 December 2026): that it runs no test
//! and ends without an error, or that it ends without an error whatever its tests did.
//!
//! Each was tried with one failing test, against the programs named in the record's entry; `dotnet`, `swift`, `mix`,
//! `just`, and `task` are from their documentation.

use crate::hook_record::Hides;

/// Words that ask any runner about itself, or to list or build its tests, and run none.
pub const ASKS_THE_RUNNER: [&str; 9] = [
    "--version",
    "--help",
    "-h",
    "--collect-only",
    "--co",
    "--listTests",
    "--list",
    "--list-tests",
    // Builds the tests and runs none of them (`cargo test --no-run`).
    "--no-run",
];

/// The runners `-V` has nothing to do with the version of: they say more, or name their version and go on to the tests.
const SAYS_MORE: [&str; 5] = ["ctest", "mvn", "mvnw", "gradle", "gradlew"];

/// Whether `words` holds the option `name`: the word itself, or with a value joined on that is not `false`.
fn has(words: &[&str], name: &str) -> bool {
    words.iter().any(|word| {
        word.strip_prefix(name).is_some_and(|value| {
            value.is_empty() || value.strip_prefix('=').is_some_and(|v| v != "false")
        })
    })
}

fn has_any(words: &[&str], names: &[&str]) -> bool {
    names.iter().any(|name| has(words, name))
}

/// Whether `words` holds the option `name` with the value 0, joined on or in the next word.
fn is_zero(words: &[&str], name: &str) -> bool {
    words
        .iter()
        .any(|w| w.strip_prefix(name).is_some_and(|value| value == "=0"))
        || words.windows(2).any(|w| w[0] == name && w[1] == "0")
}

/// The words after a `--`, which npm hands to the script and keeps the ones before.
fn after_dashes<'w, 'a>(words: &'w [&'a str]) -> &'w [&'a str] {
    match words.iter().position(|w| *w == "--") {
        Some(at) => &words[at + 1..],
        None => &[],
    }
}

/// What JavaScript's runners take to run nothing, whichever of them a script starts.
fn a_js_runner_runs_none(words: &[&str]) -> bool {
    has_any(words, &["--dry-run", "--showConfig", "--clearCache"])
}

/// Whether the runner `program`, given `rest`, runs no test and says so: it prints its version or its help, lists its
/// tests, or rehearses.
pub fn runs_none(program: &str, rest: &[&str]) -> bool {
    if rest.iter().any(|w| ASKS_THE_RUNNER.contains(w))
        || (rest.contains(&"-V") && !SAYS_MORE.contains(&program))
    {
        return true;
    }
    match program {
        "pytest" | "py.test" | "coverage" | "py" => pytest_runs_none(rest),
        p if p.starts_with("python") => pytest_runs_none(rest),
        "jest" | "mocha" => a_js_runner_runs_none(rest),
        "vitest" => rest.contains(&"-v") || matches!(rest.first(), Some(&("list" | "init"))),
        "npm" => a_js_runner_runs_none(after_dashes(rest)),
        "yarn" | "pnpm" | "bun" => {
            a_js_runner_runs_none(rest)
                || rest
                    .windows(2)
                    .any(|w| w[0] == "vitest" && matches!(w[1], "list" | "init"))
        }
        "rspec" => rest
            .iter()
            .any(|w| *w == "-v" || *w == "--init" || w.starts_with("--dry")),
        "phpunit" => {
            rest.iter().any(|w| w.starts_with("--list-"))
                || has_any(rest, &["--check-version", "--generate-configuration"])
        }
        "go" => rest
            .iter()
            .take_while(|w| **w != "-args" && **w != "--args")
            .any(|w| {
                let name = w
                    .strip_prefix('-')
                    .map(|w| w.strip_prefix('-').unwrap_or(w));
                name.is_some_and(|name| {
                    matches!(name, "n" | "c" | "list") || name.starts_with("list=")
                })
            }),
        "ctest" => has_any(rest, &["-N", "--show-only", "--print-labels"]),
        "mvn" | "mvnw" => rest.contains(&"-v"),
        "gradle" | "gradlew" => has_any(rest, &["-m", "--dry-run", "-v"]),
        "rake" => rest.iter().any(|w| {
            ["--dry", "--prereq", "--task", "--desc", "--where"]
                .iter()
                .any(|name| w.starts_with(name))
                || ["-n", "-P", "-T", "-D", "-W"]
                    .iter()
                    .any(|name| w.starts_with(name))
        }),
        "dotnet" => rest.iter().take_while(|w| **w != "--").any(|w| *w == "-t"),
        "swift" => rest.contains(&"-l") || rest.get(1) == Some(&"list"),
        "mix" => has(rest, "--dry-run"),
        "make" | "gmake" => Make::read(rest).runs_none,
        "just" => has_any(
            rest,
            &[
                "-n",
                "--dry-run",
                "-q",
                "-l",
                "-s",
                "--show",
                "--summary",
                "--evaluate",
            ],
        ),
        "task" => has_any(
            rest,
            &[
                "-n",
                "--dry",
                "--dry-run",
                "-q",
                "-l",
                "-a",
                "--list-all",
                "--status",
                "--summary",
            ],
        ),
        _ => false,
    }
}

fn pytest_runs_none(rest: &[&str]) -> bool {
    has_any(
        rest,
        &[
            "--collectonly",
            "--setup-plan",
            "--setup-only",
            "--fixtures",
            "--funcargs",
            "--fixtures-per-test",
            "--markers",
            "--cache-show",
        ],
    )
}

/// Why the runner `program`, given `rest`, may end without an error though its tests failed or none was found, by its
/// own options. `None` when none of them says so.
pub fn hides_its_result(program: &str, rest: &[&str]) -> Option<Hides> {
    if rest.iter().any(|w| {
        w.eq_ignore_ascii_case("--passWithNoTests")
            || w.eq_ignore_ascii_case("--pass-with-no-tests")
    }) {
        return Some(Hides::PassWithNoTests);
    }
    let ignores = match program {
        "make" | "gmake" => Make::read(rest).ignores_failures,
        "mvn" | "mvnw" => has_any(
            rest,
            &["-fn", "--fail-never", "-Dmaven.test.failure.ignore"],
        ),
        "rspec" => is_zero(rest, "--failure-exit-code"),
        "npm" => {
            let own = &rest[..rest.len() - after_dashes(rest).len()];
            if has(own, "--if-present") {
                return Some(Hides::IfPresent);
            }
            a_js_runner_ignores_failures(rest)
        }
        "jest" | "mocha" | "yarn" | "pnpm" | "bun" => a_js_runner_ignores_failures(rest),
        _ => false,
    };
    ignores.then_some(Hides::IgnoresFailures)
}

fn a_js_runner_ignores_failures(words: &[&str]) -> bool {
    is_zero(words, "--testFailureExitCode") || has(words, "--pass-on-failing-test-suite")
}

/// What `make`'s own words say, read as it reads them: one-letter options joined in a word (`-ik`), a value joined on
/// or in the next word (`-C app`), and any shortening of a long option.
#[derive(Debug, Default)]
pub struct Make<'a> {
    /// It prints, asks, or marks as done, and runs none of the targets' commands.
    pub runs_none: bool,
    /// `-i`: it goes on and ends without an error when a target's command fails.
    pub ignores_failures: bool,
    /// The words that are neither an option nor the value of one: the targets, and settings (`NAME=value`).
    pub targets: Vec<&'a str>,
    /// The folders `-C` names, each from the one before it.
    pub folders: Vec<&'a str>,
}

impl<'a> Make<'a> {
    pub fn read(rest: &[&'a str]) -> Make<'a> {
        let mut make = Make::default();
        let mut words = rest.iter().copied();
        while let Some(word) = words.next() {
            if word == "--" {
                make.targets.extend(words);
                break;
            }
            if let Some(name) = word.strip_prefix("--") {
                let is = |full: &str| full.starts_with(name);
                make.runs_none |= [
                    "just-print",
                    "dry-run",
                    "recon",
                    "question",
                    "touch",
                    "version",
                    "help",
                ]
                .into_iter()
                .any(is);
                make.ignores_failures |= is("ignore-errors");
                if let Some(folder) = name.strip_prefix("directory=") {
                    make.folders.push(folder);
                }
                if [
                    "directory",
                    "file",
                    "makefile",
                    "include-dir",
                    "old-file",
                    "assume-old",
                    "what-if",
                    "new-file",
                    "assume-new",
                    "eval",
                ]
                .contains(&name)
                {
                    let value = words.next();
                    make.folders.extend(value.filter(|_| name == "directory"));
                }
            } else if let Some(letters) = word.strip_prefix('-').filter(|l| !l.is_empty()) {
                for (at, letter) in letters.char_indices() {
                    make.runs_none |= matches!(letter, 'n' | 'q' | 't' | 'v' | 'h');
                    make.ignores_failures |= letter == 'i';
                    // The value is the rest of the word, or the next word.
                    if "CfIoWE".contains(letter) {
                        let joined = &letters[at + letter.len_utf8()..];
                        let value = if joined.is_empty() {
                            words.next()
                        } else {
                            Some(joined)
                        };
                        make.folders.extend(value.filter(|_| letter == 'C'));
                        break;
                    }
                    // The value is the rest of the word, when there is one.
                    if "jlO".contains(letter) {
                        break;
                    }
                }
            } else {
                make.targets.push(word);
            }
        }
        make
    }
}

#[cfg(test)]
#[path = "runner_options_tests.rs"]
mod tests;
