//! Whether a test command names which of the tests to run (backlog 1084; ADR-159, Later, 31 December 2026): `pytest -k
//! one`, `cargo test one_name`, `npx jest a.test.js`. One that does may still run them all, which its words do not
//! say, so what is said of it is that it named them.
//!
//! What cannot be read is passed over in silence: a word after an option that is not known here, a pattern with a `*`,
//! and what a script or a settings file picks for itself.

/// How a runner's words say which tests to run.
struct Reads {
    /// How many words stand before its own: `test` in `cargo test`.
    skip: usize,
    /// The options that pick some of the tests, or leave some out, and settings that do (`TEST=one.rb`).
    picks: &'static [&'static str],
    /// One-letter options that do, with their value joined on or in the next word, also after others (`-qk one`).
    letters: &'static str,
    /// The options whose value may stand in the next word.
    values: &'static [&'static str],
    /// What a word that is no option means.
    words: Words,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Words {
    /// Nothing of the tests: a goal, a task.
    Other,
    /// A file, a folder, or a pattern of the tests to run.
    Tests,
    /// A pattern, whatever it is: `cargo test tests` runs what has `tests` in its name.
    Patterns,
}

const PYTEST: Reads = Reads {
    skip: 0,
    picks: &[
        "--deselect",
        "--ignore",
        "--ignore-glob",
        "--lf",
        "--last-failed",
    ],
    letters: "km",
    values: &[
        "-n",
        "-p",
        "-c",
        "-o",
        "-W",
        "-r",
        "--tb",
        "--maxfail",
        "--durations",
        "--durations-min",
        "--rootdir",
        "--confcutdir",
        "--basetemp",
        "--junitxml",
        "--junit-xml",
        "--cov",
        "--cov-report",
        "--cov-config",
        "--cov-fail-under",
        "--cov-context",
        "--log-level",
        "--log-cli-level",
        "--log-file",
        "--timeout",
        "--numprocesses",
        "--dist",
        "--color",
        "--capture",
        "--import-mode",
        "--override-ini",
        "--config-file",
        "--html",
        "--reruns",
    ],
    words: Words::Tests,
};

const UNITTEST: Reads = Reads {
    skip: 0,
    picks: &[],
    letters: "k",
    values: &["-s", "-t", "-p", "--start-directory", "--pattern"],
    words: Words::Tests,
};

const MANAGE: Reads = Reads {
    skip: 1,
    picks: &["--tag", "--exclude-tag"],
    letters: "k",
    values: &[
        "-p",
        "-t",
        "-v",
        "--pattern",
        "--parallel",
        "--settings",
        "--testrunner",
        "--top-level-directory",
        "--verbosity",
    ],
    words: Words::Tests,
};

const CARGO: Reads = Reads {
    skip: 1,
    picks: &[
        "--package",
        "--test",
        "--lib",
        "--bin",
        "--bins",
        "--doc",
        "--example",
        "--examples",
        "--exclude",
        "--skip",
        "--ignored",
        "--partition",
        "--filterset",
        "--filter-expr",
    ],
    letters: "p",
    values: &[
        "-F",
        "-j",
        "-Z",
        "--features",
        "--manifest-path",
        "--jobs",
        "--target",
        "--target-dir",
        "--profile",
        "--cargo-profile",
        "--color",
        "--message-format",
        "--config",
        "--test-threads",
        "--format",
        "--logfile",
        "--retries",
    ],
    words: Words::Patterns,
};

const NEXTEST: Reads = Reads {
    skip: 2,
    letters: "pE",
    ..CARGO
};

const GO: Reads = Reads {
    skip: 1,
    picks: &["-run", "--run", "-skip", "--skip"],
    letters: "",
    values: &[
        "-count",
        "-timeout",
        "-cpu",
        "-parallel",
        "-coverprofile",
        "-covermode",
        "-coverpkg",
        "-tags",
        "-o",
        "-bench",
        "-benchtime",
        "-p",
        "-mod",
        "-modfile",
        "-ldflags",
        "-gcflags",
        "-exec",
        "-vet",
        "-shuffle",
        "-fuzz",
        "-fuzztime",
        "-C",
    ],
    words: Words::Tests,
};

const JS: Reads = Reads {
    skip: 0,
    picks: &[
        "-t",
        "-g",
        "-f",
        "-o",
        "--testNamePattern",
        "--test-name-pattern",
        "--testPathPattern",
        "--testPathPatterns",
        "--testPathIgnorePatterns",
        "--onlyChanged",
        "--onlyFailures",
        "--selectProjects",
        "--ignoreProjects",
        "--findRelatedTests",
        "--runTestsByPath",
        "--changedSince",
        "--lastCommit",
        "--changed",
        "--project",
        "--shard",
        "--grep",
        "--fgrep",
        "--filter",
    ],
    letters: "",
    values: &[
        "-c",
        "-r",
        "-w",
        "-u",
        "-R",
        "-O",
        "-C",
        "--config",
        "--reporter",
        "--reporters",
        "--maxWorkers",
        "--maxConcurrency",
        "--testTimeout",
        "--test-timeout",
        "--env",
        "--environment",
        "--testEnvironment",
        "--coverageReporters",
        "--coverageDirectory",
        "--outputFile",
        "--pool",
        "--preset",
        "--preload",
        "--globalSetup",
        "--setupFiles",
        "--setupFilesAfterEnv",
        "--rootDir",
        "--root",
        "--mode",
        "--require",
        "--timeout",
        "--ui",
        "--retries",
        "--workers",
        "--seed",
        "--file",
        "--extension",
        "--loglevel",
        "--prefix",
    ],
    words: Words::Tests,
};

const MOCHA: Reads = Reads {
    picks: &["-g", "-f", "--grep", "--fgrep", "--exclude", "--ignore"],
    values: &[
        "-t",
        "-r",
        "-u",
        "-R",
        "-O",
        "-j",
        "--config",
        "--extension",
        "--file",
        "--jobs",
        "--package",
        "--reporter",
        "--reporter-option",
        "--require",
        "--retries",
        "--slow",
        "--timeout",
        "--ui",
    ],
    ..JS
};

/// A script of the project's own, run by a package manager, which hands its runner the words that follow.
const SCRIPT: Reads = Reads {
    skip: 1,
    picks: &[
        "-w",
        "--workspace",
        "-t",
        "-g",
        "--testNamePattern",
        "--test-name-pattern",
        "--testPathPattern",
        "--testPathPatterns",
        "--onlyChanged",
        "--onlyFailures",
        "--selectProjects",
        "--findRelatedTests",
        "--runTestsByPath",
        "--changedSince",
        "--changed",
        "--project",
        "--shard",
        "--grep",
        "--fgrep",
        "--filter",
    ],
    ..JS
};

const PLAYWRIGHT: Reads = Reads {
    skip: 1,
    picks: &[
        "-g",
        "--grep",
        "--grep-invert",
        "--project",
        "--last-failed",
        "--only-changed",
        "--shard",
    ],
    letters: "",
    values: &[
        "-c",
        "-j",
        "--config",
        "--workers",
        "--reporter",
        "--retries",
        "--timeout",
        "--output",
        "--trace",
        "--repeat-each",
        "--max-failures",
    ],
    words: Words::Tests,
};

const CYPRESS: Reads = Reads {
    skip: 1,
    picks: &["-s", "--spec"],
    letters: "",
    values: &[],
    words: Words::Other,
};

const NODE: Reads = Reads {
    skip: 0,
    picks: &[
        "--test-name-pattern",
        "--test-skip-pattern",
        "--test-only",
        "--test-shard",
    ],
    letters: "",
    values: &[
        "-r",
        "--require",
        "--import",
        "--loader",
        "--env-file",
        "--test-reporter",
        "--test-reporter-destination",
        "--test-concurrency",
        "--test-timeout",
    ],
    words: Words::Tests,
};

const DENO: Reads = Reads {
    skip: 1,
    picks: &["--filter", "--ignore"],
    letters: "",
    values: &["-c", "--config", "--import-map", "--reporter"],
    words: Words::Tests,
};

const RSPEC: Reads = Reads {
    skip: 0,
    picks: &[
        "--example",
        "--example-matches",
        "--tag",
        "--only-failures",
        "-n",
        "--next-failure",
        "--pattern",
        "--exclude-pattern",
    ],
    letters: "eEtP",
    values: &[
        "-f",
        "--format",
        "-o",
        "--out",
        "-r",
        "--require",
        "-I",
        "-O",
        "--options",
        "--seed",
        "--order",
        "--failure-exit-code",
    ],
    words: Words::Tests,
};

const RAILS: Reads = Reads {
    skip: 1,
    picks: &["-n", "--name"],
    letters: "",
    values: &["-e", "--environment", "-s", "--seed"],
    words: Words::Tests,
};

const RAKE: Reads = Reads {
    skip: 1,
    picks: &["TEST", "TESTOPTS", "SPEC", "SPEC_OPTS"],
    letters: "",
    values: &[],
    words: Words::Other,
};

const PHPUNIT: Reads = Reads {
    skip: 0,
    picks: &[
        "--filter",
        "--exclude-filter",
        "--group",
        "--exclude-group",
        "--testsuite",
        "--exclude-testsuite",
        "--covers",
        "--uses",
    ],
    letters: "",
    values: &[
        "-c",
        "-d",
        "--configuration",
        "--bootstrap",
        "--log-junit",
        "--coverage-clover",
        "--coverage-html",
        "--columns",
        "--order-by",
        "--processes",
    ],
    words: Words::Tests,
};

const CTEST: Reads = Reads {
    skip: 0,
    picks: &[
        "-R",
        "-E",
        "-L",
        "-LE",
        "-I",
        "--tests-regex",
        "--exclude-regex",
        "--label-regex",
        "--label-exclude",
        "--tests-information",
        "--rerun-failed",
    ],
    letters: "",
    values: &[],
    words: Words::Other,
};

const MAVEN: Reads = Reads {
    skip: 0,
    picks: &[
        "-Dtest",
        "-Dit.test",
        "-Dgroups",
        "-DexcludedGroups",
        "-pl",
        "--projects",
    ],
    letters: "",
    values: &[],
    words: Words::Other,
};

const GRADLE: Reads = Reads {
    skip: 0,
    picks: &["--tests"],
    letters: "",
    values: &[],
    words: Words::Other,
};

const DOTNET: Reads = Reads {
    skip: 1,
    picks: &["--filter"],
    letters: "",
    values: &[
        "-c",
        "-f",
        "-l",
        "-s",
        "-o",
        "-v",
        "-r",
        "--configuration",
        "--framework",
        "--logger",
        "--settings",
        "--output",
        "--results-directory",
        "--verbosity",
        "--runtime",
        "--collect",
    ],
    words: Words::Tests,
};

const MIX: Reads = Reads {
    skip: 1,
    picks: &["--only", "--exclude", "--stale", "--failed"],
    letters: "",
    values: &["--seed", "--max-failures", "--timeout", "--formatter"],
    words: Words::Tests,
};

const SWIFT: Reads = Reads {
    skip: 1,
    picks: &["--filter", "--skip", "-s", "--specifier"],
    letters: "",
    values: &[],
    words: Words::Other,
};

const DART: Reads = Reads {
    skip: 1,
    picks: &[
        "-n",
        "--name",
        "-N",
        "--plain-name",
        "-t",
        "--tags",
        "-x",
        "--exclude-tags",
    ],
    letters: "",
    values: &[
        "-r",
        "--reporter",
        "-j",
        "--concurrency",
        "-p",
        "--platform",
        "-d",
        "--device-id",
    ],
    words: Words::Tests,
};

/// Options that take no value, for any runner that does not list them among its own that do: the word after one is a
/// word of its own.
const FLAGS: &[&str] = &[
    "-q",
    "-qq",
    "-v",
    "-vv",
    "-vvv",
    "-s",
    "-x",
    "-l",
    "-i",
    "-b",
    "-sv",
    "-vs",
    "-xv",
    "-vx",
    "-xq",
    "-qx",
    "-xvs",
    "-race",
    "-cover",
    "-json",
    "-short",
    "-failfast",
    "--test",
    "--verbose",
    "--quiet",
    "--silent",
    "--ci",
    "--coverage",
    "--runInBand",
    "--bail",
    "--release",
    "--workspace",
    "--all",
    "--locked",
    "--offline",
    "--frozen",
    "--no-fail-fast",
    "--all-features",
    "--all-targets",
    "--no-default-features",
    "--nocapture",
    "--no-header",
    "--headed",
    "--no-cov",
    "--allow-all",
    "-A",
];

/// Whether the test runner `program`, given `rest`, names which tests to run.
pub fn names_some(program: &str, rest: &[&str]) -> bool {
    let run = rest.first() == Some(&"run");
    let two_words = |reads: Reads| Reads {
        skip: 1 + usize::from(run),
        ..reads
    };
    let reads = match program {
        "pytest" | "py.test" => PYTEST,
        "nosetests" | "nose2" => UNITTEST,
        "hatch" => Reads { skip: 1, ..PYTEST },
        "manage.py" => MANAGE,
        "cargo" if rest.first() == Some(&"nextest") => NEXTEST,
        "cargo" => CARGO,
        "go" => GO,
        "jest" | "ava" | "jasmine" => JS,
        "mocha" => MOCHA,
        "vitest" if rest.first() == Some(&"related") => return true,
        "vitest" => Reads {
            skip: usize::from(matches!(rest.first(), Some(&("run" | "watch" | "dev")))),
            ..JS
        },
        "npm" => two_words(SCRIPT),
        "yarn" | "pnpm" | "bun" => match rest.first() {
            Some(&"mocha") => Reads { skip: 1, ..MOCHA },
            Some(&"vitest") => return names_some("vitest", &rest[1..]),
            _ => two_words(SCRIPT),
        },
        "playwright" => PLAYWRIGHT,
        "cypress" => CYPRESS,
        "node" => NODE,
        "deno" => DENO,
        "rspec" => RSPEC,
        "rails" => RAILS,
        "rake" => RAKE,
        "phpunit" => PHPUNIT,
        // `php artisan test`.
        "php" => Reads { skip: 2, ..PHPUNIT },
        "composer" => two_words(PHPUNIT),
        "ctest" => CTEST,
        "mvn" | "mvnw" => MAVEN,
        "gradle" | "gradlew" => GRADLE,
        "dotnet" => DOTNET,
        "mix" => MIX,
        "swift" => SWIFT,
        "dart" | "flutter" => DART,
        "coverage" => return python_names_some(rest.get(1..).unwrap_or_default()),
        p if p == "py" || p.starts_with("python") => return python_names_some(rest),
        _ => return false,
    };
    picks_some(&reads, rest.get(reads.skip..).unwrap_or_default())
}

/// `python -m pytest`, `python -m unittest`, `python manage.py test`, and the same under coverage.
fn python_names_some(rest: &[&str]) -> bool {
    let Some(at) = rest
        .iter()
        .position(|w| *w == "-m" || w.rsplit('/').next() == Some("manage.py"))
    else {
        return false;
    };
    if rest[at] != "-m" {
        return names_some("manage.py", &rest[at + 1..]);
    }
    let rest = &rest[at + 1..];
    let after = rest.get(1..).unwrap_or_default();
    match rest.first() {
        // `discover` is given the folder to look in, and looks at all of it.
        Some(&"unittest") if after.first() == Some(&"discover") => picks_some(
            &Reads {
                words: Words::Other,
                ..UNITTEST
            },
            after,
        ),
        Some(&"unittest") => picks_some(&UNITTEST, after),
        Some(&module) if module != "python" => names_some(module, after),
        _ => false,
    }
}

/// What the word after an option is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    /// A word of its own.
    Word,
    /// The option's value.
    Value,
    /// Either: the option is not known here.
    Unclear,
}

fn picks_some(reads: &Reads, rest: &[&str]) -> bool {
    let (mut some, mut all) = (false, false);
    let mut next = Next::Word;
    let mut words = rest.iter().copied().peekable();
    while let Some(word) = words.next() {
        if let Some(file_is_next) = crate::ask_first::redirection(word) {
            // `2>&1` and `> log` are the shell's.
            if file_is_next {
                words.next();
            }
            continue;
        }
        let name = word.split('=').next().unwrap_or(word);
        if !word.starts_with('-') || word == "-" {
            let own = std::mem::replace(&mut next, Next::Word);
            if name != word && reads.picks.contains(&name) {
                return true;
            }
            if reads.words == Words::Other
                || own == Next::Value
                || (own == Next::Unclear && !surely_a_test(word))
                || word.contains('$')
                || word.chars().all(|c| c.is_ascii_digit())
            {
                continue;
            }
            if reads.words == Words::Tests && is_all_of_them(word) {
                all = true;
            } else {
                some = true;
            }
            continue;
        }
        if word == "--" {
            next = Next::Word;
            continue;
        }
        // Go's own, for the tests to read.
        if matches!(word, "-args" | "--args") {
            break;
        }
        // `-t 5000` is mocha's time to wait, and `-w 2` how many jest runs at once, whichever a script starts.
        let a_number = matches!(name, "-t" | "-w")
            && words
                .peek()
                .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_digit()));
        if (reads.picks.contains(&name) && !a_number) || has_letter(word, reads.letters) {
            return true;
        }
        next = if name != word || FLAGS.contains(&word) && !reads.values.contains(&word) {
            Next::Word
        } else if reads.values.contains(&word) || a_number {
            Next::Value
        } else {
            Next::Unclear
        };
    }
    some && !all
}

/// Whether `word` is one-letter options with one of `letters` among them, after none but the few that take no value.
fn has_letter(word: &str, letters: &str) -> bool {
    let Some(given) = word.strip_prefix('-').filter(|w| !w.starts_with('-')) else {
        return false;
    };
    given
        .chars()
        .find(|c| !"qvxsl".contains(*c))
        .is_some_and(|c| letters.contains(c))
}

/// Whether a word names all of the tests: the folder a project keeps them in, or where the command runs.
fn is_all_of_them(word: &str) -> bool {
    let word = word.trim_start_matches("./").trim_end_matches('/');
    word.contains('*')
        || word.ends_with(".sln")
        || matches!(
            word,
            "" | "." | "..." | "all" | "test" | "tests" | "spec" | "specs" | "__tests__" | "src"
        )
}

/// Whether a word can hardly be anything but a test's name or file.
fn surely_a_test(word: &str) -> bool {
    word.contains("::")
        || [
            ".py", ".js", ".mjs", ".cjs", ".ts", ".jsx", ".tsx", ".rb", ".php", ".exs", ".dart",
        ]
        .iter()
        .any(|end| word.ends_with(end))
            && ["test", "spec"].iter().any(|named| word.contains(named))
}

#[cfg(test)]
#[path = "runner_picks_tests.rs"]
mod tests;
