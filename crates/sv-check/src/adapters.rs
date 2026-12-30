//! Running the language's own security tool, and being honest about when it did not run.
//!
//! Four tree-sitter rules across four languages is a start, not a security review. Every ecosystem
//! already has a tool that knows its own traps — bandit, gosec, brakeman — and the useful thing `sv`
//! can do is run it and read the result, rather than re-implement a hundred rules badly in Rust.
//!
//! Three decisions shape this, and each one is a way of not lying:
//!
//! **A tool that is not installed reports *not run*, and says how to install it.** Never a clean
//! pass. This is the entire reason the adapters are a data file with a `Gap` attached rather than a
//! shell script: a script that skips a missing binary produces a report that looks identical to one
//! where the tool ran and found nothing, and the second is the one everybody assumes.
//!
//! **SARIF and nothing else.** Every tool is asked for SARIF 2.1.0. One output parser that is
//! trusted is worth more than five that are nearly right, and a tool that cannot emit SARIF is not
//! listed yet rather than parsed by guesswork.
//!
//! **The tool's rule ids map to requirements one at a time.** Crediting every requirement a tool
//! knows about to every run of it would make one clean bandit run look like an assessment of Python
//! injection, secrets, weak hashing and debug mode at once. A finding whose rule id is not in the
//! map carries no requirement, which is a fair thing to be and is shown as such.

use crate::finding::{Confidence, Finding, Location, Severity};
use crate::secrets::{SecretRules, redact_text};
use crate::verified::Verified;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
// Only the Unix locator resolves the program's path (backlog 0628).
#[cfg(unix)]
use sv_frameworks::paths::Canonical;

pub mod rules_folder;
pub mod what_it_read;
use what_it_read::{ReadList, unread_by_trivy};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invocation {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct Adapter {
    pub id: String,
    pub name: String,
    /// The language this tool reads, several separated by commas when one tool reads them all the
    /// same way (CodeQL's JavaScript extractor reads TypeScript too), or `*` for one that reads
    /// several and runs a different pack of rules for each.
    pub language: String,
    /// How to ask whether the tool is here at all.
    pub version: Invocation,
    /// A step run before `run`, for a tool that works in two: CodeQL builds a database of the code
    /// and then analyzes it, and ConfigVet's Trivy looks once and then writes what it saw as SARIF. It writes no
    /// findings `sv` reads, only the list of files read (`scanned_is`); if it fails, the tool did not run.
    #[serde(default)]
    pub prepare: Option<Invocation>,
    /// The exit codes besides 0 with which `prepare` says that it ran to the end. Any other is a failure.
    #[serde(default)]
    pub prepare_exits: Vec<i32>,
    pub run: Invocation,
    /// What to tell somebody who wants it and does not have it.
    pub install: String,
    /// The same, for one kind of computer (`macos`, `linux`, as Rust names them), where the general
    /// hint fails there: `pip install` is refused by the Python Homebrew installs on a Mac and by recent
    /// Debian and Ubuntu (PEP 668). Each is the middle of a sentence, `run `…``. Given only for a
    /// package checked to exist where it says (`docs/GAP-ANALYSIS.md`, 5.3).
    #[serde(default)]
    pub install_on: BTreeMap<String, String>,
    #[serde(default)]
    pub note: String,
    /// The version its flags were measured at, offline and against an app's own settings, when the entry says
    /// (ConfigVet's tools, backlog 0746): a report names the version that ran beside it, and says when they differ.
    #[serde(default)]
    pub measured_version: Option<String>,
    /// Set for a tool handed `{files}`, whose names are relative: it is started inside the private copy of
    /// those files. A tool without it is started in an empty folder made for the run. No tool is started inside
    /// the app's own folder (ADR-165).
    #[serde(default)]
    pub working_directory: Option<String>,
    /// Whether this tool reaches the network. `sv` itself never does; one that does is named.
    #[serde(default)]
    pub network: bool,
    /// The tool's own rule ids, mapped to what each detects and the requirements it is about.
    #[serde(default)]
    pub rules: BTreeMap<String, MappedRule>,
    /// Names of settings files this tool obeys from the folder it runs in, whatever it is told on its command
    /// line: files that can turn its checks off without its report saying so and, for Checkov, name Python of
    /// the app's for it to load and run (`external-checks-dir`). Reproduced on 23 December 2026: `cv check` with
    /// Checkov installed ran a Python file of the folder it was checking. Since then the tool runs in a private
    /// copy of the files it is handed (ADR-165), where no such file of the app's is. A handed file with one of
    /// these names is the one way it could be, so such a file is left out of the copy, and the tool's line says so.
    #[serde(default)]
    pub switched_off_by: Vec<String>,
    /// Credit a clean run only with the rules its report says were run. For a tool that runs a
    /// chosen suite rather than every rule it has, the map can know rules the suite left out, and a
    /// clean run is evidence about none of those.
    #[serde(default)]
    pub credit_loaded_only: bool,
    /// Arguments added to `run` only for an app a condition may hold for, put just before its `--`.
    /// Semgrep's AI pack is one: its rules are about code that calls a model, so it is left out of a
    /// run only when the app is known not to use AI. When nobody has said, it runs, because its rules
    /// can only ever find something and on code that calls no model they find nothing.
    #[serde(default)]
    pub conditional_args: Vec<ConditionalArgs>,
    /// Set for every command this adapter starts. Semgrep's is `SEMGREP_ENABLE_VERSION_CHECK=0`,
    /// which stops it asking semgrep.dev whether a newer semgrep is out.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// How long this tool may run, in seconds, before it is stopped: `TOOL_SECONDS` when not given.
    #[serde(default)]
    pub time_limit_seconds: Option<u64>,
    /// Another program run in this one's place when this one is not installed.
    #[serde(default)]
    pub stand_in: Option<StandIn>,
    /// The exit codes with which this tool says it ran to the end, whether it found something or
    /// not, from its own source. Any other ending (another code, or a signal) is a failure, and its
    /// report is not read: a tool that stopped part way can leave a report that looks clean.
    pub finished_exits: Vec<i32>,
    /// Set for a tool that reads the app's folder for itself and was shown to follow a link in it
    /// to a file outside the app (gosec 2.22.9 and Brakeman 8.1.0, each given a linked `.go` or
    /// `.rb` file, 8 October 2026; CodeQL 2.27.2 did not). `sv`'s own listing never follows a link,
    /// so such a tool is not run over an app that holds one, with the links named, rather than
    /// reading, and quoting into the report, code that is not the app's. A tool handed `{files}`
    /// never needs it: it reads only what it is given.
    #[serde(default)]
    pub follows_links: bool,
    /// Text on a line of the tool's stderr that is followed by the name of a file it read
    /// (gosec's `Checking file: `), for a tool whose report never says what it read. While set, a
    /// code file of the tool's language the log never names was not read, and a run that names
    /// none read nothing; a log longer than `sv` keeps says so instead of guessing.
    #[serde(default)]
    pub read_log_prefix: Option<String>,
    /// Lines on the tool's stderr that mean part of its run did not happen, each with what it
    /// means in words the owner can act on. A run whose stderr holds one is not credited as
    /// clean; its findings still stand.
    #[serde(default)]
    pub unfinished_when: Vec<Unfinished>,
    /// How this tool is given its rules from files instead of fetching them, when `rules_folder` is set (ADR-182).
    #[serde(default)]
    pub rules_files: Option<rules_folder::RulesFiles>,
    /// The person's folder of rules they downloaded. Set for a run (`Adapters::reading_rules_from`), never in the data.
    #[serde(skip)]
    pub rules_folder: Option<PathBuf>,
    /// When it must have finished, for a check that has a time limit of its own (`Adapters::finishing_by`).
    #[serde(skip)]
    pub finish_by: Option<std::time::Instant>,
    /// The `[tools]` setting in stackvet.toml that turns this tool on, for a tool that runs only
    /// when the owner says so (CodeQL, whose license allows only some uses; ADR-115). Off, it is not
    /// run and not named. Absent for a tool that runs whenever the outside tools do.
    #[serde(default)]
    pub opt_in: Option<String>,
    /// The name of the report the tool writes inside `{database}`, for a tool that is given a folder for its report
    /// rather than a file: Checkov 3.4.6 makes the folder its `--output-file-path` names and writes
    /// `results_sarif.sarif` in it, whatever the name given (21 November 2026, backlog 0693). The report is moved to
    /// where every other tool's is before it is read, and read as theirs is, so a link in its place is still refused.
    #[serde(default)]
    pub report_in_database: Option<String>,
    /// How the file at `{scanned}` says which files the tool read, for a tool whose list is not written as Semgrep's is.
    #[serde(default)]
    pub scanned_is: ReadList,
    /// The name of the list of what it read, for a tool that writes that inside `{database}` too, beside
    /// `report_in_database`. It is moved to where `{scanned}` is before it is read.
    #[serde(default)]
    pub list_in_database: Option<String>,
    /// What `{list_config}` holds: settings for a `prepare` that only lists what the tool reads. ConfigVet's
    /// kube-linter is given one check that finds something in every object, so that its report names each one.
    #[serde(default)]
    pub list_settings: Option<String>,
    /// Set for a tool whose report marks its run unsuccessful whenever it found something, as its way of failing a
    /// build: kube-linter 0.8.3 wrote `executionSuccessful` false with every finding and true with none (10 December
    /// 2026, backlog 0734). For such a tool that mark is disregarded only in a report holding findings; an error it
    /// names, and the mark on a report with none, still keep the run from counting as whole.
    #[serde(default)]
    pub unsuccessful_when_found: bool,
}

/// A line a tool writes when part of its run did not happen, and what it means.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unfinished {
    /// Text a line of its stderr contains.
    pub contains: String,
    /// What that line means, as the report says it.
    pub means: String,
}

/// A program that reads the same rules and writes the same report as an adapter's own, run when
/// the adapter's own program is not installed: Opengrep for semgrep (DESIGN, "Opengrep in
/// semgrep's place"). Only when it is missing, never when it is here and will not start: that is
/// something for the owner to fix, and working around it quietly would hide it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandIn {
    pub name: String,
    /// Replaces the adapter's command for asking its version and for running it.
    pub command: String,
    /// Arguments the stand-in refuses, left out when it runs. Opengrep stops at `--metrics=off` as
    /// an option it does not know; it has no usage reporting to turn off.
    #[serde(default)]
    pub leave_out: Vec<String>,
}

/// Which program ran when it was a stand-in, and the sentence the report says it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoodIn {
    pub name: String,
    pub why: String,
}

/// Arguments for `run` that apply unless `condition` is known not to hold for the app.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionalArgs {
    /// A condition's name as the applicability data writes it: `ai`.
    pub condition: String,
    pub args: Vec<String>,
}

impl Adapter {
    /// `run`'s arguments for an app, leaving out those whose condition is in `not_holding`.
    pub fn run_args(&self, not_holding: &BTreeSet<String>) -> Vec<String> {
        let extra: Vec<String> = self
            .conditional_args
            .iter()
            .filter(|c| !not_holding.contains(&c.condition))
            .flat_map(|c| c.args.iter().cloned())
            .collect();
        let mut args = self.run.args.clone();
        let at = args.iter().position(|a| a == "--").unwrap_or(args.len());
        args.splice(at..at, extra);
        args
    }

    /// This adapter with its stand-in's name and command, and without the arguments it refuses.
    pub fn standing_in(&self) -> Option<Adapter> {
        let other = self.stand_in.as_ref()?;
        let keep = |args: &[String]| -> Vec<String> {
            args.iter()
                .filter(|a| !other.leave_out.contains(a))
                .cloned()
                .collect()
        };
        let mut adapter = self.clone();
        adapter.name = other.name.clone();
        adapter.version.command = other.command.clone();
        adapter.run.command = other.command.clone();
        adapter.run.args = keep(&self.run.args);
        for c in &mut adapter.conditional_args {
            c.args = keep(&c.args);
        }
        adapter.stand_in = None;
        Some(adapter)
    }
}

/// One of a tool's rules: what it detects, and which requirements that is evidence about.
///
/// `what` exists so the citation can be checked. A bare id-to-id mapping gives a guard nothing to
/// compare, and every citation in `adapters.json` was wrong before one existed — `V1.2.1` is output
/// encoding and was cited for SQL injection by seven rules, because nothing ever read the
/// requirement back. `crates/sv-check/tests/citations.rs` now does.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MappedRule {
    /// Plain language, and compared against the requirement's own words by the citation guard.
    pub what: String,
    pub requirements: Vec<String>,
    /// Requirements a finding of this rule is evidence against, and a run that finds nothing is
    /// evidence of nothing about. A pattern can show a control missing without being able to show it
    /// present: no user input reaching a system prompt is not an enforced instruction hierarchy
    /// (AISVS C2.1.6). So these are carried on a finding and never credited by a clean run.
    #[serde(default)]
    pub findings_against: Vec<String>,
    /// The languages the rule is written for, in `sv`'s names, with `*` for any file. Only read for
    /// a tool that covers several languages (`language: "*"`): a clean run of it is evidence only
    /// about rules that were written for a language this app is in.
    #[serde(default)]
    pub languages: Vec<String>,
    /// The files the rule reads, from its own `paths.include`, when it reads only some: Rails
    /// template rules read `*.erb`, nginx rules `*.conf`. Semgrep applies these to files named on
    /// its command line as well as to a folder, so a rule none of whose files it was handed ran over
    /// nothing, and a clean run is no evidence about it (ADR-018, Later, 7 October 2026). Empty: any
    /// file of its language.
    #[serde(default)]
    pub targets: Vec<String>,
    /// The files it never reads, from its `paths.exclude`.
    #[serde(default)]
    pub skips: Vec<String>,
    /// The web framework the rule is written for, when it is written for one: Semgrep's Django rule for a
    /// form with no `{% csrf_token %}` fires on a Flask app's Jinja form that carries its token in a hidden
    /// input (backlog 0521). A hit is listed apart when the app's package lists say it does not use it.
    #[serde(default)]
    pub framework: Option<RuleFramework>,
}

/// A framework a rule is written for, and how its use shows in an app's package lists.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleFramework {
    /// Its name as a person says it ("Django").
    pub name: String,
    /// The package lists that would name it, by `sv_scan`'s name for them ("Python", "npm", "Ruby").
    pub ecosystem: String,
    /// The packages any one of which means the app uses it, compared without regard to case, `-` and `_`.
    pub packages: Vec<String>,
}

impl MappedRule {
    /// Whether the rule reads this file, a path relative to the app's folder, as its `targets` and
    /// `skips` say.
    pub fn reads(&self, file: &str) -> bool {
        let any = |globs: &[String]| globs.iter().any(|g| path_matches(g, file));
        (self.targets.is_empty() || any(&self.targets)) && !any(&self.skips)
    }
}

/// A semgrep `paths` pattern against a path relative to the app's folder, as gitignore reads one: a
/// pattern with no `/` in it matches the name of the file or of any folder it is in; one with a `/`
/// matches the whole path. The wildcards are git's, as `sv_scan::glob` reads them (backlog 0456).
pub fn path_matches(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_start_matches('/').trim_end_matches('/');
    if pattern.contains('/') {
        sv_scan::glob::matches(pattern, path)
    } else {
        path.split('/')
            .any(|name| sv_scan::glob::matches(pattern, name))
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AdapterFile {
    #[serde(rename = "_comment", default)]
    _comment: String,
    adapters: Vec<Adapter>,
}

#[derive(Debug)]
pub struct Adapters {
    adapters: Vec<Adapter>,
}

/// A placeholder in an adapter's arguments that this code knows how to fill.
///
/// `{files}` stands alone and becomes one argument per code file in the app, relative to it, for a
/// tool that decides by itself which files in a folder to skip (see `code_files`). `{scanned}` is
/// where such a tool writes the list of files it read, which is checked against the list it was
/// given.
///
/// `{database}` is a folder for a tool's own working state between `prepare` and `run`, made fresh
/// for each run and removed afterwards.
///
/// `{config}` is an empty settings file `sv` writes for the run, in the tool's private folder, for
/// a tool that otherwise reads one from the app's own folder (Brakeman's `config/brakeman.yml`,
/// which can turn its checks off with no trace in the report). Given a settings file of `sv`'s, the
/// tool reads the app's not at all.
///
/// `{list_config}` is a second one, for a `prepare` that only lists what the tool reads; the entry says what it holds
/// (`list_settings`).
const PLACEHOLDERS: &[&str] = &[
    "{dir}",
    "{output}",
    "{files}",
    "{scanned}",
    "{database}",
    "{config}",
    "{list_config}",
];

/// What `{config}` holds: a settings file with nothing in it, in the shape every YAML reader takes
/// as an empty table.
pub const EMPTY_SETTINGS: &str = "--- {}\n";

/// How much a list of file names may add to a command line. Well inside the smallest limit of the
/// systems this runs on (macOS allows 1 MiB for arguments and environment together).
const MOST_FILE_ARGUMENT_BYTES: usize = 256 * 1024;

impl Adapters {
    pub fn load(path: &Path) -> Result<Self> {
        let file: AdapterFile = sv_frameworks::data::read_json(path)?;

        for adapter in &file.adapters {
            // The commands come from this repository rather than from the app, so this is not the
            // last line of defense — but a security tool that can be made to run something else by
            // an edit to a data file would be a poor advertisement, and the check costs nothing.
            for command in [&adapter.version.command, &adapter.run.command]
                .into_iter()
                .chain(adapter.prepare.as_ref().map(|p| &p.command))
                .chain(adapter.stand_in.as_ref().map(|s| &s.command))
            {
                if command.is_empty()
                    || command.contains(['/', '\\', ';', '|', '&', '$', '`', '\n', '\r', ' '])
                {
                    anyhow::bail!(
                        "adapter `{}` names a command that is not a plain program name: {command:?}",
                        adapter.id
                    );
                }
            }
            for arg in adapter
                .run
                .args
                .iter()
                .chain(adapter.prepare.iter().flat_map(|p| &p.args))
            {
                let unknown = arg
                    .match_indices('{')
                    .filter_map(|(i, _)| arg[i..].find('}').map(|j| &arg[i..=i + j]))
                    .find(|p| !PLACEHOLDERS.contains(p));
                if let Some(p) = unknown {
                    anyhow::bail!("adapter `{}` uses an unknown placeholder {p}", adapter.id);
                }
                if arg.contains("{files}") && arg != "{files}" {
                    anyhow::bail!(
                        "adapter `{}` puts {{files}} inside another argument: {arg:?}",
                        adapter.id
                    );
                }
            }
            for (rule_id, rule) in &adapter.rules {
                if let Some(f) = &rule.framework
                    && (f.name.trim().is_empty()
                        || f.ecosystem.trim().is_empty()
                        || f.packages.is_empty())
                {
                    anyhow::bail!(
                        "adapter `{}` rule `{rule_id}` names a framework without its name, its \
                         package lists, or a package",
                        adapter.id
                    );
                }
                if let Some(both) = rule
                    .findings_against
                    .iter()
                    .find(|r| rule.requirements.contains(r))
                {
                    anyhow::bail!(
                        "adapter `{}` rule `{rule_id}` names {both} both as credited by a clean run \
                         and as only ever a finding",
                        adapter.id
                    );
                }
            }
            for c in &adapter.conditional_args {
                if sv_frameworks::Condition::from_name(&c.condition).is_none() {
                    anyhow::bail!(
                        "adapter `{}` adds arguments for an unknown condition `{}`",
                        adapter.id,
                        c.condition
                    );
                }
                if c.args.is_empty() || c.args.iter().any(|a| a.contains(['{', '}'])) {
                    anyhow::bail!(
                        "adapter `{}` adds no arguments, or a placeholder, for `{}`",
                        adapter.id,
                        c.condition
                    );
                }
                if !adapter.run.args.iter().any(|a| a == "--") {
                    anyhow::bail!(
                        "adapter `{}` adds arguments for `{}` and has no `--` to put them before",
                        adapter.id,
                        c.condition
                    );
                }
            }
            if let Some(wrong) = rules_folder::wrong_with(adapter)
                .or_else(|| what_it_read::wrong_with(adapter).map(Into::into))
            {
                anyhow::bail!("adapter `{}` {wrong}", adapter.id);
            }
            if let Some(other) = &adapter.stand_in {
                // A stand-in replaces one command; a tool run in two steps has two.
                if adapter.prepare.is_some() {
                    anyhow::bail!(
                        "adapter `{}` has a stand-in and a step before it runs",
                        adapter.id
                    );
                }
                // An argument to leave out that is not there is one the stand-in will be handed
                // after the adapter's arguments are edited, and it will refuse it.
                let all: Vec<&String> = adapter
                    .run
                    .args
                    .iter()
                    .chain(adapter.conditional_args.iter().flat_map(|c| &c.args))
                    .collect();
                if let Some(missing) = other.leave_out.iter().find(|a| !all.contains(a)) {
                    anyhow::bail!(
                        "adapter `{}` leaves {missing:?} out for its stand-in and does not pass it",
                        adapter.id
                    );
                }
            }
            // Only a tool given the folder walks it; one handed the files reads what it is given.
            if adapter.follows_links && adapter.run.args.iter().any(|a| a == "{files}") {
                anyhow::bail!(
                    "adapter `{}` is handed {{files}} and says it follows links, which only a tool \
                     given the folder can do",
                    adapter.id
                );
            }
            if adapter
                .read_log_prefix
                .as_deref()
                .is_some_and(|p| p.trim().is_empty())
            {
                anyhow::bail!(
                    "adapter `{}` names an empty prefix for the files its log says it read",
                    adapter.id
                );
            }
            if let Some(line) = adapter
                .unfinished_when
                .iter()
                .find(|u| u.contains.trim().is_empty() || u.means.trim().is_empty())
            {
                anyhow::bail!(
                    "adapter `{}` names a line that means its run did not finish without the text \
                     or the meaning: {line:?}",
                    adapter.id
                );
            }
            if let Some(name) = adapter
                .env
                .keys()
                .find(|k| k.is_empty() || k.contains(['=', '\0']))
            {
                anyhow::bail!(
                    "adapter `{}` sets an environment variable with no usable name: {name:?}",
                    adapter.id
                );
            }
            // The file names are relative to the app, so the tool has to be started inside it.
            if let Some(name) = &adapter.report_in_database
                && (name.is_empty()
                    || name.contains(['/', '\\'])
                    || name.starts_with('.')
                    || !adapter.run.args.iter().any(|a| a.contains("{database}")))
            {
                anyhow::bail!(
                    "adapter `{}` reads its report from {{database}} without a plain file name, or without \
                     giving the tool {{database}}",
                    adapter.id
                );
            }
            if adapter.run.args.iter().any(|a| a == "{files}")
                != adapter.working_directory.is_some()
            {
                anyhow::bail!(
                    "adapter `{}` must be given {{files}} and a working directory together: the files' names are \
                     relative to the private copy it is started in, and a tool given the folder is started \
                     outside it",
                    adapter.id
                );
            }
        }
        Ok(Adapters {
            adapters: file.adapters,
        })
    }

    pub fn all(&self) -> &[Adapter] {
        &self.adapters
    }

    /// The adapters a run uses: every one, less those whose `opt_in` setting is not turned on
    /// (ADR-115). What is left out is not run and not named, as if `sv` did not know it.
    pub fn opted_in(&self, turned_on: impl Fn(&str) -> bool) -> Adapters {
        Adapters {
            adapters: self
                .adapters
                .iter()
                .filter(|a| a.opt_in.as_deref().is_none_or(&turned_on))
                .cloned()
                .collect(),
        }
    }

    /// These, each given its rules from `folder` when it is one that fetches them (ADR-182).
    pub fn reading_rules_from(mut self, folder: &Path) -> Self {
        for adapter in &mut self.adapters {
            adapter.rules_folder = Some(folder.to_path_buf());
        }
        self
    }

    /// These, each stopped if it has not finished by then: one slow tool then costs its own answer, not the whole check's.
    pub fn finishing_by(mut self, when: std::time::Instant) -> Self {
        for adapter in &mut self.adapters {
            adapter.finish_by = Some(when);
        }
        self
    }

    /// The conditions some adapter adds arguments for that are known not to hold for this app, given
    /// how the app answers each (`Some(false)` known not to hold, `None` nobody has settled). Only a
    /// known "no" leaves arguments out: semgrep's AI pack still runs for an app nobody has said
    /// anything about, because its rules can only ever find something.
    pub fn not_holding(
        &self,
        answer: impl Fn(sv_frameworks::Condition) -> Option<bool>,
    ) -> BTreeSet<String> {
        self.adapters
            .iter()
            .flat_map(|a| &a.conditional_args)
            .filter(|c| {
                sv_frameworks::Condition::from_name(&c.condition)
                    .is_some_and(|condition| answer(condition) == Some(false))
            })
            .map(|c| c.condition.clone())
            .collect()
    }

    /// The adapters worth trying for an app containing these languages.
    pub fn for_languages<'a>(&'a self, languages: &[String]) -> Vec<&'a Adapter> {
        self.adapters
            .iter()
            .filter(|a| a.language == "*" || languages.iter().any(|l| a.reads(l)))
            .collect()
    }
}

impl Adapter {
    /// Whether this tool reads a language, by `sv`'s name for it.
    pub fn reads(&self, language: &str) -> bool {
        self.language == "*" || self.language.split(',').any(|l| l.trim() == language)
    }

    /// What the tool reads, in the words a report uses.
    pub(crate) fn subject(&self) -> String {
        if self.language == "*" {
            "code".to_owned()
        } else {
            self.language.replace(',', " and ")
        }
    }
}

/// What happened when an adapter was asked to run.
#[must_use = "what happened when a tool was asked to run is said in the report"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It ran and produced a report. `loaded` is every rule id the report says was run, whether or
    /// not it found anything.
    Ran {
        findings: Vec<Finding>,
        loaded: BTreeSet<String>,
        /// Every way the tool was told to look away from part of the app, in plain words. Empty
        /// is the only state in which finding nothing is evidence of anything.
        looked_away: Vec<String>,
        /// The program that ran, when it was the adapter's stand-in rather than its own.
        stood_in: Option<StoodIn>,
        /// The files it was handed by name, relative to the app's folder; empty when it was given
        /// the folder. A rule that reads only some files is evidence only when one of these is one.
        handed: Vec<String>,
    },
    /// It did not run, and this is why, in words somebody can act on, and what kind of reason it is.
    NotRun { why: String, cause: NotRunCause },
}

/// What kind of reason an outside tool did not run, for a program reading the report (backlog 226,
/// part 2, item 20): `why` says the same to a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotRunCause {
    /// Its program is not on this computer.
    NotInstalled,
    /// It was started, or about to be, and did not finish: it would not start, failed, was given
    /// too long, was stopped with Ctrl-C, or `sv` could not get ready for it.
    Stopped,
    /// It finished and left no report `sv` could read.
    CouldNotRead,
    /// `sv`'s own rule kept it from running: a link in the app, too many files to name, or a
    /// program of its inside the app or found only through a relative `PATH` entry.
    LeftOut,
    /// The app has no code it could be given.
    NothingToRead,
}

#[derive(Debug, Default)]
pub struct AdapterRun {
    pub findings: Vec<Finding>,
    /// Adapters that were satisfied: they ran over the app and reported nothing.
    pub verified: Vec<Verified>,
    /// Adapter id, why it did not run, and what kind of reason that is. Never folded into "found
    /// nothing".
    pub not_run: Vec<(String, String, NotRunCause)>,
    /// Adapters that ran over everything they read, found something or not.
    pub ran: Vec<String>,
    /// Adapters that ran but did not look at all of the app (told not to, or unable to), and why. One
    /// that also found nothing is in `not_run` as well, as the report has always said it.
    pub partly: Vec<(String, String)>,
    /// Adapters whose stand-in ran in place of their own program, and the sentence saying so.
    pub stood_in: Vec<(String, String)>,
    /// Each adapter asked, by id, with what its tool was and how its run went (`ToolRun`).
    pub tools: Vec<(String, ToolRun)>,
    /// Each adapter that ran, by id, with the rules its report says ran, found or not: what a
    /// credit resting on some of its rules reads (`template_escaping`, backlog 0613).
    pub loaded: Vec<(String, BTreeSet<String>)>,
}

/// Whether the tool is here, and whether it works.
///
/// Two different answers with two different remedies, and telling somebody to install a tool they
/// already have is worse than saying nothing. Found by running this: semgrep is installed on the
/// machine that wrote it and cannot start under the sandbox, and the first version of this reported
/// it as missing and told the owner to install it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    /// Nothing by that name could be started.
    Missing,
    /// It is here, and asking it for its version did not work.
    Broken {
        detail: String,
    },
    Ready,
}

pub fn presence(adapter: &Adapter) -> Presence {
    // Asked from a folder made for the asking, never from wherever the person is, which may be the app
    // (`run_one_recorded` says why). Without one, from the temporary folder itself.
    let own = PrivateFolder::new_in(&scratch_dir()).ok();
    let start_in = own
        .as_ref()
        .map_or_else(scratch_dir, |f| f.path().to_path_buf());
    presence_of(adapter, Path::new(&adapter.version.command), &start_in).0
}

/// `presence`, asking the program at `program` (where `located` found it), with the first line it
/// answered, stdout before stderr, for the report to say which version ran.
fn presence_of(adapter: &Adapter, program: &Path, start_in: &Path) -> (Presence, Option<String>) {
    let mut command = Command::new(program);
    command.args(&adapter.version.args).current_dir(start_in);
    let limit = adapter
        .time_limit_seconds
        .unwrap_or(VERSION_SECONDS)
        .min(VERSION_SECONDS);
    let ran = finish(
        prepared(&mut command, adapter).stdout(std::process::Stdio::piped()),
        limit,
    );
    let version = ran.as_ref().ok().and_then(|ran| {
        [&ran.stdout, &ran.stderr]
            .into_iter()
            .flat_map(|text| text.lines())
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(str::to_owned)
    });
    let presence = judge_presence(ran.ok().map(|ran| {
        if ran.timed_out {
            (
                None,
                format!(
                    "it did not answer within {} when asked its version",
                    minutes(limit)
                ),
            )
        } else if ran.interrupted {
            (None, STOPPED_WITH_CTRL_C.to_owned())
        } else {
            (ran.code, ran.stderr)
        }
    }));
    (presence, version)
}

/// How long an outside tool may run before it is stopped, unless its entry says otherwise: half an
/// hour. CodeQL builds a database of the code before it reads it, and on a large app that takes
/// minutes; a tool still running after half an hour is stuck, and `sv` would otherwise wait for it
/// for ever (the deep review's improvement 3).
pub const TOOL_SECONDS: u64 = 30 * 60;
/// How long a tool may take to say its version.
const VERSION_SECONDS: u64 = 60;

/// Why a tool did not run, or did not finish, once somebody asked `sv` to stop.
const STOPPED_WITH_CTRL_C: &str = "the run was stopped with Ctrl-C";

/// The owner's environment variables an outside tool is handed, and no others: where programs are,
/// where the home and temporary folders are, the language, a proxy and certificates the computer
/// needs to reach anything, and where Java, Go, and Python keep what they need. Everything else in
/// the owner's environment (keys for services, tokens, settings for other programs) is left out:
/// a tool reading somebody's code needs none of it, and Semgrep, given a token for its service, would
/// use it.
const PASSED_ON: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TMPDIR",
    "TMP",
    "TEMP",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "REQUESTS_CA_BUNDLE",
    "JAVA_HOME",
    "GOPATH",
    "GOROOT",
    "GOCACHE",
    "GOMODCACHE",
    "VIRTUAL_ENV",
    // Windows: where the system is, how programs are found, and where the user's folders are.
    "SystemRoot",
    "PATHEXT",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "ComSpec",
];

/// `command` with the environment an outside tool is given: only `PASSED_ON` from the owner's, then
/// `GOTOOLCHAIN=local`, so a Go tool uses the Go installed here rather than fetching and running the
/// one an app's `go.mod` asks for, then the adapter's own settings, and last git's override of the
/// program an app's repository may name (`git::ENV_OVERRIDES`, ADR-032), which no adapter can undo.
fn prepared<'c>(command: &'c mut Command, adapter: &Adapter) -> &'c mut Command {
    command.env_clear();
    for name in PASSED_ON {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.env("GOTOOLCHAIN", "local");
    command.envs(&adapter.env);
    command.envs(crate::git::ENV_OVERRIDES);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    command
}

/// A limit as a person says it: "30 minutes", "2 seconds".
fn minutes(seconds: u64) -> String {
    match seconds {
        1 => "1 second".to_owned(),
        s if s < 120 => format!("{s} seconds"),
        s => format!("{} minutes", s / 60),
    }
}

/// What became of a tool run under a time limit.
struct Finished {
    /// Its exit code: `None` when it was stopped by a signal, by the limit, or by Ctrl-C.
    code: Option<i32>,
    stderr: String,
    /// What it wrote to stdout, when stdout was piped: only the version question pipes it, since a
    /// tool's version is its first line there (backlog 226, part 2, item 14).
    stdout: String,
    timed_out: bool,
    /// Stopped, with everything it started, because the person pressed Ctrl-C (`stop_when`).
    interrupted: bool,
}

/// What `sv` says when somebody has asked it to stop: set once, by the program, before any tool
/// runs (`sv` passes `sv_run::interrupted`, whose handler catches Ctrl-C). Until it is set, nothing
/// is asked to stop.
static ASKED_TO_STOP: std::sync::OnceLock<fn() -> bool> = std::sync::OnceLock::new();

/// From here on, a tool still running when `asked` says so is stopped with everything it started,
/// and no other tool is started. A tool leads a process group of its own (`prepared`), so Ctrl-C at
/// the terminal reaches `sv` alone: before this, `sv` ended where it stood and the tool ran on with
/// no limit, its private folder and the report folder's lock left behind (the review of 8 October
/// 2026, item 1).
pub fn stop_when(asked: fn() -> bool) {
    let _ = ASKED_TO_STOP.set(asked);
}

/// Whether somebody has asked `sv` to stop (`stop_when`).
pub fn asked_to_stop() -> bool {
    ASKED_TO_STOP.get().is_some_and(|asked| asked())
}

/// How much of a tool's stderr is kept; the rest is read and let go, so the tool never waits on a
/// full pipe.
const STDERR_KEPT: usize = 64 * 1024;

/// Runs `command`, stopping it, and everything it started, when it has run for `seconds` or when
/// somebody asks `sv` to stop.
fn finish(command: &mut Command, seconds: u64) -> std::io::Result<Finished> {
    finish_unless(command, seconds, &asked_to_stop)
}

/// What a program writes to one of its outputs, the first `STDERR_KEPT` bytes, sent when that output closes.
///
/// With no output to read, as when the program was told to throw it away, the sending end is dropped here, so whoever
/// waits knows at once that nothing will come. It was kept until the wait was over, and every run of a tool ended with
/// two seconds of waiting for nothing (backlog 1030).
fn kept_from(
    output: Option<impl std::io::Read + Send + 'static>,
) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (sent, received) = std::sync::mpsc::channel();
    if let Some(mut output) = output {
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            let mut buffer = [0u8; 8192];
            while let Ok(n) = output.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                let room = STDERR_KEPT.saturating_sub(kept.len());
                kept.extend_from_slice(&buffer[..n.min(room)]);
            }
            let _ = sent.send(kept);
        });
    }
    received
}

/// `finish`, stopping the command early once `asked` says so, and not starting it at all when it
/// already has: every program a tool is (its version, its preparing, its run) starts here, so no
/// tool starts after Ctrl-C.
fn finish_unless(
    command: &mut Command,
    seconds: u64,
    asked: &dyn Fn() -> bool,
) -> std::io::Result<Finished> {
    if asked() {
        return Ok(Finished {
            code: None,
            stderr: String::new(),
            stdout: String::new(),
            timed_out: false,
            interrupted: true,
        });
    }
    let mut child = command.spawn()?;
    let stdout = kept_from(child.stdout.take());
    let stderr = kept_from(child.stderr.take());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    let (status, timed_out, interrupted) = loop {
        if let Some(status) = child.try_wait()? {
            break (Some(status), false, false);
        }
        if asked() {
            stop(&mut child);
            break (child.wait().ok(), false, true);
        }
        if std::time::Instant::now() >= deadline {
            stop(&mut child);
            break (child.wait().ok(), true, false);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    // A program the tool started may hold its stderr open after it ends; what came is enough.
    let stderr = stderr
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap_or_default();
    let stdout = stdout
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap_or_default();
    Ok(Finished {
        code: if timed_out || interrupted {
            None
        } else {
            status.and_then(|s| s.code())
        },
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        timed_out,
        interrupted,
    })
}

/// Stops a tool and every process it started: on Unix it leads a group of its own (`prepared`), and
/// the whole group is stopped, since Semgrep's work is done by a second program it starts.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// What a tool's version command showed: `None` when it could not be started at all, else its exit
/// code and what it wrote to stderr.
///
/// Exit status 127 with nothing said is the shell's "command not found", and is missing, not broken:
/// under amd64 emulation on an ARM Mac, starting a program that does not exist succeeds and the
/// child exits 127, so Semgrep and CodeQL, absent from the image, read as "installed and would not
/// start" until 29 September 2026 (found by the owner's comparison study). A tool that exits 127 and
/// says why (a wrapper whose interpreter is gone) did start, and stays broken with its words.
fn judge_presence(ran: Option<(Option<i32>, String)>) -> Presence {
    let Some((code, stderr)) = ran else {
        return Presence::Missing;
    };
    if code == Some(0) {
        return Presence::Ready;
    }
    let said = stderr.lines().find(|l| !l.trim().is_empty());
    if code == Some(127) && said.is_none() {
        return Presence::Missing;
    }
    // The whole line: it is cut to length only after the credentials in it are, by `said`, since
    // a value cut short loses the quote that marks where it ends, and with it its redaction.
    let detail = said
        .unwrap_or("it exited with an error and said nothing")
        .trim()
        .to_owned();
    Presence::Broken { detail }
}

pub fn is_installed(adapter: &Adapter) -> bool {
    presence(adapter) == Presence::Ready
}

/// Where the program a command names is, found through `PATH` as the system would find it, and
/// whether it is one `sv` runs over the app.
///
/// An adapter's command is a plain name, and a name is whatever `PATH` says. The tools are started
/// with the owner's `PATH` passed on (until 23 December 2026, in the app's folder; since then in a folder made
/// for the run, ADR-165), and that `PATH` can point into the app: a
/// virtual environment activated there puts `.venv/bin` first, and a relative entry (`.`, or an
/// empty one) names whatever is in the folder a program runs in. Either way `sv report --tools`
/// would run a program the app's author put there, with the owner's rights, in place of the tool
/// (the review of 8 October 2026, item 4). So the program is found here first, and refused when it
/// is inside the app or reachable only through a relative entry.
#[derive(Debug, Clone, PartialEq, Eq)]
// Only the Unix locator makes the variants other than `At`; elsewhere the program is run by name (backlog 0628).
#[cfg_attr(not(unix), allow(dead_code))]
enum Located {
    /// At this path, outside the app.
    At(PathBuf),
    /// Nowhere `sv` looks; `presence` then says the tool is not installed.
    Nowhere,
    /// Only through this `PATH` entry, which is relative.
    OnlyRelative(String),
    /// Inside the app's folder (links followed), at this path.
    InsideApp(PathBuf),
}

/// `located`, with `PATH` given rather than read, so it can be tested without changing the
/// process's own.
#[cfg(unix)]
fn located(command: &str, app_dir: &Path, path: Option<&std::ffi::OsStr>) -> Located {
    let app = app_dir
        .canonical()
        .unwrap_or_else(|_| app_dir.to_path_buf());
    let judge = |candidate: &Path| -> Option<Located> {
        if !runnable(candidate) {
            return None;
        }
        let real = candidate
            .canonical()
            .unwrap_or_else(|_| candidate.to_path_buf());
        Some(if real.starts_with(&app) {
            Located::InsideApp(real)
        } else {
            Located::At(real)
        })
    };
    // A path rather than a name is run as it is (the tests name their scripts this way; the data
    // file never does), and judged the same.
    if command.contains(['/', '\\']) {
        return judge(Path::new(command)).unwrap_or(Located::Nowhere);
    }
    let mut relative = None;
    for entry in path.map(std::env::split_paths).into_iter().flatten() {
        if entry.as_os_str().is_empty() || entry.is_relative() {
            // What such an entry names depends on the folder the program is started in, which
            // for most tools is the app's; `sv`'s own is the other possibility.
            if relative.is_none()
                && (runnable(&app_dir.join(&entry).join(command)) || runnable(&entry.join(command)))
            {
                relative = Some(if entry.as_os_str().is_empty() {
                    ".".to_owned()
                } else {
                    entry.display().to_string()
                });
            }
            continue;
        }
        if let Some(found) = judge(&entry.join(command)) {
            return found;
        }
    }
    match relative {
        Some(entry) => Located::OnlyRelative(entry),
        None => Located::Nowhere,
    }
}

/// Not unix: the program is run by name, as before. Windows finds programs through `PATHEXT` as
/// well as `PATH`, which this does not read.
#[cfg(not(unix))]
fn located(command: &str, _app_dir: &Path, _path: Option<&std::ffi::OsStr>) -> Located {
    Located::At(PathBuf::from(command))
}

/// A file somebody may run: the test `execvp` applies.
#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// An adapter's programs, each where `located` found it, or the name as given when it found
/// nothing (so `presence` says the tool is missing, as it always has).
#[derive(Debug, Clone)]
struct Programs {
    version: PathBuf,
    run: PathBuf,
    prepare: Option<PathBuf>,
}

impl Programs {
    /// Or, in words the owner can act on, why this adapter is not run: a program of its is inside
    /// the app, or on `PATH` only through a relative entry.
    fn of(adapter: &Adapter, app_dir: &Path) -> Result<Self, String> {
        let path = std::env::var_os("PATH");
        let find = |command: &str| -> Result<PathBuf, String> {
            match located(command, app_dir, path.as_deref()) {
                Located::At(program) => Ok(program),
                Located::Nowhere => Ok(PathBuf::from(command)),
                Located::OnlyRelative(entry) => Err(format!(
                    "{} is on PATH only through a relative entry (`{entry}`), which `sv` does not \
                     use to find a program: what it names depends on the folder a program happens \
                     to run in, and for the tools that is the app's. Put the folder {} is in on \
                     PATH in full, and run this again.",
                    adapter.name, adapter.name
                )),
                Located::InsideApp(program) => Err(format!(
                    "{} would run from inside the app ({}), and a program the app's folder holds \
                     is not one `sv` runs over it: whoever wrote the app could have put anything \
                     there. Install {} outside the app (to install it, {}), and run this again.",
                    adapter.name,
                    program.display(),
                    adapter.name,
                    adapter.install_hint()
                )),
            }
        };
        Ok(Programs {
            version: find(&adapter.version.command)?,
            run: find(&adapter.run.command)?,
            prepare: adapter
                .prepare
                .as_ref()
                .map(|p| find(&p.command))
                .transpose()?,
        })
    }
}

/// How to install a tool, as the middle of a sentence: a command to type is quoted and introduced,
/// and steps already written in words (CodeQL's download) are left as they are.
impl Adapter {
    /// How to install this tool on the computer `sv` is running on, as the middle of a sentence. In
    /// `sv`'s own container the computer is not the person's, so the general hint is given.
    pub fn install_hint(&self) -> String {
        let here = (std::env::var_os("SV_IN_CONTAINER").is_none()).then_some(std::env::consts::OS);
        self.install_hint_on(here)
    }

    /// How to install this tool on `os` (`macos`, `linux`), or anywhere when `None`.
    pub fn install_hint_on(&self, os: Option<&str>) -> String {
        match os.and_then(|os| self.install_on.get(os)) {
            Some(hint) => hint.clone(),
            None => install_step(&self.install),
        }
    }
}

fn install_step(install: &str) -> String {
    let program = install.split_whitespace().next().unwrap_or("");
    if ["pip", "pip3", "pipx", "go", "gem", "npm", "brew", "cargo"].contains(&program) {
        format!("run `{install}`")
    } else {
        install.to_owned()
    }
}

/// Runs one adapter over an app folder.
///
/// Never through a shell. The arguments are passed as a list, so nothing in a path can end the
/// command and start another — and the app folder's path is the one thing here that a stranger
/// might have chosen.
///
/// Everything the tool said that reaches the result is redacted with `rules`, as `sv`'s own findings
/// are: its findings' text and anything it wrote to stderr (see `redact_tool_text`).
pub fn run_one(
    adapter: &Adapter,
    app_dir: &Path,
    report_path: &Path,
    rules: &SecretRules,
) -> Outcome {
    run_one_for(adapter, app_dir, report_path, &BTreeSet::new(), rules)
}

/// `run_one`, leaving out the conditional arguments whose condition is known not to hold.
pub fn run_one_for(
    adapter: &Adapter,
    app_dir: &Path,
    report_path: &Path,
    not_holding: &BTreeSet<String>,
    rules: &SecretRules,
) -> Outcome {
    run_one_in(
        adapter,
        &sv_scan::files::Listing::of(app_dir),
        report_path,
        not_holding,
        rules,
    )
}

/// `run_one_for`, with the app's files from a listing already made.
pub fn run_one_in(
    adapter: &Adapter,
    listing: &sv_scan::files::Listing,
    report_path: &Path,
    not_holding: &BTreeSet<String>,
    rules: &SecretRules,
) -> Outcome {
    let mut record = ToolRun::default();
    run_one_recorded(
        adapter,
        listing,
        report_path,
        not_holding,
        rules,
        None,
        &mut record,
    )
}

/// `run_one_in` for a caller that chooses the files itself: `files`, relative to the app's folder, are what `{files}`
/// becomes, in place of the ones the adapter's language picks (`handed_files`). ConfigVet hands its tools the
/// deployment files it read (a Dockerfile is no language `sv_scan` names), so the tool reads what ConfigVet read and
/// nothing else. Everything else is `run_one_in`'s: where the program is, the time limit, the exit codes, the report,
/// what the tool was told to look away from, and redaction. With no files, it does not run, and says so.
pub fn run_one_handed(
    adapter: &Adapter,
    listing: &sv_scan::files::Listing,
    files: &[String],
    report_path: &Path,
    rules: &SecretRules,
) -> (Outcome, ToolRun) {
    let mut record = ToolRun::default();
    let outcome = run_one_recorded(
        adapter,
        listing,
        report_path,
        &BTreeSet::new(),
        rules,
        Some(files),
        &mut record,
    );
    (outcome, record)
}

/// What one outside tool was and how its run went, for a program reading the report (backlog 226,
/// part 2, item 14): enough to tell two runs apart when a tool's answer changed, and nothing of the
/// app. The arguments are the adapter's own, with `{dir}` and the like left unfilled, so no path
/// of the person's computer is kept; the version line is redacted like anything a tool says.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ToolRun {
    /// The program that ran: the adapter's own, or the stand-in that ran in its place.
    pub program: String,
    /// The first line it answered when asked its version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The arguments it was given, as the adapter writes them.
    pub args: Vec<String>,
    /// Its exit code, when it ran to the end; `None` when it did not run or was stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// From asking its version to reading its report, in milliseconds.
    pub took_ms: u64,
    /// The report it wrote, as it wrote it, for `--keep-tool-output` to keep beside the report
    /// (ADR-082, backlog 0229, part 4). Never in `report.json`: it holds the app's code, and is
    /// kept only when asked, redacted, in `seen.json`.
    #[serde(skip)]
    pub output: Option<String>,
    /// Its own list of what it read, as it wrote it, when whoever asked for the run compares it
    /// (`ReadList::ForTheCaller`). It names what is in the app, so it is never in `report.json` either.
    #[serde(skip)]
    pub read_list: Option<String>,
    /// The files its rules were read from, when it was given them that way (ADR-182).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<rules_folder::RulesRead>,
    /// Whether that report was kept in `seen.json`, for a program reading `report.json`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub output_kept: bool,
}

/// `run_one_in`, writing down in `record` which program ran, its version, its arguments, and its
/// exit code, as far as the run got.
fn run_one_recorded(
    adapter: &Adapter,
    listing: &sv_scan::files::Listing,
    report_path: &Path,
    not_holding: &BTreeSet<String>,
    rules: &SecretRules,
    given: Option<&[String]>,
    record: &mut ToolRun,
) -> Outcome {
    let app_dir = listing.root.as_path();
    let subject = adapter.subject();
    // A folder of this run's own, made new, for the tool to start in: its version command, its preparing step,
    // and its run. Started in the app's folder, or wherever the person stood (which is the app's folder for
    // `sv report .`), a tool obeys what it finds there: Checkov ran Python a `.checkov.yaml` named, and a
    // version manager's stand-in for a tool reads the nearest `.tool-versions`, which can name a program of the
    // app's to run in the tool's place (the review of 23 December 2026, items S1 and S4; ADR-165).
    let report_path =
        &std::path::absolute(report_path).unwrap_or_else(|_| report_path.to_path_buf());
    let own = match report_path.parent().map(PrivateFolder::new_in) {
        Some(Ok(own)) => own,
        other => {
            return Outcome::NotRun {
                why: format!(
                    "{} was not run: a private folder for it to start in could not be made beside its report{}",
                    adapter.name,
                    match other {
                        Some(Err(e)) => format!(" ({e})"),
                        _ => String::new(),
                    }
                ),
                cause: NotRunCause::Stopped,
            };
        }
    };
    // Where each program is, before anything is asked of it: one inside the app is never started,
    // not even for its version.
    let programs = match Programs::of(adapter, app_dir) {
        Ok(programs) => programs,
        Err(why) => {
            return Outcome::NotRun {
                why,
                cause: NotRunCause::LeftOut,
            };
        }
    };
    let (present, own_version) = presence_of(adapter, &programs.version, own.path());
    // Asked only when the adapter's own program is missing, so a stand-in never runs beside it.
    let other = match present {
        Presence::Missing => adapter.standing_in().map(|other| {
            let found = Programs::of(&other, app_dir).map(|programs| {
                let (presence, version) = presence_of(&other, &programs.version, own.path());
                (presence, programs, version)
            });
            (found, other)
        }),
        _ => None,
    };
    let (adapter, present, stood_in, programs, version) = match &other {
        Some((Ok((Presence::Ready, theirs, their_version)), other)) => (
            other,
            Presence::Ready,
            Some(StoodIn {
                name: other.name.clone(),
                why: format!(
                    "{} ran in place of {}, which is not installed on this computer.",
                    other.name, adapter.name
                ),
            }),
            theirs.clone(),
            their_version.clone(),
        ),
        _ => (adapter, present, None, programs, own_version),
    };
    let mut run_args = adapter.run_args(not_holding);
    record.program = adapter.name.clone();
    record.version = version.map(|line| said(rules, &line, PRESENCE_CHARS));
    record.args = run_args.clone();
    match present {
        Presence::Ready => {}
        Presence::Missing => {
            let also = match &other {
                Some((Ok((Presence::Missing, _, _)), other)) => format!(
                    " {}, which can run in its place, is not installed either.",
                    other.name
                ),
                Some((Ok((Presence::Broken { detail }, _, _)), other)) => format!(
                    " {}, which can run in its place, is installed and would not start. It said: \
                     {}",
                    other.name,
                    said(rules, detail, PRESENCE_CHARS)
                ),
                // The stand-in is inside the app, or only on a relative PATH entry; `why` names it.
                Some((Err(why), _)) => format!(" {why}"),
                _ => String::new(),
            };
            return Outcome::NotRun {
                why: format!(
                    "{} is not installed on this computer, so nothing here has checked the \
                     {subject} in this app the way it would have. To install it, {}; then run \
                     this again.{also}",
                    adapter.name,
                    adapter.install_hint()
                ),
                cause: NotRunCause::NotInstalled,
            };
        }
        Presence::Broken { detail } => {
            return Outcome::NotRun {
                why: format!(
                    "{} is installed and would not start, so nothing here has checked the \
                     {subject} in this app the way it would have. It said: {}",
                    adapter.name,
                    said(rules, &detail, PRESENCE_CHARS)
                ),
                cause: NotRunCause::Stopped,
            };
        }
    }

    // A tool that walks the folder itself follows a link to wherever it points; `sv` never does,
    // and what is on the other side is not the app's code to read, or to quote into its report.
    if adapter.follows_links && !listing.links.is_empty() {
        let shown: Vec<String> = listing
            .links
            .iter()
            .take(5)
            .map(|l| format!("`{l}`"))
            .collect();
        let more = listing.links.len().saturating_sub(shown.len());
        let one = listing.links.len() == 1;
        return Outcome::NotRun {
            why: format!(
                "{} was not run: it reads the app's folder for itself and follows a link to \
                 wherever it points, which `sv` never does, and this app holds {} link{} ({}{}). \
                 Remove {}, or put a copy of what {} points at in {} place, then run this again.",
                adapter.name,
                listing.links.len(),
                if one { "" } else { "s" },
                shown.join(", "),
                if more > 0 {
                    format!(", and {more} more")
                } else {
                    String::new()
                },
                if one { "it" } else { "them" },
                if one { "it" } else { "each" },
                if one { "its" } else { "their" },
            ),
            cause: NotRunCause::LeftOut,
        };
    }

    match rules_folder::given(adapter, run_args, app_dir, own.path(), record) {
        Ok(args) => run_args = args,
        Err(why) => {
            return Outcome::NotRun {
                why: format!("{} was not run: {why}.", adapter.name),
                cause: NotRunCause::CouldNotRead,
            };
        }
    }
    record.args = run_args.clone();

    let scanned_path = report_path.with_extension("scanned.json");
    let names_files = run_args.iter().any(|a| a == "{files}");
    let lists_scanned = run_args.iter().any(|a| a.contains("{scanned}"));
    // A list left behind by an earlier run would vouch for files this one never read.
    std::fs::remove_file(&scanned_path).ok();
    // A file with the name of a settings file the tool obeys is never given to it: in the folder the tool runs
    // in, it would be read as the tool's settings (`switched_off_by`).
    let obeyed = |file: &String| {
        Path::new(file).file_name().is_some_and(|name| {
            adapter
                .switched_off_by
                .iter()
                .any(|settings| name == settings.as_str())
        })
    };
    // A tool handed its files, by name or (ConfigVet's Trivy) as the folder holding them, reads a private copy of
    // those files and nothing else of the app's. A tool that reads a whole project for itself (gosec, Brakeman,
    // CodeQL) is given the app's own folder, as a full path, and is started outside it.
    let reads_copy = names_files || given.is_some();
    let (held_back, copied): (Vec<String>, Vec<String>) = if reads_copy {
        given
            .map_or_else(|| handed_files(listing, adapter), <[String]>::to_vec)
            .into_iter()
            .partition(obeyed)
    } else {
        (Vec::new(), Vec::new())
    };
    let files = if names_files {
        copied.clone()
    } else {
        Vec::new()
    };
    if names_files {
        if files.is_empty() {
            return Outcome::NotRun {
                why: if given.is_some() {
                    format!(
                        "this folder has none of the files {} reads, so it was given nothing to read",
                        adapter.name
                    )
                } else if adapter.language == "*" {
                    format!(
                        "there is no code in this app in a language `sv` reads, so {} was given \
                         nothing to read",
                        adapter.name
                    )
                } else {
                    format!(
                        "there is no {} code in this app that `sv` reads, so {} was given nothing \
                         to read",
                        adapter.language, adapter.name
                    )
                },
                cause: NotRunCause::NothingToRead,
            };
        }
        let bytes: usize = files.iter().map(|f| f.len() + 3).sum();
        if bytes > MOST_FILE_ARGUMENT_BYTES {
            return Outcome::NotRun {
                why: format!(
                    "this app has {} code files, too many to name to {} one by one, and given \
                     the folder instead it leaves some out without saying which",
                    files.len(),
                    adapter.name
                ),
                cause: NotRunCause::LeftOut,
            };
        }
    }

    let database = report_path.with_extension("db");
    // A database left from an earlier run would be analyzed in place of this app's code.
    std::fs::remove_dir_all(&database).ok();
    // The empty settings file, written only for a tool that asks for one. Written now, before the
    // report's place is checked, so a failure to write it is reported as the tool not running.
    let settings = report_path.with_extension("settings.yml");
    let wants_settings = run_args
        .iter()
        .chain(adapter.prepare.iter().flat_map(|p| &p.args))
        .any(|a| a.contains("{config}"));
    if wants_settings && let Err(e) = std::fs::write(&settings, EMPTY_SETTINGS) {
        return Outcome::NotRun {
            why: format!(
                "{} is given a settings file of `sv`'s own so that it reads none from the app, and \
                 that file could not be written ({}): {e}",
                adapter.name,
                settings.display()
            ),
            cause: NotRunCause::Stopped,
        };
    }
    let list_settings = report_path.with_extension("list-settings.yml");
    if let Some(holds) = &adapter.list_settings
        && let Err(e) = std::fs::write(&list_settings, holds)
    {
        return Outcome::NotRun {
            why: format!(
                "{} is given settings of `sv`'s own to list what it reads, and they could not be written ({}): {e}",
                adapter.name,
                list_settings.display()
            ),
            cause: NotRunCause::Stopped,
        };
    }
    // Only a report the tool writes in this run is read. One already there, left by an earlier run
    // or put there by somebody else, would be read as this run's.
    std::fs::remove_file(report_path).ok();
    if std::fs::symlink_metadata(report_path).is_ok() {
        return Outcome::NotRun {
            why: format!(
                "something is already at the place {}'s report is written ({}) and could not be \
                 removed, so a report read from there might not be this run's",
                adapter.name,
                report_path.display()
            ),
            cause: NotRunCause::Stopped,
        };
    }
    let tool_dir = if reads_copy {
        let copy = own.path().join("files");
        if let Err(why) = private_copy(app_dir, &copied, &copy) {
            return Outcome::NotRun {
                why: format!(
                    "{} was not run: it is given a private copy of the files it reads and nothing else of the folder's, and that copy could not be made ({why})",
                    adapter.name
                ),
                cause: NotRunCause::Stopped,
            };
        }
        copy
    } else {
        // In full, since the tool no longer starts where a relative path would mean the same thing.
        sv_frameworks::paths::canonical(app_dir)
            .or_else(|_| std::path::absolute(app_dir))
            .unwrap_or_else(|_| app_dir.to_path_buf())
    };
    let tool_dir = tool_dir.as_path();
    // The copy's folder has a name made for this run. Whatever a tool says with it in is said without it, so
    // two runs of one app read the same.
    let forgetting = |text: &str| {
        if reads_copy {
            without_folder(text, tool_dir)
        } else {
            text.to_owned()
        }
    };
    let most = adapter.time_limit_seconds.unwrap_or(TOOL_SECONDS);
    let left = adapter
        .finish_by
        .map(|by| by.saturating_duration_since(std::time::Instant::now()));
    let (limit, limit_is) = match left.map(|left| left.as_secs().max(1)) {
        Some(left) if left < most => (left, "all that was left of the time this check has"),
        _ => (most, "the most `sv` gives one tool"),
    };
    let fill = |arg: &str| {
        arg.replace("{dir}", &tool_dir.to_string_lossy())
            .replace("{output}", &report_path.to_string_lossy())
            .replace("{scanned}", &scanned_path.to_string_lossy())
            .replace("{database}", &database.to_string_lossy())
            .replace("{config}", &settings.to_string_lossy())
            .replace("{list_config}", &list_settings.to_string_lossy())
            .replace(
                rules_folder::PLACE,
                &own.path().join("rules").to_string_lossy(),
            )
    };
    // Inside the copy for a tool whose file names are relative to it, and otherwise in the empty folder made
    // above: never in the app, and never wherever the person stood.
    let starts_in = if adapter.working_directory.is_some() {
        tool_dir
    } else {
        own.path()
    };
    if let Some(prepare) = &adapter.prepare {
        let mut command = Command::new(
            programs
                .prepare
                .clone()
                .unwrap_or_else(|| PathBuf::from(&prepare.command)),
        );
        add_args(&mut command, &prepare.args, &files, &fill);
        command.current_dir(starts_in);
        let failed = match finish(prepared(&mut command, adapter), limit) {
            Ok(ran) if ran.timed_out => Some(format!(
                "it was stopped after {}, {limit_is}",
                minutes(limit)
            )),
            Ok(ran) if ran.interrupted => Some(STOPPED_WITH_CTRL_C.to_owned()),
            Ok(ran)
                if ran
                    .code
                    .is_some_and(|code| code == 0 || adapter.prepare_exits.contains(&code)) =>
            {
                None
            }
            Ok(ran) => Some(said(rules, &last_line(&ran.stderr), LINE_CHARS)),
            Err(e) => Some(e.to_string()),
        };
        if let Some(detail) = failed {
            std::fs::remove_dir_all(&database).ok();
            return Outcome::NotRun {
                why: format!(
                    "{} could not prepare the {subject} in this app for reading, so it did not \
                     run ({detail})",
                    adapter.name
                ),
                cause: NotRunCause::Stopped,
            };
        }
    }
    let mut command = Command::new(&programs.run);
    add_args(&mut command, &run_args, &files, &fill);
    command.current_dir(starts_in);

    let output = finish(prepared(&mut command, adapter), limit);
    if let Some(name) = &adapter.report_in_database {
        // A rename moves a link as a link, so the check below that the report is a plain file still holds.
        std::fs::rename(database.join(name), report_path).ok();
    }
    if let Some(name) = &adapter.list_in_database {
        std::fs::rename(database.join(name), &scanned_path).ok();
    }
    std::fs::remove_dir_all(&database).ok();
    std::fs::remove_file(&settings).ok();
    record.exit_code = output.as_ref().ok().and_then(|ran| ran.code);
    let output = match output {
        Ok(output) => output,
        Err(e) => {
            return Outcome::NotRun {
                why: format!("{} could not be started: {e}", adapter.name),
                cause: NotRunCause::Stopped,
            };
        }
    };
    if output.interrupted {
        std::fs::remove_file(report_path).ok();
        return Outcome::NotRun {
            why: format!(
                "{} was stopped before it finished ({STOPPED_WITH_CTRL_C}), so whatever it had \
                 written is not read",
                adapter.name
            ),
            cause: NotRunCause::Stopped,
        };
    }
    if output.timed_out {
        std::fs::remove_file(report_path).ok();
        return Outcome::NotRun {
            why: format!(
                "{} was stopped after {}, {limit_is}, so whatever it had written is not read",
                adapter.name,
                minutes(limit)
            ),
            cause: NotRunCause::Stopped,
        };
    }

    // A non-zero exit is how most of these tools say "I found something", not "I failed", so each
    // adapter names the codes that mean it ran to the end. Any other is a failure, whatever report it
    // left. Gosec says both with 1; for it, the report is what decides.
    let detail = output.stderr.as_str();
    let detail = said(
        rules,
        &forgetting(detail.lines().next().unwrap_or("no output").trim()),
        LINE_CHARS,
    );
    match output.code {
        Some(code) if adapter.finished_exits.contains(&code) => {}
        Some(code) => {
            std::fs::remove_file(report_path).ok();
            return Outcome::NotRun {
                why: format!(
                    "{} stopped with exit code {code}, which it uses for a failure rather than for \
                     finishing, so its report is not read ({detail})",
                    adapter.name
                ),
                cause: NotRunCause::Stopped,
            };
        }
        None => {
            std::fs::remove_file(report_path).ok();
            return Outcome::NotRun {
                why: format!(
                    "{} was stopped before it finished, so its report is not read ({detail})",
                    adapter.name
                ),
                cause: NotRunCause::Stopped,
            };
        }
    }
    // A link in the report's place is not a report the tool wrote: it points at a file that was
    // there before.
    let written = std::fs::symlink_metadata(report_path).is_ok_and(|m| m.file_type().is_file());
    let Some(text) = written
        .then(|| std::fs::read_to_string(report_path).ok())
        .flatten()
    else {
        return Outcome::NotRun {
            why: format!(
                "{} ran and wrote no report, so nothing can be concluded from it either way ({detail})",
                adapter.name
            ),
            cause: NotRunCause::CouldNotRead,
        };
    };
    record.output = Some(text.clone());
    let scanned = std::fs::read_to_string(&scanned_path).ok();
    std::fs::remove_file(&scanned_path).ok();
    if adapter.scanned_is == ReadList::ForTheCaller {
        record.read_list = scanned.as_deref().map(forgetting);
    }
    match parse_sarif_relative_to(adapter, &text, tool_dir) {
        Ok(findings) => Outcome::Ran {
            looked_away: {
                let found = !findings.is_empty();
                let mut reasons = looked_away(&text);
                reasons.extend(
                    finished_badly(
                        rules,
                        &text,
                        tool_dir,
                        !(adapter.unsuccessful_when_found && found),
                    )
                    .iter()
                    .map(|reason| forgetting(reason)),
                );
                reasons.extend(held_back.iter().map(|file| {
                    format!(
                        "`{file}` was not given to {}: it has the name of a settings file {} obeys, and in the \
                         folder the tool runs in it would have been read as one",
                        adapter.name, adapter.name
                    )
                }));
                reasons.extend(read_log(adapter, &output.stderr, listing));
                reasons.extend(unfinished(adapter, &output.stderr));
                if lists_scanned {
                    match adapter.scanned_is {
                        ReadList::SemgrepPaths => {
                            let loaded = loaded_rules(&text);
                            let reads = |file: &str| read_by_a_loaded_rule(adapter, &loaded, file);
                            reasons.extend(unread_files(&files, scanned.as_deref(), &reads));
                        }
                        ReadList::TrivyResults => {
                            reasons.extend(unread_by_trivy(&copied, scanned.as_deref()));
                        }
                        ReadList::ForTheCaller => {}
                    }
                }
                // A tool that ran over an app holding a link did not read what it points at, as `sv`'s own checks did
                // not (backlog 0752): one handed `{files}` is given regular files only (`handed_files`), CodeQL reads
                // no linked file (its note in `adapters.json`), and one that follows links is not run at all here.
                reasons.extend(listing.links_not_followed());
                reasons
            },
            findings: {
                let mut findings = without_stored_hashes(findings, listing, rules);
                for finding in &mut findings {
                    for said in [
                        &mut finding.title,
                        &mut finding.description,
                        &mut finding.fix,
                    ] {
                        *said = forgetting(said);
                    }
                    redact_tool_text(rules, finding);
                }
                findings
            },
            loaded: loaded_rules(&text),
            stood_in,
            handed: files,
        },
        Err(e) => Outcome::NotRun {
            why: format!("{}'s report could not be read: {e}", adapter.name),
            cause: NotRunCause::CouldNotRead,
        },
    }
}

/// The tools' rules that judge a value written in the code to be a credential, by the start of the
/// rule id as `sv` names it: Semgrep's secret rules (and Opengrep's, which keep semgrep's id),
/// Bandit's three for a password written as a string, and gosec's for a credential. Each fires on a
/// stored hash under a password's name as readily as on the password.
const SECRET_RULES: &[&str] = &[
    "semgrep.generic.secrets.",
    "bandit.B105",
    "bandit.B106",
    "bandit.B107",
    "gosec.G101",
];

/// `findings`, less those of a tool's secret rule on a line that holds a stored password hash and
/// nothing else that could be a credential (`secrets::holds_only_stored_hashes`): the exception
/// `sv`'s own assignment rule makes, so the two agree. A line that cannot be read again keeps its
/// finding, as does every finding of every other rule.
pub fn without_stored_hashes(
    findings: Vec<Finding>,
    listing: &sv_scan::files::Listing,
    rules: &SecretRules,
) -> Vec<Finding> {
    let mut read: BTreeMap<String, Option<String>> = BTreeMap::new();
    findings
        .into_iter()
        .filter(|f| {
            if !SECRET_RULES.iter().any(|p| f.rule_id.starts_with(p)) {
                return true;
            }
            let text = read.entry(f.location.file.clone()).or_insert_with(|| {
                listing
                    .files
                    .iter()
                    .find(|e| e.relative == f.location.file)
                    .and_then(|e| e.read_text().ok())
            });
            let line = text
                .as_deref()
                .and_then(|t| t.lines().nth(f.location.line.saturating_sub(1)));
            !line.is_some_and(|line| {
                crate::secrets::holds_only_stored_hashes(rules, &f.location.file, line)
            })
        })
        .collect()
}

/// Runs every adapter that suits this app, and records the ones that could not run.
///
/// `not_holding` names the conditions known not to hold for this app (`ai` for an app known not to
/// call a model), whose conditional arguments are left out.
pub fn run_all(
    adapters: &Adapters,
    app_dir: &Path,
    languages: &[String],
    not_holding: &BTreeSet<String>,
    scratch: &Path,
    rules: &SecretRules,
) -> AdapterRun {
    run_all_in(
        adapters,
        &sv_scan::files::Listing::of(app_dir),
        languages,
        not_holding,
        scratch,
        rules,
        &|_| {},
    )
}

/// The outside tools that use one core and start quickly, run beside the others (`run_all_in`).
const SMALL_TOOLS: &[&str] = &["bandit", "gosec", "brakeman"];

/// One tool's run, from a lane of `run_all_in`: its place among the adapters, its report's path, what was
/// recorded of it, and how it ended.
type LaneRun = (usize, PathBuf, ToolRun, Outcome);

/// `run_all`, with the app's files from a listing already made, and `starting` told each tool's
/// name as it begins, for a person watching at a terminal (backlog 226, part 2, item 15).
pub fn run_all_in(
    adapters: &Adapters,
    listing: &sv_scan::files::Listing,
    languages: &[String],
    not_holding: &BTreeSet<String>,
    scratch: &Path,
    rules: &SecretRules,
    starting: &(dyn Fn(&str) + Sync),
) -> AdapterRun {
    let mut run = AdapterRun::default();
    // The reports go in a folder of this run's own, made new, readable by this user alone, and with
    // a name nobody can guess, never under fixed names in a folder others can write to: there, a
    // file put in place beforehand was read as a tool's report, and two runs read each other's.
    let private = match PrivateFolder::new_in(scratch) {
        Ok(private) => private,
        Err(e) => {
            for adapter in adapters.for_languages(languages) {
                run.not_run.push((
                    adapter.id.clone(),
                    format!(
                        "{} was not run: `sv` could not make a private folder for its report in \
                         {} ({e})",
                        adapter.name,
                        scratch.display()
                    ),
                    NotRunCause::Stopped,
                ));
            }
            return run;
        }
    };
    // The small single-threaded tools run in a lane of their own, beside the others (backlog 0368): Semgrep
    // and CodeQL use every core already, so what the overlap saves is the small tools' own time, start-up
    // included. Each lane runs its tools one after another; their results are taken in the adapters'
    // order below, so the report reads the same whichever lane finished first. Ctrl-C stops what each lane
    // is running and starts nothing more in either (`finish_unless`).
    let here: Vec<&Adapter> = adapters.for_languages(languages);
    let (light, heavy): (Vec<_>, Vec<_>) = here
        .iter()
        .copied()
        .enumerate()
        .partition(|(_, adapter)| SMALL_TOOLS.contains(&adapter.id.as_str()));
    let lane = |tools: Vec<(usize, &Adapter)>| -> Vec<LaneRun> {
        tools
            .into_iter()
            .map(|(at, adapter)| {
                let report_path = private.path().join(format!("{}.sarif", adapter.id));
                let mut record = ToolRun::default();
                starting(&adapter.name);
                let began = std::time::Instant::now();
                let outcome = run_one_recorded(
                    adapter,
                    listing,
                    &report_path,
                    not_holding,
                    rules,
                    None,
                    &mut record,
                );
                record.took_ms = u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
                if record.program.is_empty() {
                    record.program = adapter.name.clone();
                }
                (at, report_path, record, outcome)
            })
            .collect()
    };
    let mut done = if light.is_empty() || heavy.is_empty() {
        lane(here.iter().copied().enumerate().collect())
    } else {
        std::thread::scope(|scope| {
            let beside = scope.spawn(|| lane(light));
            let mut done = lane(heavy);
            done.extend(
                beside
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e)),
            );
            done
        })
    };
    done.sort_by_key(|(at, ..)| *at);
    for (at, report_path, record, outcome) in done {
        let adapter = here[at];
        run.tools.push((adapter.id.clone(), record));
        match outcome {
            Outcome::Ran {
                findings,
                loaded,
                looked_away,
                stood_in,
                handed,
            } => {
                // The program that ran, in what the report says about it.
                let name = match &stood_in {
                    Some(other) => format!("{} (in place of {})", other.name, adapter.name),
                    None => adapter.name.clone(),
                };
                if let Some(other) = stood_in {
                    run.stood_in.push((adapter.id.clone(), other.why));
                }
                if looked_away.is_empty() {
                    run.ran.push(adapter.id.clone());
                } else {
                    run.partly.push((
                        adapter.id.clone(),
                        format!(
                            "{} did not look at all of this app: {}.",
                            name,
                            looked_away.join("; ")
                        ),
                    ));
                }
                if findings.is_empty() && !looked_away.is_empty() {
                    run.not_run.push((
                        adapter.id.clone(),
                        format!(
                            "{} ran and found nothing, but it did not look at all of \
                             this app, so finding nothing is not counted as a clean result: {}.",
                            name,
                            looked_away.join("; ")
                        ),
                        NotRunCause::LeftOut,
                    ));
                } else if findings.is_empty() {
                    let ids = clean_run_evidence(adapter, &loaded, languages, &handed);
                    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                    if !ids.is_empty() {
                        run.verified.push(Verified::new(
                            &format!("adapter.{}", adapter.id),
                            &ids,
                            format!("{name} over the {} in this app", adapter.subject()),
                        ));
                    }
                }
                run.findings.extend(findings);
                run.loaded.push((adapter.id.clone(), loaded));
            }
            Outcome::NotRun { why, cause } => run.not_run.push((adapter.id.clone(), why, cause)),
        }
        std::fs::remove_file(&report_path).ok();
    }
    run.findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    run
}

/// Every way this run was told to look away, in words the owner can act on.
///
/// A line marked `# nosec` makes bandit report nothing about it, and the SARIF it writes then holds
/// an empty list of results beside a count of the lines it skipped. Crediting that as clean is the
/// missing-tool mistake one layer in: a tool that did not look reads exactly like one that looked
/// and found nothing. Where a tool can be made to look anyway, `adapters.json` asks it to, and
/// what it finds under a suppression is reported like anything else; this is for what is left.
///
/// A settings file of the app's that a tool obeys whatever it is told is not among them: such a file is never given
/// to the tool, which reads a private copy of the files it is handed (`switched_off_by`, ADR-165).
pub fn looked_away(sarif: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(document) = serde_json::from_str::<serde_json::Value>(sarif) {
        let (mut lines, mut tests) = (0, 0);
        for run in document["runs"].as_array().into_iter().flatten() {
            let totals = &run["properties"]["metrics"]["_totals"];
            lines += totals["nosec"].as_u64().unwrap_or(0);
            tests += totals["skipped_tests"].as_u64().unwrap_or(0);
        }
        if lines > 0 {
            out.push(format!(
                "{lines} line{} marked `# nosec`, which it skipped entirely",
                if lines == 1 { " is" } else { "s are" }
            ));
        }
        // CodeQL counts the lines of the app's own code it extracted. None at all means it read
        // nothing: a language it was told to read and could not find, or files it skipped.
        let extracted: Vec<u64> = document["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|run| {
                run["properties"]["metricResults"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .filter(|m| {
                m["ruleId"]
                    .as_str()
                    .is_some_and(|id| id.ends_with("/summary/lines-of-user-code"))
            })
            .filter_map(|m| m["value"].as_u64())
            .collect();
        if !extracted.is_empty() && extracted.iter().all(|&n| n == 0) {
            out.push("it found no code of its language in the app to read".to_owned());
        }
        if tests > 0 {
            out.push(format!(
                "{tests} of its checks {} switched off on particular lines with `# nosec` and a \
                 rule id",
                if tests == 1 { "was" } else { "were" }
            ));
        }
    }
    out
}

/// A copy of `files`, each relative to `app_dir`, under `into`, at the same relative paths: what a tool handed
/// its files reads in place of the app's folder (ADR-165). Only a plain file is copied, looked at without
/// following a link, and a name that would land anywhere but under `into` is refused; either one stops the copy,
/// with the file named, since a tool run over part of what it was to read would vouch for the rest.
fn private_copy(app_dir: &Path, files: &[String], into: &Path) -> Result<(), String> {
    std::fs::create_dir(into).map_err(|e| e.to_string())?;
    for file in files {
        let relative = Path::new(file);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        {
            return Err(format!("`{file}` is not a path inside the folder"));
        }
        let from = app_dir.join(relative);
        if !std::fs::symlink_metadata(&from).is_ok_and(|m| m.file_type().is_file()) {
            return Err(format!("`{file}` is no longer a plain file"));
        }
        let to = into.join(relative);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("`{file}`: {e}"))?;
        }
        std::fs::copy(&from, &to).map_err(|e| format!("`{file}`: {e}"))?;
    }
    Ok(())
}

/// `text` without the name of `folder`, as given and as the system resolves it: a path under it becomes the
/// path from it, and the folder alone becomes `.`.
fn without_folder(text: &str, folder: &Path) -> String {
    let mut out = text.to_owned();
    let mut names = vec![folder.to_string_lossy().into_owned()];
    if let Ok(resolved) = sv_frameworks::paths::canonical(folder) {
        names.push(resolved.to_string_lossy().into_owned());
    }
    // The longer name first, so one that begins with the other is taken whole.
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names.iter().filter(|name| !name.is_empty()) {
        for separator in ['/', '\\'] {
            out = out.replace(&format!("{name}{separator}"), "");
        }
        out = out.replace(name.as_str(), ".");
    }
    out
}

/// The requirements a run that found nothing is evidence about.
///
/// Only the requirements this adapter's rules map to: a tool finding nothing is evidence about what
/// it looks for, not about its whole language. For a tool that reads one language and runs all its
/// rules on it, that is every mapped rule. For one that covers several, it is narrower, twice over:
/// a rule counts only if the report says it was loaded, because the pack that ran is not every rule
/// the map knows, and only if it is written for a language in this app, because a Go rule for
/// zip slip that ran over a Python app has said nothing about the Python. And a rule that reads only
/// some files counts only if the tool was handed one of them (`handed`): a Rails template rule that
/// was loaded over an app with no `.erb` file in what semgrep was given ran over nothing.
pub fn clean_run_evidence(
    adapter: &Adapter,
    loaded: &BTreeSet<String>,
    app_languages: &[String],
    handed: &[String],
) -> Vec<String> {
    let counts = |rule_id: &str, rule: &MappedRule| {
        let ran =
            !(adapter.language == "*" || adapter.credit_loaded_only) || loaded.contains(rule_id);
        let for_this_app = adapter.language != "*"
            || rule
                .languages
                .iter()
                .any(|l| l == "*" || app_languages.iter().any(|a| a == l));
        let over_its_files = (rule.targets.is_empty() && rule.skips.is_empty())
            || handed.iter().any(|f| rule.reads(f));
        ran && for_this_app && over_its_files
    };
    let ids: BTreeSet<String> = adapter
        .rules
        .iter()
        .filter(|(id, rule)| counts(id, rule))
        .flat_map(|(_, rule)| rule.requirements.iter().cloned())
        .collect();
    ids.into_iter().collect()
}

/// Every rule id a SARIF report says was run, found or not.
pub fn loaded_rules(text: &str) -> BTreeSet<String> {
    let Ok(document) = serde_json::from_str::<serde_json::Value>(text) else {
        return BTreeSet::new();
    };
    document["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|run| {
            run["tool"]["driver"]["rules"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .filter_map(|rule| rule["id"].as_str().map(str::to_owned))
        .collect()
}

/// The app's code files, relative to its folder: every file outside `SKIP_DIRS` whose extension is a
/// language `sv` knows. The same folders `sv`'s own reading leaves out, and no others.
///
/// Given a folder, semgrep 1.178.0 also leaves out `tests/` and `test/`, anything `.gitignore`
/// covers, and whatever the app's own `.semgrepignore` names, and says nothing about any of it in
/// its SARIF. Given file names, it reads them all. So a tool that is handed this list reads what
/// `sv` counts as the app, and what the app says about ignoring does not decide it.
pub fn code_files(app_dir: &Path) -> Vec<String> {
    code_files_in(&sv_scan::files::Listing::of(app_dir))
}

/// `code_files`, from a listing already made. The listing never follows a link, which is what this
/// walk refused on its own before there was one walk.
pub fn code_files_in(listing: &sv_scan::files::Listing) -> Vec<String> {
    code_files_for(listing, "*")
}

/// What a tool is handed by name: the app's code files in the tool's language, and, for a tool of
/// every language, the other files one of its rules in the map names in its `paths.include` too
/// (`*.conf`, `web.config`, `*.tf`). Semgrep reads only the files it is given, so a rule for an
/// nginx configuration ran over nothing until the configuration was handed to it (gap analysis,
/// item 34).
pub fn handed_files(listing: &sv_scan::files::Listing, adapter: &Adapter) -> Vec<String> {
    let mut out = code_files_for(listing, &adapter.language);
    if adapter.language == "*" {
        let named = |file: &str| {
            adapter
                .rules
                .values()
                .any(|r| !r.targets.is_empty() && r.reads(file))
        };
        out.extend(
            listing
                .app_files()
                .filter(|e| e.language.is_none() && named(&e.relative))
                .map(|e| e.relative.clone()),
        );
        out.sort();
        out.dedup();
    }
    out
}

/// The extensions each of Semgrep's parsers reads, in `sv`'s names for the languages, as semgrep
/// 1.180.0 took them when handed a file of each (8 October 2026). Its JavaScript parser reads
/// TypeScript too; neither reads `.mts` or `.cts`. A language not here is one `sv` hands no file in.
const SEMGREP_EXTENSIONS: &[(&str, &[&str])] = &[
    ("python", &["py", "pyi"]),
    ("javascript", &["js", "jsx", "mjs", "cjs", "ts", "tsx"]),
    ("typescript", &["ts", "tsx"]),
    ("java", &["java"]),
    ("kotlin", &["kt", "kts"]),
    ("go", &["go"]),
    ("rust", &["rs"]),
    ("ruby", &["rb"]),
    ("php", &["php"]),
    ("csharp", &["cs"]),
    ("c", &["c", "h"]),
    ("cpp", &["cc", "cpp", "cxx", "h", "hh", "hpp"]),
    ("dart", &["dart"]),
    ("swift", &["swift"]),
    ("shell", &["sh", "bash"]),
    ("html", &["html", "htm"]),
    ("vue", &["vue"]),
];

/// Whether a rule the tool loaded, and that the map knows, reads this file: one of the files its
/// `paths.include` names, or a file its language's parser reads, or, for a rule of any language
/// (Semgrep's `generic` and `regex`), every file. Rules the map does not know are left out: a clean
/// run credits only rules in the map, and none of those is the worse for a file only another rule
/// would have read.
pub fn read_by_a_loaded_rule(adapter: &Adapter, loaded: &BTreeSet<String>, file: &str) -> bool {
    let extension = file
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let parses = |language: &str| {
        language == "*"
            || SEMGREP_EXTENSIONS
                .iter()
                .any(|(l, exts)| *l == language && exts.contains(&extension.as_str()))
    };
    adapter
        .rules
        .iter()
        .filter(|(id, _)| loaded.contains(*id))
        .any(|(_, rule)| {
            rule.reads(file)
                && (!rule.targets.is_empty() || rule.languages.iter().any(|l| parses(l)))
        })
}

/// The code files of one language, or of every language for `*`: what a tool that reads one
/// language is given in place of the folder. `sv`'s own listing has already left out links, folders
/// of installed or built code (`vendor/`, `node_modules/`), and anything it would not read itself
/// (S7 of the deep review: Bandit given the folder followed a link out of the app and read `vendor/`).
pub fn code_files_for(listing: &sv_scan::files::Listing, language: &str) -> Vec<String> {
    let mut out: Vec<String> = listing
        .code_files()
        .filter(|e| language == "*" || e.language == Some(language))
        .map(|e| e.relative.clone())
        .collect();
    out.sort();
    out
}

/// What a tool's own report says about the parts of its run that did not succeed.
///
/// H7 of the deep review: Bandit skipped a file it could not parse, said so in its SARIF
/// (`executionSuccessful` false, and a notification naming the file), and the clean result was
/// credited because nothing read either. An error-level notification, or a run marked unsuccessful,
/// keeps the run from counting as clean; its findings still stand. What a tool says in it is quoted
/// as any line a tool writes is (`said`), every credential redacted, since a tool's message may quote
/// the line it could not read (item 24 of the review of 1 to 4 October).
pub fn did_not_finish(rules: &SecretRules, sarif: &str, app_dir: &Path) -> Vec<String> {
    finished_badly(rules, sarif, app_dir, true)
}

/// [`did_not_finish`], with whether a run marked unsuccessful counts (`Adapter::unsuccessful_when_found`).
fn finished_badly(
    rules: &SecretRules,
    sarif: &str,
    app_dir: &Path,
    mark_counts: bool,
) -> Vec<String> {
    let Ok(document) = serde_json::from_str::<serde_json::Value>(sarif) else {
        return Vec::new();
    };
    let mut unsuccessful = false;
    let mut errors: Vec<String> = Vec::new();
    for invocation in document["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|run| run["invocations"].as_array().into_iter().flatten())
    {
        if mark_counts && invocation["executionSuccessful"] == serde_json::Value::Bool(false) {
            unsuccessful = true;
        }
        for kind in [
            "toolExecutionNotifications",
            "toolConfigurationNotifications",
        ] {
            for note in invocation[kind].as_array().into_iter().flatten() {
                if note["level"].as_str() != Some("error") {
                    continue;
                }
                let file = note["locations"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find_map(|l| l["physicalLocation"]["artifactLocation"]["uri"].as_str())
                    .map(|uri| relative_uri(uri, app_dir));
                let message = note["message"]["text"].as_str().unwrap_or("").trim();
                errors.push(match (file, message.is_empty()) {
                    (Some(file), false) => {
                        format!(
                            "`{file}` ({})",
                            said(rules, &crate::text::first_line(message), LINE_CHARS)
                        )
                    }
                    (Some(file), true) => format!("`{file}`"),
                    (None, false) => said(rules, &crate::text::first_line(message), LINE_CHARS),
                    (None, true) => "an error it did not describe".to_owned(),
                });
            }
        }
    }
    let mut out = Vec::new();
    if !errors.is_empty() {
        let shown: Vec<&str> = errors.iter().take(5).map(String::as_str).collect();
        let more = errors.len().saturating_sub(shown.len());
        out.push(format!(
            "its report names {} problem{} it could not get past: {}{}",
            errors.len(),
            if errors.len() == 1 { "" } else { "s" },
            shown.join("; "),
            if more > 0 {
                format!("; and {more} more")
            } else {
                String::new()
            }
        ));
    } else if unsuccessful {
        out.push("its report says its run did not succeed, without saying why".to_owned());
    }
    out
}

/// A SARIF location as a path from the app folder: `file://` taken off, and the folder too.
fn relative_uri(uri: &str, app_dir: &Path) -> String {
    let path = uri.strip_prefix("file://").unwrap_or(uri);
    let dir = app_dir.to_string_lossy();
    path.strip_prefix(dir.as_ref())
        .map(|p| p.trim_start_matches('/'))
        .unwrap_or(path)
        .trim_start_matches("./")
        .to_owned()
}

/// Which of the app's code files in a tool's language its log never says it read, for a tool whose
/// report does not say (`read_log_prefix`): a reason not to credit its clean run, naming them.
///
/// gosec's SARIF names only what it found; its log names each file it checked, and a file it left
/// out (one that uses cgo while the C compiler is kept from running, or a package it could not
/// load) otherwise reads as clean. A file is named as gosec names it, by its full path, and is
/// matched to the listing as any tool's path is (`relative_to`). The log `sv` keeps is capped
/// (`STDERR_KEPT`); a log that reached the cap may have named the rest, and says so rather than
/// counting them unread.
pub fn read_log(adapter: &Adapter, stderr: &str, listing: &sv_scan::files::Listing) -> Vec<String> {
    let Some(prefix) = adapter.read_log_prefix.as_deref() else {
        return Vec::new();
    };
    let expected = code_files_for(listing, &adapter.language);
    if expected.is_empty() {
        return Vec::new();
    }
    if stderr.len() >= STDERR_KEPT {
        return vec![
            "its log was longer than `sv` keeps, so which files it read is not known".to_owned(),
        ];
    }
    let read: BTreeSet<String> = stderr
        .lines()
        .filter_map(|line| line.split_once(prefix))
        .map(|(_, file)| relative_to(file.trim(), &listing.root))
        .collect();
    let unread: Vec<&str> = expected
        .iter()
        .map(String::as_str)
        .filter(|f| !read.contains(*f))
        .collect();
    if unread.is_empty() {
        return Vec::new();
    }
    if unread.len() == expected.len() {
        return vec![format!(
            "its log names none of the {} {} file{} in this app as read",
            expected.len(),
            adapter.language,
            if expected.len() == 1 { "" } else { "s" }
        )];
    }
    let shown: Vec<String> = unread.iter().take(5).map(|f| format!("`{f}`")).collect();
    vec![format!(
        "its log does not say it read {} of the {} {} files in this app ({}{})",
        unread.len(),
        expected.len(),
        adapter.language,
        shown.join(", "),
        if unread.len() > shown.len() {
            ", and others"
        } else {
            ""
        }
    )]
}

/// Adds an entry's arguments to a command, with each placeholder filled and `{files}` as one argument for each file.
fn add_args(
    command: &mut Command,
    args: &[String],
    files: &[String],
    fill: &impl Fn(&str) -> String,
) {
    for arg in args {
        if arg == "{files}" {
            // `./` as well as the `--` before it in the data: a file called `-x.py` is a file.
            command.args(files.iter().map(|f| format!("./{f}")));
        } else {
            command.arg(fill(arg));
        }
    }
}

/// What a tool's stderr says did not happen (`unfinished_when`), in the words the entry gives it.
pub fn unfinished(adapter: &Adapter, stderr: &str) -> Vec<String> {
    adapter
        .unfinished_when
        .iter()
        .filter(|u| stderr.lines().any(|line| line.contains(&u.contains)))
        .map(|u| u.means.clone())
        .collect()
}

/// Which of the files a tool was given it did not read, as a reason not to credit its clean run.
///
/// `scanned` is the tool's own list (semgrep's `--json-output`, `paths.scanned`). No list at all is a
/// reason too: a tool that does not say what it read has not shown it read anything.
///
/// Only a file `reads` says a rule it loaded reads counts. Semgrep leaves a handed file out of its
/// list, without a word, when no rule it loaded reads it: a `.hbs` page, with no rule for one
/// loaded, was never going to be read, and missing it says nothing about the rules that ran
/// (`read_by_a_loaded_rule`; gap analysis, item 34).
pub fn unread_files(
    given: &[String],
    scanned: Option<&str>,
    reads: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let Some(document) = scanned.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
    else {
        return Some("it did not write the list of files it read".to_owned());
    };
    let Some(list) = document["paths"]["scanned"].as_array() else {
        return Some("the list of files it wrote does not say which it read".to_owned());
    };
    let read: BTreeSet<&str> = list
        .iter()
        .filter_map(|p| p.as_str())
        .map(|p| p.trim_start_matches("./"))
        .collect();
    let expected: Vec<&str> = given
        .iter()
        .map(String::as_str)
        .filter(|f| reads(f))
        .collect();
    let unread: Vec<&str> = expected
        .iter()
        .copied()
        .filter(|f| !read.contains(f))
        .collect();
    if unread.is_empty() {
        return None;
    }
    let shown: Vec<String> = unread.iter().take(5).map(|f| format!("`{f}`")).collect();
    Some(format!(
        "it did not read {} of the {} files it was given that a rule it loaded reads ({}{})",
        unread.len(),
        expected.len(),
        shown.join(", "),
        if unread.len() > shown.len() {
            ", and others"
        } else {
            ""
        }
    ))
}

/// The most characters of a rule's page address kept.
const HELP_URI_CHARS: usize = 300;

/// A tool's `helpUri` for a rule, kept only when it is a plain web address: `https://` or `http://`, a host, and only
/// the characters an address is written with, short enough to read (backlog 0378). The address comes from the tool's
/// report, which reads the app, and is written into `report.html` as a link and into `security.md`: a `javascript:`
/// address, a quote, a space, a bracket, or an angle bracket could make it something other than a link, so such an
/// address is dropped, never mended.
pub fn kept_help_uri(uri: &str) -> Option<String> {
    let rest = uri
        .strip_prefix("https://")
        .or_else(|| uri.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = |c: char| c.is_ascii_alphanumeric() || "-._~:/?#@!$&+,;=%".contains(c);
    (uri.len() <= HELP_URI_CHARS
        && !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.:".contains(c))
        && uri.chars().all(plain))
    .then(|| uri.to_owned())
}

/// Lists apart each outside tool's finding from a rule written for a framework the app does not use (backlog
/// 0521; ADR-111, Later): one the app's package lists in that framework's language were all read and none
/// names. Nothing is set apart when no such list was read, or one in that language could not be: then whether
/// the app uses the framework is not known, and the finding counts as before. A list in another language unread
/// says nothing about it: a Flask app's `static/` library's `package.json` cannot name Django (backlog 0579).
/// Nor when another tool found the same.
pub fn set_apart_other_frameworks(
    adapters: &Adapters,
    findings: &mut [crate::Finding],
    declared: &[sv_scan::deps::Declared],
    unread: &[sv_scan::deps::Unread],
) {
    let plain = |name: &str| name.to_lowercase().replace('_', "-");
    for f in findings.iter_mut() {
        if f.outranked.is_some() || !f.also_reported_by.is_empty() {
            continue;
        }
        let framework = adapters.all().iter().find_map(|a| {
            let rule = f.rule_id.strip_prefix(&format!("{}.", a.id))?;
            a.rules.get(rule)?.framework.as_ref()
        });
        let Some(framework) = framework else {
            continue;
        };
        if unread.iter().any(|u| u.ecosystem == framework.ecosystem) {
            continue;
        }
        let lists: Vec<&sv_scan::deps::Declared> = declared
            .iter()
            .filter(|d| d.ecosystem == framework.ecosystem)
            .collect();
        let named = lists.iter().any(|d| {
            framework
                .packages
                .iter()
                .any(|p| plain(p) == plain(&d.name))
        });
        if !lists.is_empty() && !named {
            f.outranked = Some(crate::finding::Outranked::OtherFramework {
                framework: framework.name.clone(),
            });
        }
    }
}

/// Bandit's rule for listening on every address (`0.0.0.0`, `::`).
pub const LISTENS_EVERYWHERE: &str = "bandit.B104";

/// Lists apart Bandit's B104 in an app stackvet.toml runs in a container, as worth a look (backlog 0658; ADR-111,
/// Later): `sv preflight` tells such an app to listen on every address, which is how it is reached in the container.
/// It still counts. Not when another tool also found the line, or the finding is already set apart.
pub fn set_apart_listening_in_container(findings: &mut [crate::Finding], runs_in_container: bool) {
    if !runs_in_container {
        return;
    }
    for f in findings.iter_mut() {
        if f.rule_id == LISTENS_EVERYWHERE && f.outranked.is_none() && f.also_reported_by.is_empty()
        {
            f.outranked = Some(crate::finding::Outranked::ListensInContainer);
        }
    }
}

/// Lists apart each outside tool's finding from a rule written for some languages, in a file none of their parsers
/// reads (backlog 0615; ADR-111, Later): Semgrep's insecure-WebSocket rule is a text pattern, and matched `ws://` in
/// Rust comments. Only a rule that names its languages and no files of its own (`targets`: Rails's template rules are
/// Ruby rules that read `.erb` on purpose), and only when the file's extension is outside every one of them. Nor when
/// another tool found the same.
pub fn set_apart_other_languages(adapters: &Adapters, findings: &mut [crate::Finding]) {
    for f in findings.iter_mut() {
        if f.outranked.is_some() || !f.also_reported_by.is_empty() {
            continue;
        }
        let rule = adapters.all().iter().find_map(|a| {
            let rule = f.rule_id.strip_prefix(&format!("{}.", a.id))?;
            a.rules.get(rule)
        });
        let Some(rule) = rule else {
            continue;
        };
        if rule.languages.is_empty()
            || rule.languages.iter().any(|l| l == "*")
            || !rule.targets.is_empty()
        {
            continue;
        }
        let extension = f
            .location
            .file
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let read = rule.languages.iter().any(|l| {
            SEMGREP_EXTENSIONS
                .iter()
                .any(|(name, exts)| name == l && exts.contains(&extension.as_str()))
        });
        if !read {
            f.outranked = Some(crate::finding::Outranked::OtherLanguage {
                languages: rule.languages.clone(),
            });
        }
    }
}

/// Reads a SARIF 2.1.0 document into findings.
pub fn parse_sarif(adapter: &Adapter, text: &str) -> Result<Vec<Finding>> {
    parse_sarif_relative_to(adapter, text, Path::new(""))
}

/// The same, with paths made relative to the app folder.
///
/// Tools report where *they* looked, which is an absolute path when they were given one. `sv`'s own
/// findings are relative, and a report is something an owner may send to somebody else — the layout
/// of their home directory is not part of what they meant to share.
pub fn parse_sarif_relative_to(
    adapter: &Adapter,
    text: &str,
    app_dir: &Path,
) -> Result<Vec<Finding>> {
    let document: serde_json::Value =
        serde_json::from_str(text).context("the report is not JSON")?;
    let runs = document["runs"]
        .as_array()
        .context("the report has no `runs`")?;
    let mut out = Vec::new();
    for run in runs {
        // A tool's rule metadata, for the text a result does not carry itself.
        let mut help: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
        let mut rule_meta: BTreeMap<&str, &serde_json::Value> = BTreeMap::new();
        if let Some(rules) = run["tool"]["driver"]["rules"].as_array() {
            for rule in rules {
                let Some(id) = rule["id"].as_str() else {
                    continue;
                };
                let short = rule["shortDescription"]["text"].as_str().unwrap_or("");
                let full = rule["fullDescription"]["text"]
                    .as_str()
                    .or_else(|| rule["help"]["text"].as_str())
                    .unwrap_or("");
                help.insert(id, (short, full));
                rule_meta.insert(id, rule);
            }
        }
        let Some(results) = run["results"].as_array() else {
            continue;
        };
        for result in results {
            let rule_id = result["ruleId"].as_str().unwrap_or("").to_owned();
            let message = result["message"]["text"].as_str().unwrap_or("").trim();
            let location = &result["locations"][0]["physicalLocation"];
            let file = location["artifactLocation"]["uri"]
                .as_str()
                .unwrap_or("(unknown file)")
                .trim_start_matches("file://")
                .to_owned();
            let line = location["region"]["startLine"].as_u64().unwrap_or(1) as usize;
            let file = relative_to(&file, app_dir);
            let (short, full) = help.get(rule_id.as_str()).copied().unwrap_or(("", ""));
            let requirement_ids = adapter
                .rules
                .get(&rule_id)
                .map(|r| {
                    r.requirements
                        .iter()
                        .chain(&r.findings_against)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            out.push(crate::finding::found(Finding {
                evidence: Vec::new(),
                also_reported_by: Vec::new(),
                fingerprint: String::new(),
                earlier_fingerprints: Vec::new(),
                marked_test_code: false,
                bundled_library: None,
                outranked: None,
                also_on_this_line: Vec::new(),
                vulnerability: None,
                help_uri: rule_meta
                    .get(rule_id.as_str())
                    .and_then(|rule| rule["helpUri"].as_str())
                    .and_then(kept_help_uri),
                rule_id: format!("{}.{}", adapter.id, rule_id),
                title: if short.is_empty() {
                    format!("{} reported {rule_id}", adapter.name)
                } else {
                    short.to_owned()
                },
                severity: rule_meta
                    .get(rule_id.as_str())
                    .and_then(|rule| scored_severity(rule))
                    .unwrap_or_else(|| {
                        severity_of(
                            result["level"]
                                .as_str()
                                .or_else(|| {
                                    rule_meta.get(rule_id.as_str()).and_then(|rule| {
                                        rule["defaultConfiguration"]["level"].as_str()
                                    })
                                })
                                .unwrap_or("warning"),
                        )
                    }),
                // Somebody else's rule fired. `sv` did not decide it was right, and saying so is
                // more useful than a confidence this code is in no position to judge.
                confidence: Confidence::Medium,
                location: Location { file, line },
                secret: None,
                requirement_ids,
                cwe: {
                    let own = cwes_of(result);
                    if own.is_empty() {
                        rule_meta
                            .get(rule_id.as_str())
                            .map(|rule| cwes_of(rule))
                            .unwrap_or_default()
                    } else {
                        own
                    }
                },
                description: {
                    let said = if message.is_empty() { full } else { message };
                    match suppressed_by(result) {
                        Some(how) => format!(
                            "{said}\n\nThis one is marked to be ignored ({how}), so {} would \
                             not normally show it. It is shown here because a finding somebody \
                             chose to hide is still a finding until somebody has looked at why.",
                            adapter.name
                        ),
                        None => said.to_owned(),
                    }
                },
                impact: format!(
                    "Reported by {}, which reads {} the way its own community has learned to.",
                    adapter.name,
                    adapter.subject()
                ),
                fix: if full.is_empty() {
                    format!("See {}'s documentation for rule {rule_id}.", adapter.name)
                } else {
                    full.to_owned()
                },
            }));
        }
    }
    Ok(out)
}

/// How a result was suppressed, when the tool says it was.
///
/// SARIF records a suppression on the result rather than dropping it: semgrep does this for
/// `// nosemgrep`, gosec for `#nosec` when asked to track them, and Brakeman for a warning listed in
/// `config/brakeman.ignore`, which it names as the location.
fn suppressed_by(result: &serde_json::Value) -> Option<String> {
    let first = result["suppressions"].as_array()?.first()?;
    let place = first["location"]["physicalLocation"]["artifactLocation"]["uri"].as_str();
    Some(match (first["kind"].as_str(), place) {
        (_, Some(file)) => format!("in `{file}`"),
        (Some("inSource"), None) => "by a comment on the line".to_owned(),
        _ => "outside the code".to_owned(),
    })
}

/// Strips the app folder from a path a tool reported, leaving it as the owner would name it.
fn relative_to(file: &str, app_dir: &Path) -> String {
    if app_dir.as_os_str().is_empty() {
        return file.to_owned();
    }
    // The folder as it was given, then cleaned of `.` parts and trailing separators, then as the
    // system resolves it: a tool may echo any of the three. `sv report app/.` left every Bandit
    // path absolute until 29 September 2026, because Bandit wrote `…/app/backend/x.py`, which
    // `…/app/.` is not a prefix of, and the fingerprints then differed from a scan of `app`.
    let cleaned = clean_folder(app_dir);
    let canonical = sv_frameworks::paths::canonical(app_dir).ok();
    for prefix in [Some(app_dir.to_path_buf()), Some(cleaned), canonical]
        .into_iter()
        .flatten()
    {
        let prefix = prefix.to_string_lossy().into_owned();
        if prefix.is_empty() {
            continue;
        }
        // Only when the prefix really matched, and ended at a separator. Trimming the separator
        // unconditionally turned `/elsewhere/lib.py` into `elsewhere/lib.py` for an app somewhere
        // else entirely — a path that looks relative, is not, and points at nothing.
        let Some(rest) = file.strip_prefix(prefix.as_str()) else {
            continue;
        };
        if !(rest.is_empty() || rest.starts_with(['/', '\\']) || prefix.ends_with(['/', '\\'])) {
            continue;
        }
        let trimmed = rest.trim_start_matches(['/', '\\']);
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    file.to_owned()
}

/// A folder without its `.` parts or a trailing separator: `app/.` and `./app/` are `app`, and `.`
/// is itself. The one form the command line passes on, so the reports of one folder, however it
/// was typed, are the same report.
pub fn clean_folder(folder: &Path) -> std::path::PathBuf {
    let cleaned: std::path::PathBuf = folder
        .components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .collect();
    if cleaned.as_os_str().is_empty() {
        std::path::PathBuf::from(".")
    } else {
        cleaned
    }
}

fn severity_of(level: &str) -> Severity {
    match level {
        "error" => Severity::High,
        "warning" => Severity::Medium,
        "note" => Severity::Low,
        _ => Severity::Info,
    }
}

/// The CWE ids in a result's tags, or a rule's: `CWE-79` as most tools write it, or
/// `external/cwe/cwe-079` as CodeQL does, which is read as `CWE-79`.
fn cwes_of(tagged: &serde_json::Value) -> Vec<String> {
    tagged["properties"]["tags"]
        .as_array()
        .map(|tags| {
            tags.iter()
                .filter_map(|t| t.as_str())
                .filter_map(|t| {
                    let t = t.strip_prefix("external/cwe/").unwrap_or(t);
                    if t.starts_with("CWE-") {
                        Some(t.to_owned())
                    } else {
                        t.strip_prefix("cwe-")
                            .map(|n| format!("CWE-{}", n.trim_start_matches('0')))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A rule's own severity score, where the tool gives one: CodeQL's `security-severity`, a CVSS-like
/// number, read on the CVSS bands.
fn scored_severity(rule: &serde_json::Value) -> Option<Severity> {
    let score: f64 = match &rule["properties"]["security-severity"] {
        serde_json::Value::String(s) => s.parse().ok()?,
        serde_json::Value::Number(n) => n.as_f64()?,
        _ => return None,
    };
    Some(match score {
        s if s >= 9.0 => Severity::Critical,
        s if s >= 7.0 => Severity::High,
        s if s >= 4.0 => Severity::Medium,
        s if s > 0.0 => Severity::Low,
        _ => Severity::Info,
    })
}

/// The last line a tool wrote, whole: `said` cuts it to length once its credentials are cut.
fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("it said nothing")
        .trim()
        .to_owned()
}

/// How much of a tool's answer to its version question a report quotes.
const PRESENCE_CHARS: usize = 160;
/// How much of a line a tool wrote to stderr a report quotes.
const LINE_CHARS: usize = 200;

/// A line a tool wrote, as a report may quote it: every credential in it redacted, then cut to
/// `most` characters. In that order, because a value cut short loses the quote that marks where
/// it ends, and with it the redaction (deep review S8).
fn said(rules: &SecretRules, line: &str, most: usize) -> String {
    redact_text(rules, line).0.chars().take(most).collect()
}

/// A tool's finding with every credential in its words redacted, the way `redact_text` cuts a failing
/// test's output.
///
/// A tool's message is the tool's, and some quote the value they found: Bandit's B105 says "Possible
/// hardcoded password: '…'" with the password in it. `sv`'s own findings carry a credential only as a
/// `Secret`, redacted when it is made; a tool's came through whole, into every report, the SARIF, the
/// bundle (which had left the file itself out so that the zip carried no secret), and the terminal
/// (deep review S8). The title, description and fix are the tool's text; the impact is `sv`'s, made from
/// the adapter's name, and is redacted too, because a redaction that is not needed costs four
/// characters and one that is missed cannot be taken back.
pub fn redact_tool_text(rules: &SecretRules, finding: &mut Finding) {
    for text in [
        &mut finding.title,
        &mut finding.description,
        &mut finding.impact,
        &mut finding.fix,
    ] {
        *text = redact_text(rules, text).0;
    }
}

/// Where the private folder for the tools' reports is made.
pub fn scratch_dir() -> PathBuf {
    std::env::temp_dir()
}

/// A folder made new for one run, readable and writable by this user alone, with a name nobody can
/// guess, and removed with everything in it when dropped.
#[derive(Debug)]
pub struct PrivateFolder {
    path: PathBuf,
}

impl PrivateFolder {
    pub fn new_in(parent: &Path) -> std::io::Result<Self> {
        use std::hash::{BuildHasher, Hasher};
        let mut last = None;
        for attempt in 0u32..8 {
            // `RandomState` is seeded from the system's randomness, so the name is not the process
            // id and the time, which anyone on the computer can work out.
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u32(attempt);
            let path = parent.join(format!(
                "sv-tools-{:016x}{:016x}",
                hasher.finish(),
                std::collections::hash_map::RandomState::new()
                    .build_hasher()
                    .finish()
            ));
            // Its mode is set under `#[cfg(unix)]` alone (backlog 0628).
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            // `create`, not `create_all`: it fails on anything already there, a link included, so
            // the folder used is always the one made here.
            match builder.create(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.unwrap_or_else(|| std::io::Error::other("no free name")))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.path).ok();
    }
}

#[cfg(test)]
mod folder_tests;

#[cfg(test)]
mod presence_tests;

#[cfg(test)]
mod rule_page_tests;

#[cfg(test)]
mod listens_in_container_tests;

#[cfg(all(test, unix))]
mod stand_in_tests;

#[cfg(all(test, unix))]
mod program_tests;

#[cfg(all(test, unix))]
mod interrupt_tests;

#[cfg(all(test, unix))]
mod fence_tests;
#[cfg(all(test, unix))]
mod not_run_cause_tests;
#[cfg(all(test, unix))]
mod private_copy_tests;
#[cfg(all(test, unix))]
mod progress_tests;
#[cfg(test)]
mod read_list_tests;
#[cfg(all(test, unix))]
mod tool_run_tests;

#[cfg(all(test, unix))]
mod rules_folder_tests;
