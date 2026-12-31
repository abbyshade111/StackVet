//! `sv` — run the StackVet checks against code written anywhere, in any language.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::dbg_macro,
        clippy::todo,
        clippy::unimplemented,
        clippy::undocumented_unsafe_blocks
    )
)]

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use sv_check::advisories;
use sv_check::probes;
use sv_check::sbom;
use sv_check::secrets::SecretRules;
use sv_frameworks::applicability::{ApplicabilityConfig, bucket, requirements_gated_on};
use sv_frameworks::{Condition, Source};
use sv_manifest::{ClaimState, Manifest, consistency, spec};
use sv_run::RunPlan;
use sv_scan::{Evidence, Signatures};
// The report's assembly and what it needs are the library's; the commands below call it.
use sv_cli::*;

// Everything `sv` prints goes through `sv_report::visible`, so no control character from the app, in a
// file name, a finding, or what its tests printed, reaches the terminal (the deep review's improvement 5).
// These shadow the standard macros in every module of this crate below them; an `eprint!` added later wants
// one too. The MCP server writes its protocol to its own writer, not through these.
macro_rules! println {
    () => { ::std::println!() };
    ($($arg:tt)*) => { ::std::println!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}
macro_rules! eprintln {
    () => { ::std::eprintln!() };
    ($($arg:tt)*) => { ::std::eprintln!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}
macro_rules! print {
    ($($arg:tt)*) => { ::std::print!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}

mod baseline;
mod commands;
use commands::{COMMANDS, Command};
mod history;
mod probe_verdict;
mod review;
#[cfg(test)]
mod review_report_read_tests;

/// Runs the command, and ends with its status: 3 for any error `sv` could not get past, whichever
/// command met it, so a pipeline can tell "`sv` did not run" from anything a run found (DESIGN, "Exit
/// codes for CI"). The error is printed as it always was, `Error:` and its causes.
///
/// A panic is a fault in `sv`, so it ends the same way: what failed and where, that it is `sv`'s fault
/// and not the app's, that nothing was assessed, and 3, rather than Rust's own line and 101, a code
/// no document names (backlog 226, part 1, item 5). The panic unwinds first, so whatever cleans up
/// on the way out (the run's containers, the report folder's lock) still does.
/// What a command's own `--help` says beyond its line in the list of commands: kept short, and
/// pointing at the guide where the whole flow is (backlog 0254).
fn more_help(name: &str) -> &'static str {
    match name {
        "review" => {
            "\nIt goes through each entry that does not yet count as yours, shows it, and asks your name:\n\
             \x20 - a finding you set aside, with your reason (`[[finding-review]]` in stackvet.toml)\n\
             \x20 - an answer the AI coding tool proposed that you confirm after looking (`confirmed`\n\
             \x20   under `[design]` or `[checked-by-hand]` in stackvet.toml)\n\
             \x20 - your own answers in security-notes.md\n\
             Then it offers the checks only you can make, each with how to make it, to record in\n\
             your own words; and the things to do before going live, to tick. A tick is a note:\n\
             it credits nothing. Before each question it says what your answer signs, what it does\n\
             not, what it changes, and how long it lasts. `I do not know` records nothing.\n\
             It ends with everything you signed, to change or take back; `sv review --signed` lists\n\
             what you signed before, for the same.\n\
             Each is written back with your name, the date, and a seal. It runs only in your own\n\
             terminal. The whole flow: docs/GETTING-STARTED.md, section 5, \"Answer the questions\".\n"
        }
        "report" => {
            "\nIt writes fourteen files into stackvet-report in the app's folder, unless --out names another.\n\
             Open report.html in a browser first: it is the whole report on one page, and leads to the\n\
             short pages, fix-now.md first, then your-decisions.md, not-examined.md, and information.md.\n\
             compliance.md and security.md say it all in plain text, for you or your AI coding tool;\n\
             before-going-live.md is what to do before the app is on the internet (`sv before-live`\n\
             prints it again); most of the rest are for programs. What each file is for: README.md, \"What a report holds\". What --run needs\n\
             first: docs/INSTALL.md, \"Installing StackVet on your computer, for `--run`\".\n"
        }
        "doctor" => {
            "\nRun it in your app's folder before `sv report --run`: one line each says whether that part is\n\
             ready, and what to do when it is not. The whole flow: docs/INSTALL.md, \"Installing StackVet\n\
             on your computer, for `--run`\".\n"
        }
        "connect" => {
            "\nRun it in your app's folder, then put what it prints in the file it names, or ask your AI\n\
             coding tool to. The whole flow: docs/GETTING-STARTED.md, section 3, \"Connect StackVet to\n\
             your AI tool\".\n"
        }
        _ => "",
    }
}

fn main() {
    crash::install();
    // On a thread whose stack holds the deepest tree that is read (`sv_frameworks::deep_stack`); a panic comes
    // back from it as `catch_unwind` gave it here before. It carries the first thread's name, since the whole run
    // is on it and the panic hook knows the run by that name (`crash::install`).
    let ran = sv_frameworks::deep_stack::run(sv_frameworks::deep_stack::MAIN, run);
    // The crash file, when a panic reached this far (backlog 0237), is written by `write_crash_file` below.
    match ran {
        Ok(Ok(exit::CLEAN)) => {}
        Ok(Ok(code)) => exit::exit_with(code),
        Ok(Err(error)) => {
            use std::io::Write;
            let _ = std::io::stdout().flush();
            eprintln!("Error: {error:?}");
            exit::exit_with(exit::FAILED)
        }
        // The reader went away first (`sv --version | head -1`): its choice, not a fault, so nothing is said and
        // no crash file is written (backlog 0563).
        Err(_) if crash::closed_pipe() => exit::exit_with(exit::CLOSED_PIPE),
        Err(_) => {
            use std::io::Write;
            let _ = std::io::stdout().flush();
            eprintln!("{}", crash::said());
            write_crash_file();
            exit::exit_with(exit::FAILED)
        }
    }
}

/// The crash file, under the history folder, when a panic reached `main` (backlog 0237): the version, the name of the
/// command, and the place of the panic. Never the arguments, and never the panic's message, which can name a path the
/// owner typed. Written only when the folder can be made; a failure to write it does not change the exit.
fn write_crash_file() {
    let Some((_, place)) = crash::noted() else {
        return;
    };
    let command = std::env::args()
        .nth(1)
        .filter(|a| COMMANDS.iter().any(|c| c.name == a.as_str()))
        .unwrap_or_else(|| "none".to_owned());
    let Some(folder) = history::folder() else {
        return;
    };
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let text = format!(
        "version: {}\ncommand: {command}\nplace: {place}\n",
        env!("CARGO_PKG_VERSION")
    );
    let _ = std::fs::write(folder.join(format!("crash-{secs}.txt")), text);
}

/// The command named on the command line, and the status it ends with when it finished.
fn run() -> Result<i32> {
    // Only in a debug build, so the crash path can be tested: no released `sv` has it.
    #[cfg(debug_assertions)]
    if std::env::var_os("SV_PANIC_FOR_TEST").is_some() {
        panic!("a panic asked for by SV_PANIC_FOR_TEST");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(first) = args.first().map(String::as_str) else {
        print_help();
        return Ok(exit::CLEAN);
    };
    match first {
        "--help" | "-h" | "help" => {
            print_help();
            return Ok(exit::CLEAN);
        }
        "--version" | "-V" | "version" => {
            println!("{}", version_line());
            // Which data this copy reads, so an install whose data is older than the code says so.
            match sv_frameworks::data::dir() {
                Ok(dir) => println!("data: {}", dir.display()),
                Err(why) => println!("data: none found. {why}"),
            }
            return Ok(exit::CLEAN);
        }
        _ => {}
    }
    let Some(command) = COMMANDS.iter().find(|c| c.name == first) else {
        print_help();
        bail!("unknown command: {first}");
    };
    // The name of the command, for the opt-in SV_LOG file (backlog 0237): never its arguments.
    sv_cli::own_log::line(&format!("command {}", command.name));
    let rest = &args[1..];
    if rest.iter().any(|a| a == "--help" || a == "-h") {
        print!("USAGE:\n{}{}", command.help, more_help(command.name));
        return Ok(exit::CLEAN);
    }
    // Every command reads sv's own data, so a copy that cannot find it says so before doing
    // anything, rather than reading some files from the build folder and going without others
    // (ADR-036).
    if let Err(why) = sv_frameworks::data::dir() {
        bail!("{why}");
    }
    check_args(command, rest)?;
    let finished = |done: Result<()>| done.map(|()| exit::CLEAN);
    match command.name {
        "init" => {
            println!("{}", spec::STARTER_MANIFEST);
            if stdout_is_a_file() {
                // `sv init > stackvet.toml`: the instructions after the starter file are prose,
                // and would make the file one `sv` cannot read (gap analysis 5.3).
                eprintln!(
                    "Wrote only the starter stackvet.toml, because the output went into a file. \
                     The instructions for your AI coding tool were left out: run `sv init` \
                     without `>` to read them, or let your AI coding tool call stackvet_spec."
                );
            } else {
                println!("{}", spec::INSTRUCTIONS);
                print!("{}", prompts_at_start());
            }
            Ok(exit::CLEAN)
        }
        "scope" => finished(cmd_scope(rest.first().map(PathBuf::from))),
        "plan" => finished(cmd_plan(rest.first().map(PathBuf::from))),
        "preflight" => finished(cmd_preflight(rest.first().map(PathBuf::from))),
        "brief" => finished(cmd_brief(rest)),
        "notes" => finished(cmd_notes(rest.first().map(PathBuf::from))),
        "questions" => finished(cmd_questions(rest.first().map(PathBuf::from))),
        "rules" => finished(cmd_rules(rest)),
        "explain" => finished(cmd_explain(rest)),
        "prompts" => finished(cmd_prompts(rest)),
        "probe" => cmd_probe(rest),
        "run" => cmd_run(rest),
        "weaken" => cmd_weaken(rest),
        "check" => cmd_check(rest),
        "sbom" => finished(cmd_sbom(rest)),
        "audit" => cmd_audit(rest),
        "report" => cmd_report(rest),
        "dashboard" => finished(cmd_dashboard(rest)),
        "compare" => finished(sv_cli::compare::command(rest)),
        "export" => finished(sv_cli::oscal::command(rest)),
        "history" => finished(history::command(rest)),
        "review" => finished(review::cmd_review(
            rest.iter()
                .find(|a| !a.starts_with("--"))
                .map(PathBuf::from),
            rest.iter().any(|a| a == "--no-report"),
            rest.iter().any(|a| a == "--signed"),
        )),
        "before-live" => {
            print!("{}", sv_cli::before_live::command(rest)?);
            Ok(exit::CLEAN)
        }
        "bundle" => finished(cmd_bundle(rest)),
        "connect" => {
            let printed = sv_cli::connect::command(rest)?;
            print!("{printed}");
            eprintln!("{}", sv_cli::connect::where_it_goes(rest));
            if let Some(dropped) = sv_cli::connect::what_pasting_drops(rest, &printed) {
                eprintln!("{dropped}");
            }
            Ok(exit::CLEAN)
        }
        "hook-record" => finished(sv_cli::hook_record::command(rest, std::io::stdin())),
        "doctor" => finished(cmd_doctor(rest)),
        "mcp" => finished(mcp::cmd_mcp(rest)),
        other => unreachable!("{other} is in COMMANDS and has no arm"),
    }
}

/// Refuses what a command cannot take before it runs, so an option is never read as a folder: an unknown
/// option, an option missing its value, and a second word where the command takes one or none.
fn check_args(command: &Command, args: &[String]) -> Result<()> {
    let refuse = |problem: String| -> Result<()> {
        bail!("{problem}\n\nUSAGE:\n{}", command.help.trim_end())
    };
    let name = command.name;
    let mut words = 0;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if command.valued.contains(&arg.as_str()) {
            match rest.next() {
                None => return refuse(format!("`{arg}` needs a value after it")),
                // `sv report --out --run` once wrote the report to a folder named `--run` and did
                // not run the app (the deep review's improvement 7).
                Some(value) if value.starts_with("--") => {
                    return refuse(format!(
                        "`{arg}` needs a value after it, and was given the option {value}. A \
                         folder or file whose name starts with `-` can be given as ./{value}"
                    ));
                }
                Some(_) => {}
            }
        } else if command.flags.contains(&arg.as_str()) {
        } else if arg.starts_with('-') && arg.len() > 1 {
            let known: Vec<&str> = command
                .flags
                .iter()
                .chain(command.valued)
                .copied()
                .collect();
            let takes = if known.is_empty() {
                "it takes no options but --help".to_owned()
            } else {
                format!("it takes {}, and --help", known.join(", "))
            };
            return refuse(format!(
                "unknown option for `sv {name}`: {arg} ({takes}). A folder whose name starts with `-` \
                 can be given as ./{arg}"
            ));
        } else {
            words += 1;
            match command.word {
                None => {
                    return refuse(format!(
                        "`sv {name}` takes only options, and was given {arg}"
                    ));
                }
                Some(word) if words > 1 && !word.ends_with("...") => {
                    return refuse(format!(
                        "`sv {name}` takes one {word}, and was given a second: {arg}"
                    ));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// `sv --version`: the version, and the commit the build was made from, as a bundle records it.
fn version_line() -> String {
    sv_cli::doctor::version_line()
}

fn print_help() {
    let mut text = String::from(
        "sv — check an app against OWASP ASVS 5.0, AISVS 1.0 and Secure by Design.\n\nUSAGE:\n",
    );
    for command in COMMANDS {
        text.push_str(command.help);
    }
    text.push_str(
        "  sv --version       the version, the commit it was built from, and the folder it reads its\n                     data from\n",
    );
    text.push_str(
        "\nEXIT STATUS:\n  For sv check, sv report, sv audit, and sv run: 0 finished; 1 needs attention (sv audit, or\n  --fail-on); 2 not assessed (a check could not run); 3 sv itself failed. `sv COMMAND --help`\n  says what each means for it. Every other command ends with 0, or 3 when it failed.\n",
    );
    text.push_str(
        "\nNEW TO THIS?\n  docs/GETTING-STARTED.md walks through setup, the build, and the report; `sv doctor` says\n  whether everything is ready.\n",
    );
    println!("{text}");
}

/// Breaks a paragraph into lines that fit a terminal.
///
/// These reasons are written as prose, for a reader who is not a programmer, and a single
/// five-hundred-character line is prose nobody reads.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Prints one feature's brief, or the features there are when none is named. Like the plan, it
/// is not a check, so it ends clean whatever the app holds.
fn cmd_brief(args: &[String]) -> Result<()> {
    let feature = args
        .iter()
        .position(|a| a == "--feature")
        .and_then(|i| args.get(i + 1));
    let path = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--feature"))
        .map(|(_, a)| PathBuf::from(a));
    let Some(feature) = feature else {
        let features = brief::Features::load(&feature_briefs_path())?;
        println!("Name a feature with --feature:");
        for f in &features.features {
            println!("  {:<18} {}", f.id, f.name);
        }
        return Ok(());
    };
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    let loaded = Loaded::load()?;
    // The feature is checked before the report is built, so a misspelt name is said at once.
    brief::Features::load(&feature_briefs_path())?.get(feature)?;
    // Before stackvet.toml is written, the brief gives what does not wait for it.
    let brief = if sv_manifest::locate(&app_dir)?.is_some() {
        let report = assemble_report(&app_dir, &plan_options(), &loaded)?;
        brief_for(&report, feature, &loaded)?
    } else {
        brief_without_manifest(feature, &loaded)?
    };
    print!(
        "{}",
        brief::markdown_with(&brief, &sv_report::fence::Fence::none())
    );
    Ok(())
}

/// Prints the plan. A plan is not a check, so it ends clean whatever the app holds.
fn cmd_plan(path: Option<PathBuf>) -> Result<()> {
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    let report = assemble_report(&app_dir, &plan_options(), &Loaded::load()?)?;
    print!("{}", plan::markdown(&plan_for(&app_dir, &report)?));
    Ok(())
}

fn cmd_preflight(path: Option<PathBuf>) -> Result<()> {
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    let (items, ahead, left_out, unread) = preflight::of(&app_dir)?;
    print!(
        "{}",
        preflight::markdown(&items, &ahead, &left_out, &unread)
    );
    Ok(())
}

fn cmd_scope(path: Option<PathBuf>) -> Result<()> {
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    let manifest = Manifest::load_in(&app_dir)?.0;

    let data = data_dir()?;
    let frameworks = load_frameworks(&data)?;
    let overlay = overlay_path();
    let config = ApplicabilityConfig::load_v2(&data.join("knowledge"), &overlay)?;

    // The scanner answers the `derived` conditions from the code, and checks each of the
    // manifest's claims against it. Corroboration only ever moves toward more requirements
    // applying: a claim of "no" cannot survive the code saying otherwise.
    let signatures = Signatures::load_all(&[&signatures_path(), &corroborators_path()])?;
    let report = scan_for(
        &manifest,
        &sv_scan::files::Listing::of(&app_dir),
        &signatures,
    )?;
    let (ctx, resolved) = sv_manifest::resolve(&manifest, &report.as_corroborator());
    let buckets = bucket(&frameworks, &config, &ctx, manifest.target_level());

    println!(
        "{} — ASVS level {}",
        if manifest.app.name.is_empty() {
            "(unnamed app)"
        } else {
            &manifest.app.name
        },
        manifest.target_level()
    );
    if let Some(why) = manifest.level_from_unanswered_data() {
        println!("{why}");
    }
    if let Some(why) = manifest.level_from_unknown_data() {
        println!("{why}");
    }
    if !report.ecosystems.is_empty() {
        let names: Vec<&str> = report.ecosystems.iter().map(|e| e.name.as_str()).collect();
        println!(
            "\nRead {} source file{} in {}; package manifests: {}.",
            report.files_read,
            if report.files_read == 1 { "" } else { "s" },
            report
                .languages
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
            names.join(", ")
        );
    }
    for eco in &report.unpinned {
        println!(
            "  {} does not pin every version it installs (see {}), so what is actually installed cannot be known.",
            eco.label(),
            eco.manifest
        );
    }
    for unread in &report.unread_manifests {
        println!(
            "  {} was not read: {}, so a technology known only by its package may read as not used.",
            unread.manifest, unread.why
        );
    }
    if !report.unread_extensions.is_empty() {
        let exts: Vec<&str> = report
            .unread_extensions
            .iter()
            .map(String::as_str)
            .collect();
        println!(
            "  The technology scan did not look in these file types, so it cannot say a technology is absent: {}.",
            exts.join(", ")
        );
    }

    println!(
        "\n{} apply, {} do not, {} not assessed, {} above this level ({} loaded).",
        buckets.applicable.len(),
        buckets.not_applicable.len(),
        buckets.not_assessed.len(),
        buckets.out_of_level.len(),
        frameworks.len()
    );

    let contradicted: Vec<&sv_manifest::ResolvedClaim> = resolved
        .iter()
        .filter(|r| r.state == ClaimState::Contradicted)
        .collect();
    if !contradicted.is_empty() {
        println!(
            "\nThe code names something that usually means the app does what the manifest says it \
             does not, for {} thing{}, so those requirements are switched on. If the app does not do \
             one of these, leave the code as it is and tell the person; the requirements stay \
             switched on:",
            contradicted.len(),
            if contradicted.len() == 1 { "" } else { "s" }
        );
        for c in &contradicted {
            let how = report
                .answers
                .iter()
                .find(|a| a.condition == c.condition)
                .map(|a| describe(&a.evidence))
                .unwrap_or_default();
            println!(
                "  stackvet.toml says {} is {}, but {how}",
                c.condition.name(),
                match c.claimed {
                    Some(false) => "not used",
                    _ => "unset",
                }
            );
            let gated =
                requirements_gated_on(&frameworks, &config, c.condition, manifest.target_level());
            if gated == 0 {
                println!(
                    "       On its own this changes no requirement: nothing in the OWASP data \
                     turns on {}.",
                    c.condition.name()
                );
            } else {
                println!("       {gated} requirements turn on this.");
            }
        }
    }

    let unverifiable = resolved
        .iter()
        .filter(|r| r.state == ClaimState::Unverifiable && r.claimed == Some(true))
        .count();
    if unverifiable > 0 {
        println!(
            "\n{unverifiable} of the manifest's claims are asserted and not verified: `sv` looked \
             and found nothing,\nwhich for these is not the same as finding they are absent."
        );
    }

    // Claims nothing could check, said out loud. Silence here would read as a clean scan.
    let uncheckable: Vec<(&str, &str)> = report
        .answers
        .iter()
        .filter_map(|a| match &a.evidence {
            Evidence::NoCheckExists { reason } => Some((a.condition.name(), reason.as_str())),
            _ => None,
        })
        .collect();
    if !uncheckable.is_empty() {
        println!(
            "\n{} of the manifest's claims cannot be checked from the code at all, by anything, \
             ever:",
            uncheckable.len()
        );
        for (name, why) in &uncheckable {
            println!("  {name} —");
            for line in wrap(why, 94) {
                println!("      {line}");
            }
        }
    }

    let mut blocked: std::collections::BTreeMap<Condition, usize> = Default::default();
    for na in &buckets.not_assessed {
        for c in &na.blocked_on {
            *blocked.entry(*c).or_default() += 1;
        }
    }

    if !buckets.not_assessed.is_empty() {
        println!(
            "\n{} are NOT ASSESSED: something has to answer a question about this app before\n\
             anyone can say whether they apply. They are not passes and not exclusions.",
            buckets.not_assessed.len()
        );
        for (condition, n) in &blocked {
            let who = match condition.source() {
                Source::Claim => "stackvet.toml does not say",
                Source::Derived => "no scanner reads this from the code yet",
            };
            println!("  {n:>3}  {:<22} {who}", condition.name());
        }
    }

    // An exclusion resting on somebody's word is weaker than one resting on their dependencies,
    // and a report that prints them identically overstates the first.
    let claimed = buckets
        .not_applicable
        .iter()
        .filter(|na| na.source == Source::Claim)
        .count();
    // A claim can be wrong, change no requirement directly, and still matter — because of what it
    // implies about the data categories, which set the target level.
    let inconsistencies = consistency::check(&manifest, &resolved);
    if !inconsistencies.is_empty() {
        println!("\nWorth checking in stackvet.toml:");
        for i in &inconsistencies {
            println!("  {}", i.explain());
        }
    }

    // Questions the manifest asks that currently decide nothing. Better said plainly than left for
    // someone to discover after answering them carefully.
    let inert: Vec<&str> = Condition::ALL
        .iter()
        .filter(|c| c.source() == Source::Claim)
        // `level2` is computed from the audience and the data categories rather than answered,
        // and `self-assessment` is v1's notion of checking itself. Neither is a question anyone
        // fills in, so listing them as answered would be untrue.
        .filter(|c| {
            !matches!(
                c,
                Condition::Always
                    | Condition::Never
                    | Condition::SelfAssessment
                    | Condition::Level2
            )
        })
        .filter(|c| {
            resolved
                .iter()
                .any(|r| r.condition == **c && r.claimed.is_some())
        })
        .filter(|c| requirements_gated_on(&frameworks, &config, **c, manifest.target_level()) == 0)
        .map(|c| c.name())
        .collect();
    if !inert.is_empty() {
        println!(
            "\nAnswered in stackvet.toml but gating nothing: {}.\n\
             No requirement in ASVS 5.0, AISVS 1.0 or Appendix C turns on these, so answering them\n\
             differently changes no result. They are kept because they describe the app and because\n\
             a future revision of the standards may use them.",
            inert.join(", ")
        );
    }

    let found: Vec<&sv_scan::Answer> = report
        .answers
        .iter()
        .filter(|a| a.value == Some(true))
        .collect();
    if !found.is_empty() {
        println!("\nRead from the code, so nobody had to be believed:");
        for a in &found {
            let how = match &a.evidence {
                Evidence::Dependency { name, manifest } => {
                    format!("`{name}` declared in {manifest}")
                }
                Evidence::Source { pattern, file } => format!("`{pattern}` in {file}"),
                Evidence::Language { language } => format!("the app contains {language}"),
                _ => String::new(),
            };
            println!("  {:<16} {how}", a.condition.name());
        }
    }
    println!(
        "\nDoes not apply: {} in total — {} because the manifest says so, {} read from the code.",
        buckets.not_applicable.len(),
        claimed,
        buckets.not_applicable.len() - claimed
    );
    for na in buckets.not_applicable.iter().take(8) {
        println!("  {} — {}", na.id, na.reason);
    }
    if buckets.not_applicable.len() > 8 {
        println!("  … and {} more", buckets.not_applicable.len() - 8);
    }
    Ok(())
}

/// Asks the owner's own live site the handful of questions only it can answer.
///
/// The address is an argument and never comes from a file: see `sv_check::production`, where the
/// limits on what this may do are set out and tested.
fn cmd_probe(args: &[String]) -> Result<i32> {
    let mut url = None;
    // A copy of Chromium's HSTS preload list the owner downloaded. `sv` never fetches it: looking a
    // name up in somebody else's service tells that service which site is being checked.
    let mut preload_file: Option<PathBuf> = None;
    // A path of the app's API, asked over plain HTTP as a program asks (V4.1.2). Typed here, like
    // the address, and never read from a file (ADR-027).
    let mut api: Option<&str> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--hsts-preload" => {
                preload_file = Some(PathBuf::from(
                    rest.next()
                        .context("--hsts-preload needs the list's file")?,
                ));
            }
            "--api" => {
                api = Some(
                    rest.next()
                        .context("--api needs a path of the app's API, such as /api/health")?,
                );
            }
            other if other.starts_with('-') => bail!("unknown option: {other}"),
            other => url = Some(other),
        }
    }
    let preload = match &preload_file {
        Some(path) => Some(
            std::fs::read_to_string(path)
                .with_context(|| format!("reading the HSTS preload list at {}", path.display()))?,
        ),
        None => None,
    };
    let Some(url) = url else {
        bail!(
            "give the address your app is served from, for example:\n  \
             sv probe https://your-app.example.com\n\n\
             This makes a handful of read-only requests to that address and nothing else. It sends \
             no cookies and no credentials, never signs in, and cannot change anything."
        );
    };
    let target = sv_check::production::read_target(url).map_err(|why| anyhow::anyhow!("{why}"))?;
    let target = match api {
        Some(path) => target
            .with_api(path)
            .map_err(|why| anyhow::anyhow!("{why}"))?,
        None => target,
    };
    if !sv_check::production::Curl::available() {
        bail!(
            "`curl` is not on this computer, and this check uses it for the connection so that the \
             certificate is judged by your system's own trust store. Install curl and run this again."
        );
    }

    println!(
        "Asking {} the few things only a live site can answer.",
        target.host
    );
    println!(
        "Read-only: it fetches headers from that address over HTTPS and over plain HTTP, sends no \
         cookies and no credentials, and follows no redirect to any other host.{}\n",
        if target.api.is_some() {
            " It also asks the API address you named, over plain HTTP, the way a program would."
        } else {
            ""
        }
    );

    // Looked up once, here, and every address checked before anything is sent: a name that leads
    // to this computer or its network is refused, and curl is held to the addresses checked.
    let addresses =
        sv_check::production::addresses(&target, &mut sv_check::production::SystemResolver)
            .map_err(|why| anyhow::anyhow!("{why}"))?;
    let mut http = sv_check::production::Curl::held_to(&target, &addresses);
    let mut out = sv_check::production::run(&mut http, &target);
    // Whether the site answered at all, decided from its own answers before the two questions
    // below, which ask DNS and a local file rather than the site.
    let reached = probe_verdict::reached(&out);
    let live = sv_check::live_tls::run(
        &mut sv_check::live_tls::SystemDns,
        &target.host,
        preload.as_deref(),
    );

    println!("It asked for:");
    for url in &out.requested {
        println!("  {url}");
    }
    for asked in &live.asked {
        println!("  {asked}");
    }
    println!();
    out.findings.extend(live.findings);
    out.verified.extend(live.verified);
    out.not_assessed.extend(live.not_assessed);

    say_probe_result(&out, reached);
    // Not assessed when the address could not be reached, so a CI step fails rather than passing on
    // an address this never touched (backlog 0235; ADR-029, Later).
    Ok(probe_verdict::exit_code(reached))
}

/// What `sv probe` says it found: that it could not reach the address, or what came back wrong, what it checked and
/// found nothing wrong with, and what it could not settle, then that it says nothing about the code. Part of
/// `cmd_probe`, moved out of it on 22 October 2026 (backlog 0324), word for word.
fn say_probe_result(out: &sv_check::production::Outcome, reached: bool) {
    if !reached {
        // Nothing was reached, so nothing about the site itself was asked. Saying "nothing came
        // back wrong" here reads as a pass, and a clean-looking answer from a site this never
        // touched is the worst thing this command could print.
        if out
            .not_assessed
            .iter()
            .any(|(_, why)| why.contains(sv_check::production::NOT_HELD))
        {
            // Something answered, and not at an address this command had checked (backlog 0865). "Could not reach"
            // would be untrue, and would hide the one thing worth knowing here.
            println!(
                "Its request went to an address it had not checked, so it threw the answer away and has nothing \
                 to say about the site either way."
            );
        } else {
            println!(
                "It could not reach that address, so it has nothing to say about it either way."
            );
        }
        if !out.findings.is_empty() {
            println!("Its DNS and the preload list were still asked about:\n");
        }
    } else if out.findings.is_empty() {
        println!("Nothing it asked about came back wrong.");
    }
    if !out.findings.is_empty() {
        if reached {
            println!(
                "{} thing{} to fix:\n",
                out.findings.len(),
                if out.findings.len() == 1 { "" } else { "s" }
            );
        }
        for f in &out.findings {
            println!("[{}] {}", f.severity.name(), f.title);
            for line in wrap(&f.description, 76) {
                println!("  {line}");
            }
            for line in wrap(&f.fix, 76) {
                println!("  → {line}");
            }
            println!();
        }
    }
    if !out.verified.is_empty() {
        println!("What it checked and found nothing wrong with:");
        for v in &out.verified {
            for line in wrap(&format!("{}: {}", v.check_id, v.scope), 76) {
                println!("  {line}");
            }
        }
        println!();
    }
    if !out.not_assessed.is_empty() {
        println!("What it could not settle:");
        for (ids, why) in &out.not_assessed {
            for line in wrap(&format!("{ids} — {why}"), 76) {
                println!("  {line}");
            }
        }
        println!();
    }
    println!(
        "This says nothing about the code. Run `sv report` in the app folder for that, and read \
         the two together."
    );
}

/// Writes `security-notes.md`: the questions no tool can answer, for the requirements that apply.
fn cmd_notes(path: Option<PathBuf>) -> Result<()> {
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    let NotesWritten {
        path: out_path,
        asked,
        already,
        kept,
    } = write_notes_file(&app_dir)?;
    println!("Wrote {}.", out_path.display());
    if kept {
        println!(
            "\nSome of the text in it is not under any question. It is kept as you wrote it, near \
             the top, under \"{}\"; the report does not read it as an answer.",
            sv_check::notes::KEPT_HEADING.trim_start_matches("## ")
        );
    }
    if asked == 0 {
        println!(
            "None of the requirements that ask for a written decision apply to this app, so there \
             is nothing to answer yet."
        );
        return Ok(());
    }
    println!(
        "\n{asked} question{} nobody but you can answer: what the rules are, who may do what, how \
         long things are kept. {}",
        if asked == 1 { "" } else { "s" },
        if already == 0 {
            "None is answered yet.".to_owned()
        } else {
            format!("{already} already answered.")
        }
    );
    println!(
        "\nAnswering one makes its requirement *documented* in the report, when the answer starts \
         with `Written by: owner`. That is not the same as checked: nothing here reads whether your \
         answer is right, or whether the app does what it says. One your AI coding tool wrote, or \
         one that does not say who wrote it, counts for less, as *stated by the AI coding tool*."
    );
    Ok(())
}

/// Prints the prompts for the AI coding tool: for one requirement, for what an app's last report
/// shows unproven, or all of them.
/// `sv explain ID [--app DIR]`: one requirement explained (`explain.rs`).
fn cmd_explain(args: &[String]) -> Result<()> {
    let mut id = None;
    let mut app = None;
    let mut report = None;
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        match arg.as_str() {
            "--app" => app = words.next().map(PathBuf::from),
            "--report" => report = words.next().map(PathBuf::from),
            other if other.starts_with("--") => bail!("unknown option: {other}"),
            other => id = Some(other.to_owned()),
        }
    }
    let id = id.context("give the requirement's id, such as `sv explain V7.4.1`")?;
    print!(
        "{}",
        sv_cli::explain::command(&id, app.as_deref(), report.as_deref())?
    );
    Ok(())
}

fn cmd_prompts(args: &[String]) -> Result<()> {
    // `sv prompts report`: the one for reading the report with the person (backlog 0217 part 5).
    if args.first().map(String::as_str) == Some("report") {
        anyhow::ensure!(
            args.len() == 1,
            "`sv prompts report` takes nothing more: it prints one prompt, the same for every app"
        );
        print!("{}", sv_cli::report_prompt::with_mark());
        return Ok(());
    }
    // The only word it takes is `report`, first; any other would otherwise be passed over unread.
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if ["--requirement", "--app", "--report"].contains(&arg.as_str()) {
            rest.next();
        } else if !arg.starts_with("--") {
            bail!("`sv prompts` takes one word, `report`, and was given {arg}");
        }
    }
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let requirement = value("--requirement");
    let report = match (value("--report"), value("--app")) {
        (Some(file), _) => Some(PathBuf::from(file)),
        (None, Some(app)) => {
            Some(sv_scan::ecosystems::default_report_dir_in(Path::new(app)).join("report.json"))
        }
        (None, None) => None,
    };
    if let Some(report) = report {
        anyhow::ensure!(
            requirement.is_none(),
            "give either --requirement or --app (or --report), not both"
        );
        print!("{}", prompts_for_report(&report)?.text);
        return Ok(());
    }
    let frameworks = load_frameworks(&data_dir()?)?;
    let (_, _, text) = prompts_for(&frameworks, requirement)?;
    print!("{text}");
    Ok(())
}

/// Writes the coding rules into the app's `AGENTS.md`, between `sv`'s markers, or prints them.
fn cmd_rules(args: &[String]) -> Result<()> {
    let mut app_dir = PathBuf::from(".");
    let mut print = false;
    for arg in args {
        match arg.as_str() {
            "--print" => print = true,
            other if other.starts_with("--") => bail!("unknown option: {other}"),
            other => app_dir = sv_check::adapters::clean_folder(Path::new(other)),
        }
    }
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    let found = coding_rules_for(&app_dir)?;
    let section = found.agents_markdown();
    if print {
        print!("{section}");
        return Ok(());
    }
    let path = app_dir.join("AGENTS.md");
    // Before reading, too: an AGENTS.md that is a link would have the file it points at read in and
    // then written over (deep review S3).
    refuse_link(&path, FILE_LINK)?;
    let existing = match sv_frameworks::plain::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let text = found
        .rules
        .into_agents_file(existing.as_deref(), &section)
        .with_context(|| format!("{} was left as it was", path.display()))?;
    write_without_following(&app_dir, "AGENTS.md", text.as_bytes())?;
    println!(
        "Wrote {} security rule{} for your AI coding tool into {}{}.",
        found.given.len(),
        if found.given.len() == 1 { "" } else { "s" },
        path.display(),
        match &existing {
            Some(text) if text.contains(sv_check::coding_rules::BEGIN) => {
                ", replacing only the section `sv` wrote there"
            }
            Some(_) => ", after what was already in it, which is unchanged",
            None => "",
        }
    );
    // Claude Code reads AGENTS.md only when the app has no CLAUDE.md, so a CLAUDE.md the app already
    // has gets a marked import of it, and each tool that will still not see the rules is named
    // (ADR-144).
    let plan = sv_check::tool_files::plan(&app_dir);
    match &plan.claude {
        Some(sv_check::tool_files::Claude::Import { file, import }) => {
            let (dir, name) = match file.rsplit_once('/') {
                Some((folder, name)) => (app_dir.join(folder), name),
                None => (app_dir.clone(), *file),
            };
            let path = dir.join(name);
            let existing = sv_frameworks::plain::read_to_string(&path)
                .with_context(|| format!("reading {}", path.display()))?;
            let section = sv_check::tool_files::claude_section(import);
            match found.rules.into_agents_file(Some(&existing), &section) {
                Ok(text) => {
                    if text != existing {
                        write_without_following(&dir, name, text.as_bytes())?;
                    }
                    println!(
                        "Added the line `{import}` to {}, between sv's markers, so Claude Code reads \
                         the rules too; the rest of the file is unchanged.",
                        path.display()
                    );
                }
                Err(e) => println!("{} was left as it was: {e}.", path.display()),
            }
        }
        Some(sv_check::tool_files::Claude::AlreadyImports { file }) => println!(
            "{file} already brings in AGENTS.md, so Claude Code reads the rules; it was left as it was."
        ),
        None => {}
    }
    for note in &plan.notes {
        println!("{note}");
    }
    if !found.filtered {
        println!(
            "There is no stackvet.toml yet, so every rule is included. Run `sv rules` again once \
             it is written, and the rules that do not apply to this app are left out."
        );
    } else if found.withheld > 0 {
        println!(
            "{} left out, because what {} about does not apply to this app.",
            if found.withheld == 1 {
                "1 rule is".to_owned()
            } else {
                format!("{} rules are", found.withheld)
            },
            if found.withheld == 1 {
                "it is"
            } else {
                "they are"
            }
        );
    }
    println!(
        "\nThey are instructions for the tool, not a check: following them is not evidence that the \
         app meets anything. They are adapted from OWASP AISVS 1.0 Appendix C, under CC BY-SA 4.0; \
         the file says so, with a link."
    );
    Ok(())
}

/// The questions only a person can answer, written for the AI coding tool to ask them. For a tool
/// that cannot use `sv mcp`: the owner pastes this into its chat.
fn cmd_questions(path: Option<PathBuf>) -> Result<()> {
    let app_dir = path.unwrap_or_else(|| PathBuf::from("."));
    sv_manifest::locate_or_bail(&app_dir)?;
    let report = assemble_report(
        &app_dir,
        &ReportOptions::reading_only("`sv questions`"),
        &Loaded::load()?,
    )?;
    println!(
        "Paste everything below into your AI coding tool's chat. It will ask you these one at a \
         time.\n"
    );
    print!("{}", sv_report::interview::text(&report));
    Ok(())
}

fn cmd_weaken(args: &[String]) -> Result<i32> {
    let mut app_dir = PathBuf::from(".");
    let mut most = sv_cli::weaken::USUAL;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--most" => {
                most = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .filter(|n| *n > 0)
                    .context("--most needs a number of pages, 1 or more")?;
            }
            other if other.starts_with('-') => bail!("unknown option: {other}"),
            other => app_dir = sv_check::adapters::clean_folder(Path::new(other)),
        }
    }
    sv_cli::weaken::run(&app_dir, most)
}

fn cmd_run(args: &[String]) -> Result<i32> {
    let mut app_dir = PathBuf::from(".");
    // Opt-in: waiting out the session timeouts the owner states can take as long as they are.
    let mut slow = false;
    for arg in args {
        match arg.as_str() {
            "--slow" => slow = true,
            other if other.starts_with('-') => bail!("unknown option: {other}"),
            other => app_dir = sv_check::adapters::clean_folder(Path::new(other)),
        }
    }
    let manifest = Manifest::load_in(&app_dir)?.0;

    println!("Starting {} behind the network fence…", manifest.app.name);
    // One walk of the folder for the whole run (backlog 0354).
    let listing = sv_scan::files::Listing::of(&app_dir);
    let private_files = private_files(&listing);
    let requests = RunPlan::from_manifest(&manifest, &app_dir)
        .map(|plan| anonymous_requests(&plan, &private_files))
        .unwrap_or_default();
    if slow {
        println!(
            "With --slow: this waits out the session timeouts stackvet.toml states, and ten \
             minutes before using an emailed sign-in code, so it can take as long as they are."
        );
    }
    // The routes nothing asked about are the report's to list, so none is asked for here (ADR-173).
    match probe_the_running_app(&manifest, &app_dir, slow, &private_files, Vec::new()) {
        Err((reason, _)) => {
            println!("\nNot assessed.\n\n{reason}");
            // Nothing about the running app was checked, which ADR-029 says with a 2, as `sv check` and
            // `sv report` do when a check could not run (the owner's decision, 6 October 2026).
            return Ok(exit::NOT_ASSESSED);
        }
        Ok((outcome, plan)) => {
            if let Some(removed) = sv_run::cleanup::removed_sentence(&outcome.left_over_removed) {
                println!("\n{removed}");
            }
            println!("\nThe app started and answered on {}.", plan.health_path);
            if let Some(installed) = sv_run::install::sentence(&outcome.installed) {
                println!("\n{installed}");
            }
            println!("\n{}", outcome.fence.explain());
            if let Some(container) = outcome.container.sentences() {
                println!("\n{container}");
            }
            println!(
                "\n{}",
                sv_run::resources::sentence(outcome.resources.as_ref())
            );
            let (findings, verified, signed_in_not_assessed) = running_app_evidence(
                &outcome,
                &plan,
                &private_files,
                &sv_check::route_guards::read_all(&listing),
                &sv_check::public_word::confirmed(
                    &manifest,
                    &sv_check::seal::Checker::for_app(&app_dir),
                ),
            );
            println!(
                "\nAsked it {} question{}, as somebody who has not signed in.",
                outcome.probe_responses.len(),
                if outcome.probe_responses.len() == 1 {
                    ""
                } else {
                    "s"
                }
            );
            let unanswered = requests
                .len()
                .saturating_sub(outcome.probe_responses.len() + outcome.probes_rate_limited.len());
            if unanswered > 0 {
                println!("  {unanswered} got no answer at all, so nothing is claimed about them.");
            }
            if let Some(gap) = rate_limited_gap(&outcome.probes_rate_limited) {
                println!("  {} — {}", gap.what, gap.why);
            }
            if let Some(gap) = sidecar_lost_gap(outcome.sidecar_lost.as_deref()) {
                println!("  {} — {}", gap.what, gap.why);
            }

            if let Some(gap) = database_lost_gap(outcome.database_lost.as_ref()) {
                println!("  {} — {}", gap.what, gap.why);
            }

            for (lead, asked) in outcome.asked() {
                if !asked.steps.is_empty() {
                    println!("\nThen, {lead}: {}.", asked.steps.join("; "));
                }
            }

            // What the probes cannot reach comes before what they found, for the usual reason.
            println!("\nNot assessed by these probes:");
            for (requirements, why) in probes::running_app_gaps(
                outcome.signed_in.is_some(),
                &outcome.probe_responses,
                &sbom::build(&app_dir).components,
            ) {
                println!("  {requirements} — {why}");
            }
            for (requirements, why) in &signed_in_not_assessed {
                println!("  {requirements} — {why}");
            }

            if !verified.is_empty() {
                println!(
                    "\n{} thing{} the running app got right:",
                    verified.len(),
                    if verified.len() == 1 { "" } else { "s" }
                );
                for v in &verified {
                    println!("  {} — checked: {}", v.check_id, v.scope);
                    if !v.requirement_ids.is_empty() {
                        println!("     evidence about: {}", v.requirement_ids.join(", "));
                    }
                }
                println!("  These are the only places anything here watched the app do the right");
                println!("  thing, rather than failing to catch it doing the wrong one.");
            }

            if findings.is_empty() {
                println!("\nNothing wrong in what was asked.");
            } else {
                println!(
                    "\n{} thing{} the running app got wrong:",
                    findings.len(),
                    if findings.len() == 1 { "" } else { "s" }
                );
                for f in &findings {
                    println!("\n  [{}] {}", f.severity.name(), f.title);
                    println!("     {}", f.description);
                    println!("     what to do: {}", f.fix);
                    if !f.requirement_ids.is_empty() {
                        println!("     evidence about: {}", f.requirement_ids.join(", "));
                    }
                }
            }

            match outcome.tests {
                None => println!(
                    "\nstackvet.toml declares no test command, so no test evidence was \
                     collected. That is recorded as not assessed, not as a pass."
                ),
                Some(sv_run::TestResult {
                    database_lost: Some(lost),
                    ..
                }) => println!("\nThe app's own tests credit nothing. {lost}."),
                Some(result) if result.stopped_after.is_some() => println!(
                    "\nThe app's own tests had not finished after {}, the most a test run may \
                     take, and were stopped. A suite cut short credits nothing.",
                    sv_run::minutes(result.stopped_after.unwrap_or(sv_run::TEST_LIMIT))
                ),
                Some(result) if result.exit_code == 0 => {
                    println!("\nThe app's own tests passed.")
                }
                Some(result) => {
                    // The end of the output, where runners say which tests failed, and with any
                    // credential a runner printed cut short, as in the report.
                    let rules = SecretRules::shared().map_err(anyhow::Error::msg)?;
                    if let Some(t) =
                        sv_check::suite::failing_output(result.exit_code, &result.output, rules)
                    {
                        println!("\n{}", sv_report::test_output_intro(&t));
                        if !t.text.is_empty() {
                            println!("{}", t.text);
                        }
                    }
                }
            }
        }
    }
    Ok(exit::CLEAN)
}

/// Looks for credentials left in the code.
/// `sv check`, ending with its exit status (`exit`): 2 when a check could not run, 1 with
/// `--fail-on attention` and a finding at its severity, and 0 otherwise.
fn cmd_check(args: &[String]) -> Result<i32> {
    let (fail_on, rest) = exit::FailOn::take(args)?;
    // Read before anything else, so a baseline that cannot be read stops the run at once.
    let (baseline, rest) = baseline::Baseline::take(&rest)?;
    let baseline = baseline
        .as_deref()
        .map(baseline::Baseline::load)
        .transpose()?;
    let app_dir = rest
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    // stackvet.toml is not needed here, and is read when it is there: one the AI coding tool wrote
    // and `sv` cannot read stops the run, as it stops `sv report`. Until 7 October 2026 it was not
    // read at all, so a broken one finished with 0 at a terminal (gap analysis 5.1).
    let manifest = match sv_manifest::locate(&app_dir)? {
        Some(located) => Some(Manifest::load(&located.path)?),
        None => None,
    };
    // The same reading of the app `sv report` makes, and the same findings counted at the end
    // (`static_scan`; ADR-023, Later, 8 October 2026): what the manifest sets apart, what a person
    // set aside through `sv review`, one finding per line.
    let loaded = Loaded::load()?;
    let not_the_app = manifest
        .as_ref()
        .map(Manifest::set_apart)
        .unwrap_or_default();
    let static_scan = static_scan::StaticScan::read(&app_dir, &not_the_app, &loaded, &|_| {})?;
    let static_scan::StaticScan { secrets, code, .. } = &static_scan;
    let gaps = static_scan.file_gaps();

    println!(
        "Read {} file{} looking for credentials, against {} known formats plus the assignment rule.\n\
         Parsed {} of them against {} rules that read the code itself.",
        secrets.coverage.files_read,
        if secrets.coverage.files_read == 1 {
            ""
        } else {
            "s"
        },
        loaded.secret_rules.len(),
        code.files_parsed,
        loaded.ast_rules.len()
    );

    say_what_was_not_read(&static_scan);

    // What this run looked at, for a review entry that matches nothing to say whether its rule
    // looked: the five scanners, and nothing else runs here.
    let mut examined = vec![sv_report::Examined::ran("sbom.")];
    examined.extend(static_scan.examined());
    let seals = sv_check::seal::Checker::for_app(&app_dir);
    let reviews = manifest
        .as_ref()
        .map(|m| m.finding_review.as_slice())
        .unwrap_or_default();
    // The folders the owner left out, as `sv report` reads them (ADR-099).
    let left_out = manifest
        .as_ref()
        .map(|m| sv_cli::left_out::LeftOut::of(m, &seals))
        .unwrap_or_default();
    let used = &static_scan.scan_report.not_the_app;
    let settled = static_scan::settle(
        &app_dir,
        static_scan.findings(),
        &static_scan,
        &examined,
        &loaded,
        static_scan::Settling {
            reviews,
            seals: &seals,
            decided: &[],
            left_out: &left_out.counted_out(used),
        },
    );
    let mut findings = settled.findings;
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.location.file.cmp(&b.location.file))
            .then_with(|| a.location.line.cmp(&b.location.line))
    });

    // Exactly one of these speaks: the finding above when the list is short of something, this
    // when it is not. A document cannot be both an incomplete list and a good inventory.
    let passed = static_scan.passed();
    if !passed.is_empty() && gaps.read_nothing() {
        // A check that found nothing in no files is not one that found the app fine.
        println!(
            "\nNothing is listed as checked and fine: no file of the app was read, so the {} check{} \
             that found nothing had nothing to look in.",
            passed.len(),
            if passed.len() == 1 { "" } else { "s" }
        );
    } else if !passed.is_empty() {
        println!("\nChecked and fine:");
        for claim in &passed {
            println!("  {} — {}", claim.check_id, claim.scope);
        }
    }

    // What a person set aside, and what in [[finding-review]] does not count, said as the report
    // says it: nothing is dropped quietly (ADR-023).
    if !settled.set_aside.is_empty() {
        println!("\nIn stackvet.toml, through `sv review`:");
        for s in &settled.set_aside {
            let (what, listed) = if s.verdict == "false-alarm" {
                ("a false alarm", "not listed below")
            } else {
                ("an accepted risk", "still listed and counted below")
            };
            println!(
                "  {} in {}: {what}, by {} on {} ({listed}): {}",
                s.finding.rule_id, s.finding.location.file, s.by, s.on, s.why
            );
        }
    }
    if !settled.not_counted.is_empty() {
        println!("\nNot counted in `[[finding-review]]`, so each finding stands:");
        for why in &settled.not_counted {
            println!("  {why}");
        }
    }
    // The folders left out, said as the report says them: nothing is dropped quietly (ADR-099).
    let files: Vec<&str> = (static_scan.listing.app_files())
        .map(|f| f.relative.as_str())
        .collect();
    let left_out_lines = left_out.gaps(used, &files, &settled.left_out);
    if !left_out_lines.is_empty() {
        println!("\nLeft out of the checks, in stackvet.toml's `[[left-out]]`:");
        for gap in &left_out_lines {
            println!("  {}: {}", gap.what, gap.why);
        }
    }

    let (status, reasons) = match &baseline {
        None => gaps.status(fail_on, findings.iter().map(|f| f.severity)),
        Some(b) => {
            b.same_app(
                manifest
                    .as_ref()
                    .map(|m| m.app.name.as_str())
                    .filter(|n| !n.is_empty())
                    .unwrap_or("This app"),
            )?;
            let new = findings.iter().filter(|f| !b.holds(f)).count();
            println!(
                "\nCompared with the baseline in {}: {new} of {} finding(s) new since then. Every \
                 finding is listed below either way.",
                b.folder.display(),
                findings.len()
            );
            gaps.status_of(
                fail_on,
                findings.iter().filter(|f| !b.holds(f)).map(|f| f.severity),
                "new finding(s), not in the baseline,",
            )
        }
    };
    if findings.is_empty() {
        println!(
            "\nNo credentials found in what was read. That is not the same as none being there: these \n\
             rules know a list of well-known formats and one heuristic, and a credential in a shape \n\
             nobody listed would not be found."
        );
        exit::explain(status, &reasons)
            .iter()
            .for_each(|l| println!("{l}"));
        return Ok(status);
    }

    println!(
        "\n{} thing{} to look at:",
        findings.len(),
        if findings.len() == 1 { "" } else { "s" }
    );
    for f in &findings {
        // A finding about a file that is missing, such as no SECURITY.md, names the file it
        // would be, not a line of it.
        // A file name and a tool's title are the app's words or a tool's, and a line break in either
        // started a line that read as `sv`'s own (the review of 8 October 2026, item 6): each is
        // written on one line, its breaks shown as `\n`.
        let file = sv_report::one_line(&f.location.file);
        let place = if app_dir.join(&f.location.file).symlink_metadata().is_ok() {
            format!("{file}:{}", f.location.line)
        } else {
            format!("{file} (not there)")
        };
        println!(
            "\n  [{}] {}\n     {place}",
            f.severity.name(),
            sv_report::one_line(&f.title)
        );
        if let Some(secret) = &f.secret {
            println!("     found: {}", secret.as_str());
        }
        for note in sv_report::finding_notes(f) {
            println!("     {note}");
        }
        if baseline.as_ref().is_some_and(|b| b.holds(f)) {
            println!("     also in the baseline: it was there before");
        }
        if !f.impact.is_empty() {
            println!("     why it matters: {}", f.impact);
        }
        if !f.fix.is_empty() {
            println!("     what to do: {}", f.fix);
        }
        if !f.requirement_ids.is_empty() {
            println!("     evidence about: {}", f.requirement_ids.join(", "));
        }
    }
    exit::explain(status, &reasons)
        .iter()
        .for_each(|l| println!("{l}"));
    Ok(status)
}

/// What `sv check` could not read, said before what it found: a short list of findings under a long list of skipped
/// files is a different result from a short list of findings. Part of `cmd_check`, moved out of it on 22 October 2026
/// (backlog 0324), word for word.
fn say_what_was_not_read(static_scan: &static_scan::StaticScan) {
    let static_scan::StaticScan {
        listing,
        secrets,
        config,
        code,
        ..
    } = static_scan;
    // What was not read comes before what was found. A short list of findings under a long list of
    // skipped files is a different result from a short list of findings.
    if !secrets.coverage.skipped.is_empty() {
        println!(
            "\n{} file{} not read, so nothing is claimed about {}:",
            secrets.coverage.skipped.len(),
            if secrets.coverage.skipped.len() == 1 {
                " was"
            } else {
                "s were"
            },
            if secrets.coverage.skipped.len() == 1 {
                "it"
            } else {
                "them"
            }
        );
        for (file, why) in secrets.coverage.skipped.iter().take(10) {
            println!("  {} — {why}", sv_report::one_line(file));
        }
        if secrets.coverage.skipped.len() > 10 {
            println!("  … and {} more", secrets.coverage.skipped.len() - 10);
        }
    }
    // Named too, so nobody goes looking for them: these hold no text for a credential to be in.
    if !secrets.coverage.no_written_text.is_empty() {
        let n = secrets.coverage.no_written_text.len();
        println!(
            "\n{n} file{} not read, being {} that hold{} no text a person writes:",
            if n == 1 { " was" } else { "s were" },
            if n == 1 { "one" } else { "ones" },
            if n == 1 { "s" } else { "" }
        );
        for (file, what) in secrets.coverage.no_written_text.iter().take(10) {
            println!("  {} — {what}", sv_report::one_line(file));
        }
        if n > 10 {
            println!("  … and {} more", n - 10);
        }
    }

    if !listing.links.is_empty() {
        println!(
            "\n{} symbolic link{} not followed, so whatever {} point{} at was not read:",
            listing.links.len(),
            if listing.links.len() == 1 {
                " was"
            } else {
                "s were"
            },
            if listing.links.len() == 1 {
                "it"
            } else {
                "they"
            },
            if listing.links.len() == 1 { "s" } else { "" }
        );
        for link in listing.links.iter().take(10) {
            println!("  {}", sv_report::one_line(link));
        }
        if listing.links.len() > 10 {
            println!("  … and {} more", listing.links.len() - 10);
        }
    }
    if !listing.special.is_empty() {
        println!(
            "\n{} {} not an ordinary file (a named pipe, a socket, or a device), so nothing read {}:",
            listing.special.len(),
            if listing.special.len() == 1 {
                "entry is"
            } else {
                "entries are"
            },
            if listing.special.len() == 1 {
                "it"
            } else {
                "them"
            }
        );
        for name in listing.special.iter().take(10) {
            println!("  {}", sv_report::one_line(name));
        }
        if listing.special.len() > 10 {
            println!("  … and {} more", listing.special.len() - 10);
        }
    }
    if !listing.skipped.is_empty() {
        println!(
            "\nLeft out as installed or built code, so nothing read {}:",
            if listing.skipped.len() == 1 {
                "it"
            } else {
                "them"
            }
        );
        for (dir, why) in listing.skipped.iter().take(10) {
            println!("  {}/ ({why})", sv_report::one_line(dir));
        }
        if listing.skipped.len() > 10 {
            println!("  … and {} more", listing.skipped.len() - 10);
        }
    }
    if !listing.skipped_tracked.is_empty() {
        println!(
            "\nLeft out as installed or built code, though git tracks files in them, so nothing read those files:"
        );
        for (dir, n) in listing.skipped_tracked.iter().take(10) {
            println!(
                "  {}/ ({n} tracked file{})",
                sv_report::one_line(dir),
                if *n == 1 { "" } else { "s" }
            );
        }
        if listing.skipped_tracked.len() > 10 {
            println!("  … and {} more", listing.skipped_tracked.len() - 10);
        }
    }
    if !listing.refused_markers.is_empty() {
        println!(
            "\nMarked as a report of `sv`'s but holding other files, so read as the app's own code:"
        );
        for dir in listing.refused_markers.iter().take(10) {
            println!("  {}/", sv_report::one_line(dir));
        }
    }

    if !code.unread_files.is_empty() {
        println!(
            "\nNot read — {} in a language the rules read {} not opened, so no rule that reads that\n\
             language can say it found nothing wrong:",
            if code.unread_files.len() == 1 {
                "a file".to_owned()
            } else {
                format!("{} files", code.unread_files.len())
            },
            if code.unread_files.len() == 1 {
                "was"
            } else {
                "were"
            }
        );
        for (file, why) in code.unread_files.iter().take(10) {
            println!("  {} — {why}", sv_report::one_line(file));
        }
        if code.unread_files.len() > 10 {
            println!("  … and {} more", code.unread_files.len() - 10);
        }
    }
    if !code.broken_queries.is_empty() {
        println!(
            "\n{} code rule{} could not run, because its query would not compile (a fault in sv's \
             rule file, not in your app), so no rule claims a clean result:",
            code.broken_queries.len(),
            if code.broken_queries.len() == 1 {
                ""
            } else {
                "s"
            }
        );
        for b in &code.broken_queries {
            println!("  {} for {} — {}", b.rule_id, b.language, b.why);
        }
    }

    // What could not be checked comes before what was: these are the questions still open, and an
    // owner reading only the findings would think they had been answered.
    if !code.unread_languages.is_empty() {
        let mut names: Vec<&str> = code.unread_languages.iter().map(String::as_str).collect();
        names.sort_unstable();
        println!(
            "\nNot assessed — nothing here reads {}, so the rules that read code said nothing about\n\
             those files, and nothing they look for can be ruled out anywhere in this app.",
            names.join(", ")
        );
        if names.contains(&"html") {
            // `html` on this list means a page holding script, not any page at all. Saying so
            // matters, because the two have different remedies: one is a language `sv` cannot read,
            // the other is code that could be moved into a file it can.
            println!("  For html that means something in a page that could not be taken out of");
            println!("  it and read: a script with no end, or a `javascript:` link. A page whose");
            println!("  script is written normally is read like any other file.");
        }
        if !code.unread_templates.is_empty() {
            // ADR-054: a template that holds code keeps the rules from a clean result, so the owner is
            // told which files did it.
            println!(
                "  Templates with code in them, which `sv` does not read yet: {}.",
                shown_files(&code.unread_templates)
            );
        }
    }
    if !code.sql_files.is_empty() {
        println!(
            "\nNot read by the rules that read code: {} ({} SQL file{}). They hold nothing back: the\n\
             rules against queries built by hand look at how the app's code builds a query.",
            shown_files(&code.sql_files),
            code.sql_files.len(),
            if code.sql_files.len() == 1 { "" } else { "s" }
        );
    }

    if !code.unparsed_files.is_empty() {
        println!(
            "\nPartly read — the parser could not make sense of part of {}. Anything found in\n\
             {} still counts. A rule whose call is named anywhere in {} cannot say it found\n\
             nothing wrong; a rule whose call is not named there could not have found it there,\n\
             and still can.",
            if code.unparsed_files.len() == 1 {
                "this file".to_owned()
            } else {
                format!("these {} files", code.unparsed_files.len())
            },
            if code.unparsed_files.len() == 1 {
                "it"
            } else {
                "them"
            },
            if code.unparsed_files.len() == 1 {
                "it"
            } else {
                "them"
            }
        );
        for file in code.unparsed_files.iter().take(10) {
            println!("  {}", sv_report::one_line(file));
        }
        if code.unparsed_files.len() > 10 {
            println!("  … and {} more", code.unparsed_files.len() - 10);
        }
    }

    for line in untaught_lines(&code.untaught) {
        println!("{line}");
    }

    if !config.not_assessed.is_empty() {
        println!("\nNot assessed — these could not be checked here:");
        for (id, why) in &config.not_assessed {
            println!("  {id}\n     {why}");
        }
    }
}

/// Whether standard output goes straight into a file, as with `sv init > stackvet.toml`, rather
/// than to a terminal or a pipe.
fn stdout_is_a_file() -> bool {
    #[cfg(unix)]
    {
        use std::os::fd::AsFd;
        std::io::stdout()
            .as_fd()
            .try_clone_to_owned()
            .map(std::fs::File::from)
            .and_then(|f| f.metadata())
            .is_ok_and(|m| m.is_file())
    }
    // The same question, asked of Windows itself: until 9 October 2026 the answer there was always
    // no, so `sv init > stackvet.toml` wrote the instructions into the file too, and every later
    // command refused it (backlog 0120). Rust's `metadata().is_file()` will not do here, since on
    // Windows it counts anything that is not a folder or a link as a file, a pipe included, so an AI
    // coding tool reading through a pipe lost the instructions. `GetFileType` tells a file on disk
    // from a pipe or a console.
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetFileType(handle: *mut std::ffi::c_void) -> u32;
        }
        const FILE_TYPE_DISK: u32 = 1;
        // SAFETY: a plain system call that only reads the handle standard output already holds.
        unsafe { GetFileType(std::io::stdout().as_raw_handle()) == FILE_TYPE_DISK }
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

/// `sv doctor [PATH]`: is everything ready (`sv_cli::doctor`).
fn cmd_doctor(args: &[String]) -> Result<()> {
    let app_dir = args
        .first()
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    anyhow::ensure!(app_dir.is_dir(), "{} is not a folder", app_dir.display());
    let version = version_line();
    let backend = || sv_run::detect().map(|_| ());
    let asked = sv_cli::doctor::Asked {
        version: &version,
        data: sv_frameworks::data::dir(),
        in_container: sv_cli::connect::in_a_container(),
        backend: &backend,
        windows: cfg!(windows),
    };
    let lines = sv_cli::doctor::answers(&app_dir, &asked);
    print!("{}", sv_cli::doctor::text(&app_dir, &lines));
    Ok(())
}

/// `sv dashboard`: one page for several apps, from their reports (`sv_report::dashboard`; ADR-057).
///
/// It writes one file, only where it is told, and never over a file it did not make: not a link,
/// not a folder, not a page without its mark, and not inside one of the apps, where the next check
/// would read it as the app's own.
fn cmd_dashboard(args: &[String]) -> Result<()> {
    let mut folders = Vec::new();
    let mut out = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "--out" {
            out = rest.next().map(PathBuf::from);
        } else {
            folders.push(PathBuf::from(arg));
        }
    }
    if folders.is_empty() {
        folders = history::apps();
    }
    if folders.is_empty() {
        bail!(
            "`sv dashboard` needs the app folders to show, for example: sv dashboard ~/code/app-one ~/code/app-two --out ~/sv-dashboard.html (with history on, `sv history on`, it shows every app whose runs were kept)"
        );
    }
    let Some(out) = out else {
        bail!(
            "`sv dashboard` writes only where it is told: add --out FILE.html, for example --out ~/sv-dashboard.html"
        );
    };
    let mut apps = Vec::new();
    for folder in &folders {
        if !folder.is_dir() {
            bail!("{} is not a folder", folder.display());
        }
        let folder = sv_frameworks::paths::canonical(folder)
            .with_context(|| format!("finding the folder {}", folder.display()))?;
        let reports = sv_scan::ecosystems::default_report_dir_in(&folder);
        let summary = match sv_frameworks::plain::read_to_string(reports.join("report.json")) {
            Ok(text) => sv_report::dashboard::read(&text),
            Err(e) => Err(match sv_frameworks::plain::refusal(&e) {
                Some(why) => format!(
                    "the report.json in its {} folder was not read: {why}",
                    sv_scan::ecosystems::DEFAULT_REPORT_DIR
                ),
                None => format!(
                    "there is no report.json in its {} folder yet",
                    sv_scan::ecosystems::DEFAULT_REPORT_DIR
                ),
            }),
        };
        let report_html = reports.join("report.html");
        let (runs, unread_runs) = history::runs(&folder);
        apps.push(sv_report::dashboard::App {
            report_html: report_html.is_file().then_some(report_html),
            runs,
            unread_runs,
            folder,
            summary,
        });
    }

    // Where it writes: a file of its own, beside nothing of the apps'.
    let parent = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let parent = sv_frameworks::paths::canonical(&parent)
        .with_context(|| format!("finding the folder {} to write into", parent.display()))?;
    let name = out
        .file_name()
        .with_context(|| format!("{} names no file", out.display()))?;
    let target = parent.join(name);
    if let Some(app) = apps.iter().find(|a| target.starts_with(&a.folder)) {
        bail!(
            "{} is inside the app folder {}. Choose a place outside it, so the page is not read back as part of the app.",
            target.display(),
            app.folder.display()
        );
    }
    if let Ok(meta) = std::fs::symlink_metadata(&target) {
        if meta.file_type().is_symlink() {
            bail!(
                "{} is a link, and nothing is written through it",
                target.display()
            );
        }
        if meta.is_dir() {
            bail!(
                "{} is a folder; give a file name, such as sv-dashboard.html",
                target.display()
            );
        }
        let existing = sv_frameworks::plain::read(&target).unwrap_or_default();
        if !String::from_utf8_lossy(&existing).contains(sv_report::dashboard::MADE_BY) {
            bail!(
                "{} is already there and was not written by sv dashboard, so it is left as it is. Choose another name.",
                target.display()
            );
        }
    }
    let written = crate::bundle::utc_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    );
    let board = sv_cli::board_link::current();
    let health = match history::folder() {
        Some(folder) => sv_cli::crash_notes::read(&folder),
        None => sv_report::dashboard::Health::default(),
    };
    let page = sv_report::dashboard::page(
        &apps,
        &written[..written.len().min(10)],
        board.as_deref(),
        &health,
    );
    // Staged and moved into place by the one writer that follows no link (backlog 0314): the
    // folder may be one others can write to, and a link planted at the staging name is refused.
    write_without_following(&parent, &name.to_string_lossy(), page.as_bytes())?;

    let missing: Vec<&sv_report::dashboard::App> =
        apps.iter().filter(|a| a.summary.is_err()).collect();
    println!(
        "Wrote {} ({} app{}). Open it in a browser.",
        target.display(),
        apps.len(),
        if apps.len() == 1 { "" } else { "s" }
    );
    for app in missing {
        if let Err(why) = &app.summary {
            println!(
                "  {}: no report to show, because {why}. Run `sv report` on it first.",
                app.folder.display()
            );
        }
    }
    Ok(())
}

/// `sv sbom --crypto` (ADR-183): the list on standard output, and what it holds and lacks beside it, for a person.
fn print_crypto(
    bom: &sv_check::crypto_bom::CryptoBom,
    app: Option<&str>,
    made: &sv_check::list_file::Made,
) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&bom.to_cyclonedx(app, made))?
    );
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let named = bom.algorithms.len();
    eprintln!(
        "{named} algorithm{} named, {} of which a large quantum computer would break, by NIST's tables.",
        plural(named),
        bom.broken_by_quantum()
    );
    let (files, settings) = (bom.key_files.len(), bom.settings.len());
    eprintln!(
        "{files} file{} named as a key or a certificate, and {settings} setting{} named for a secret: by name only, with \
         no value read.",
        plural(files),
        plural(settings)
    );
    let missing = bom.missing();
    if !missing.is_empty() {
        eprintln!("Known to be missing from this list:");
        for line in &missing {
            eprintln!("  {line}");
        }
    }
    eprintln!(
        "It cannot be known to be the whole. StackVet never sees {}.",
        sv_check::crypto_bom::NEVER_SEEN
    );
    Ok(())
}

/// `sv sbom --models` (ADR-184): the list on the screen, and what is not in it beside it.
fn print_models(
    bom: &sv_check::ai_bom::ModelBom,
    app: Option<&str>,
    made: &sv_check::list_file::Made,
) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&bom.to_cyclonedx(app, made))?
    );
    let count = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    eprintln!(
        "{} named in the code, and {} listed by name, not loaded.",
        count(bom.named.len(), "model"),
        count(bom.files.len(), "model file")
    );
    let missing = bom.missing();
    if !missing.is_empty() {
        eprintln!("Known to be missing from this list:");
        for line in &missing {
            eprintln!("  {line}");
        }
    }
    eprintln!(
        "It cannot be known to be the whole. StackVet never sees {}.",
        sv_check::ai_bom::NEVER_SEEN
    );
    Ok(())
}

/// `sv sbom --services` (ADR-185): the list on the screen, and beside it what does not agree and what is not in it.
fn print_services(
    list: &sv_check::service_list::ServiceList,
    app: Option<&str>,
    made: &sv_check::list_file::Made,
) -> Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&list.to_cyclonedx(app, made))?
    );
    let n = list.used.len();
    eprintln!(
        "{n} outside service{} seen in the app's files, by host name alone.",
        if n == 1 { "" } else { "s" }
    );
    if let Some(not_declared) = list.not_declared().filter(|d| !d.is_empty()) {
        eprintln!(
            "Seen, and not named by `external-apis` in stackvet.toml: {}",
            not_declared.join(", ")
        );
    }
    let not_seen = list.not_seen();
    if !not_seen.is_empty() {
        eprintln!(
            "Named by `external-apis`, and not seen: {}",
            not_seen.join(", ")
        );
    }
    let mentioned = list.only_mentioned();
    if !mentioned.is_empty() {
        eprintln!(
            "In the app's text, with nothing that says what for, so not listed: {}",
            mentioned.join(", ")
        );
    }
    let missing = list.missing();
    if !missing.is_empty() {
        eprintln!("Known to be missing from this list:");
        for line in &missing {
            eprintln!("  {line}");
        }
    }
    eprintln!(
        "It cannot be known to be the whole. StackVet never sees {}.",
        sv_check::service_list::NEVER_SEEN
    );
    Ok(())
}

/// Writes the list of what the app ships.
///
/// The document goes to standard output and everything else to standard error, so
/// `sv sbom ./app > sbom.cdx.json` gives a clean file and still tells the person what it is worth.
fn cmd_sbom(args: &[String]) -> Result<()> {
    let app_dir = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    let listing = sv_scan::files::Listing::of(&app_dir);
    // What the app runs on, as `sv report` lists it (backlog 0402), from stackvet.toml when there is one. No digest:
    // the app is not started here.
    let manifest = sv_manifest::locate(&app_dir)
        .ok()
        .flatten()
        .and_then(|located| {
            let text = sv_frameworks::plain::read_to_string(&located.path).ok()?;
            sv_manifest::Manifest::parse(&text, &located.path).ok()
        });
    // What the app itself ships, as `sv report` writes it (ADR-140): test code's and the set-apart folders' lockfiles
    // left out, with the list as resolved, so one that would set apart all the app's code is not used (ADR-031).
    let set_apart = manifest
        .as_ref()
        .map(sv_manifest::Manifest::set_apart)
        .unwrap_or_default();
    let (folders, _, _) = sv_scan::not_the_app_in(&listing, &set_apart);
    let asked = |flag: &str| args.iter().any(|a| a == flag);
    let lists = ["--crypto", "--models", "--services"];
    if lists.iter().filter(|flag| asked(flag)).count() > 1 {
        bail!(
            "`--crypto`, `--models`, and `--services` each print a list of their own. Run `sv sbom` once for each."
        );
    }
    // Without this a list would say nobody gave what somebody did.
    let settings_unread = (manifest.is_none()
        && !matches!(sv_manifest::locate(&app_dir), Ok(None)))
    .then(|| {
        "everything stackvet.toml gives, as it could not be read: `sv check` says what is wrong with it".to_owned()
    });
    if asked("--services") {
        let mut list = sv_check::service_list::read(
            &listing,
            &folders,
            (manifest.as_ref()).and_then(|m| m.capabilities.external_apis.as_deref()),
            (manifest.as_ref()).map_or(&[][..], |m| m.outside_service.as_slice()),
        );
        list.also_missing.extend(settings_unread);
        let name = manifest.as_ref().map(|m| m.app.name.as_str());
        return print_services(&list, name, &sv_cli::dated_list::now(&app_dir)?);
    }
    if asked("--models") {
        let given = manifest.as_ref().map_or(&[][..], |m| m.model.as_slice());
        let mut bom = sv_check::ai_bom::read(&listing, &folders, given);
        bom.also_missing.extend(settings_unread);
        let name = manifest.as_ref().map(|m| m.app.name.as_str());
        return print_models(&bom, name, &sv_cli::dated_list::now(&app_dir)?);
    }
    if asked("--crypto") {
        let name = manifest.as_ref().map(|m| m.app.name.as_str());
        return print_crypto(
            &sv_check::crypto_bom::read(&listing, &folders),
            name,
            &sv_cli::dated_list::now(&app_dir)?,
        );
    }
    let sbom = sbom::build_app_in(&listing, &folders);
    let runs_on = sbom::runs_on(
        &listing,
        manifest
            .as_ref()
            .map(|m| m.app.name.as_str())
            .unwrap_or_default(),
        manifest.as_ref().and_then(|m| m.stack.run.image.as_deref()),
        None,
    );
    println!(
        "{}",
        sv_report::visible_json(&serde_json::to_string_pretty(&sbom::to_cyclonedx(
            &sbom,
            &runs_on,
            &sv_cli::dated_list::now(&app_dir)?
        ))?)
    );

    eprintln!(
        "{} package{} listed.",
        sbom.components.len(),
        if sbom.components.len() == 1 { "" } else { "s" }
    );
    if !sbom.left_out.is_empty() {
        eprintln!(
            "Left out, as a test's or a sample's own and not what the app installs: {}.",
            sv_report::one_line(&sbom.left_out.join(", "))
        );
    }
    // Said before the verdict on completeness, which it does not change: the list is a full
    // reading of one lockfile, and this says which one.
    for passed in &sbom.passed_over {
        eprintln!(
            "{}: {}. Remove the lockfile that is not in use.",
            sv_report::one_line(&passed.project),
            sv_report::one_line(&passed.explain())
        );
    }
    for disagreement in &sbom.disagreements {
        if disagreement.differs() {
            eprintln!(
                "{}: {}.",
                sv_report::one_line(&disagreement.project),
                sv_report::one_line(&disagreement.explain())
            );
        }
        if disagreement.comparison.not_all_compared() {
            eprintln!(
                "{}: {}.",
                sv_report::one_line(&disagreement.project),
                sv_report::one_line(&disagreement.explain_not_compared())
            );
        }
    }
    let disagreeing = sbom.disagreements.iter().any(sbom::Disagreement::differs);
    if sbom.is_complete() {
        if disagreeing {
            eprintln!(
                "Every ecosystem in use was read from a lockfile. It is what is installed only if \
                 the app is installed from the lockfile, not the manifest that disagrees with it."
            );
        } else if sbom.passed_over.is_empty() {
            eprintln!(
                "Every ecosystem in use was read from a lockfile, so this is what is installed."
            );
        } else {
            eprintln!(
                "Every ecosystem in use was read from a lockfile. It is what is installed only if \
                 the app is installed from the lockfile named as read above."
            );
        }
        return Ok(());
    }
    eprintln!("\nThis list is NOT complete, and the document says so too:");
    if sbom.declared_count() > 0 {
        eprintln!(
            "  {} package(s) carry the version that was asked for, not the version installed.",
            sbom.declared_count()
        );
    }
    for (_, why) in &sbom.unread {
        eprintln!("  {why}");
    }
    eprintln!(
        "\nAsked whether a compromised version of some library is in this app, nobody could answer\n\
         from this document. Commit a lockfile for every ecosystem in use, and install from it."
    );
    Ok(())
}

/// Matches the bill of materials against a local advisory database.
///
/// `sv` opens no network connection here, and none of its own anywhere but `sv probe`, which the owner
/// points at an address by name. Fetching the database is the owner's step, done
/// deliberately: the list of packages an app depends on is business-confidential, a fetch is a dependency
/// on somebody else's uptime, and `sv` has to work where there is no network at all.
/// Ends with its exit status: 0, 1 or 2 as `exit` says for audit; an error is 3, from `main`.
fn cmd_audit(args: &[String]) -> Result<i32> {
    let mut app_dir = PathBuf::from(".");
    let mut advisories_dir: Option<PathBuf> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--advisories" => {
                advisories_dir = Some(PathBuf::from(
                    rest.next().context("--advisories needs a folder")?,
                ));
            }
            "--out" => {
                out_dir = Some(PathBuf::from(rest.next().context("--out needs a folder")?));
            }
            other if other.starts_with("--") => bail!("unknown option: {other}"),
            other => app_dir = sv_check::adapters::clean_folder(Path::new(other)),
        }
    }
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    let chosen = sv_cli::advisory_folder::choose(&app_dir, advisories_dir);
    let unusable = matches!(chosen, sv_cli::advisory_folder::Chosen::Unusable(_));
    let (folder, why_none) = chosen
        .or_say("`sv audit` was given no advisory database (--advisories, or a default folder).");

    // What stackvet.toml says is not the app (examples, test fixtures) is compared too, listed apart,
    // and still counted, as every finding in those folders is (DESIGN, "Folders the manifest says are
    // not the app"): stackvet.toml is written by the AI coding tool, and a line in it that stopped a
    // vulnerability counting would hide one by naming the folder it is in.
    let manifest = match sv_manifest::locate(&app_dir)? {
        Some(located) => Some(Manifest::load(&located.path)?),
        None => None,
    };
    let folders = manifest
        .as_ref()
        .map(Manifest::set_apart)
        .unwrap_or_default();
    let listing = sv_scan::files::Listing::of(&app_dir);
    // A list that would set apart all the app's code is not used, as in every other command (ADR-031).
    let (folders, refused, _) = sv_scan::not_the_app_in(&listing, &folders);
    if let Some(why) = refused {
        println!("stackvet.toml's `[repository] not-the-app` is not used: {why}.\n");
    }
    let (ours, theirs) = listing.split(&folders);
    let sbom = sbom::build_in(&ours);
    let elsewhere = sbom::build_in(&theirs);

    // The comparison for a program to read (ADR-160), written before anything is printed, so every way the words
    // below end, no database included, leaves a file that says what they say. What is printed and the exit status are
    // the same with `--out` as without it.
    if let Some(out) = &out_dir {
        let written = sv_cli::audit_out::write(
            out,
            &app_dir,
            &listing,
            folder.as_ref(),
            &why_none,
            manifest
                .as_ref()
                .and_then(|m| m.policy.fix_within_days.as_ref()),
        )?;
        eprintln!("Wrote {}.", written.display());
    }

    // No database is not a clean result, and must never be printed as one.
    let Some(folder) = folder else {
        if unusable {
            println!("{why_none}\n");
        }
        let mut names: Vec<&str> = sbom
            .components
            .iter()
            .map(|c| c.ecosystem.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        println!(
            "Not assessed: nothing here knows which versions are known to be vulnerable.\n\n\
             `sv` does not fetch anything — the list of packages this app depends on is yours, and a\n\
             check that quietly phones out is one you did not agree to. Download the OSV export for\n\
             each ecosystem below, unpack it, and point at it:\n\n  \
             sv audit {} --advisories ./osv\n\n\
             {}\n\n\
             Ecosystems in this app: {}\n\n{}",
            app_dir.display(),
            sv_cli::advisory_folder::how_to_set(),
            if names.is_empty() {
                "none found".to_owned()
            } else {
                names.join(", ")
            },
            if names.is_empty() {
                String::new()
            } else {
                advisories::how_to_download(&names, "osv")
            }
        );
        return Ok(exit::NOT_ASSESSED);
    };

    let dir = folder.path.as_path();
    if folder.by_default {
        println!("Comparing with your default folder, {}.\n", dir.display());
    }
    let advisories::Database {
        records: database,
        unread,
    } = match advisories::read_database(dir) {
        Err(e) if folder.by_default => {
            println!(
                "Not assessed: the default folder of downloaded vulnerability data, {}, could not be read ({e}), so \
                 nothing was compared.",
                dir.display()
            );
            return Ok(exit::NOT_ASSESSED);
        }
        read => {
            read.with_context(|| format!("reading the advisory database at {}", dir.display()))?
        }
    };
    if database.is_empty() {
        println!(
            "Not assessed: {} holds no advisory records `sv` could read, so nothing was compared.\n\
             An empty database and a healthy app look identical from here, and only one of them is good news.",
            dir.display()
        );
        return Ok(exit::NOT_ASSESSED);
    }

    // The time frames are V15.1.1's document, as numbers. Without them every known vulnerability
    // counts against V15.2.1 whatever its age, which is what this said before they existed.
    let time_frames = manifest
        .as_ref()
        .and_then(|m| m.policy.fix_within_days.clone());
    let mut result = advisories::audit_against(
        &sbom,
        &database,
        time_frames.as_ref(),
        advisories::Day::today(),
    );
    // A file of the database that could not be read is a record nothing compared: the comparison did not
    // cover the database, so it makes no claim that nothing was missed (the deep review's improvement 4).
    if !unread.is_empty() {
        result.verified.clear();
    }
    // Nor does a default folder that has grown old, since nobody named it for this run (ADR-179).
    let old = if folder.by_default {
        advisories::grown_old(&sbom, &database, advisories::Day::today())
    } else {
        Vec::new()
    };
    if !old.is_empty() {
        result.verified.clear();
    }
    println!(
        "Compared {} package{} against {} advisory record{}.",
        result.components_checked,
        if result.components_checked == 1 {
            ""
        } else {
            "s"
        },
        result.advisories_read,
        if result.advisories_read == 1 { "" } else { "s" }
    );

    // Everything the comparison could not cover comes first.
    if !unread.is_empty() {
        println!(
            "\nNot assessed — {} file{} in the advisory database could not be read, so the records in \
             {} were not compared:",
            unread.len(),
            if unread.len() == 1 { "" } else { "s" },
            if unread.len() == 1 { "it" } else { "them" }
        );
        for (name, why) in unread.iter().take(8) {
            println!(
                "  {}: {}",
                sv_report::one_line(name),
                sv_report::one_line(why)
            );
        }
        if unread.len() > 8 {
            println!("  and {} more", unread.len() - 8);
        }
    }
    if !old.is_empty() {
        println!(
            "\nNot assessed — {}. What was published since is not in it: download it again and unpack it there.",
            sv_cli::assemble::old_said(&old)
        );
        for url in old
            .iter()
            .filter_map(|o| advisories::osv_download(&o.ecosystem))
        {
            println!("  {url}");
        }
    }
    if !result.uncovered.is_empty() {
        println!(
            "\nNot assessed — the database holds nothing about {}, so its packages were not checked.\n\
             That is not the same as their being clean.",
            result
                .uncovered
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if let Some(few) = result.few_records_said() {
        println!("\nNot assessed — {few}.");
    }
    if !result.uncomparable.is_empty() {
        println!(
            "\nNot assessed — {} package version(s) could not be compared with any range, so nothing is\n\
             claimed about them:",
            result.uncomparable.len()
        );
        for (name, version) in result.uncomparable.iter().take(8) {
            println!("  {name} {version}");
        }
    }
    if !sbom.is_complete() {
        println!(
            "\nAnd the list itself is incomplete, so this comparison covered less than the whole app.\n\
             `sv sbom` says what is missing."
        );
        // What was not read, said here as well: an owner told only that something is missing
        // has to run a second command to learn which file, and why.
        for (ecosystem, why) in &sbom.unread {
            println!("\nNot assessed — {ecosystem}: {why}.");
        }
    }
    for passed in &sbom.passed_over {
        println!(
            "\nNot assessed — {}: {}. Remove the lockfile that is not in use.",
            sv_report::one_line(&passed.project),
            sv_report::one_line(&passed.explain())
        );
    }
    for disagreement in sbom.disagreements.iter().filter(|d| d.differs()) {
        println!(
            "\nNot assessed — {}: {}.",
            sv_report::one_line(&disagreement.project),
            sv_report::one_line(&disagreement.explain())
        );
    }

    if result.findings.is_empty() {
        // Two different sentences, and which one is said depends on whether the comparison really
        // covered the app. "Nothing in what was compared" is true either way and is what a reader
        // skims past; the claim is only made when there is nothing left over to qualify it.
        match result.verified.first() {
            Some(claim) => println!(
                "\nNothing in what was compared matches a record in this database, and there was \
                 nothing it could not compare:\n  {} — {}",
                claim.check_id, claim.scope
            ),
            None => println!(
                "\nNothing in what was compared matches a record in this database. That is not a \
                 clean bill: the lines above say what this comparison could not reach."
            ),
        }
        let theirs = not_the_app_audit(
            &elsewhere,
            &database,
            &folders,
            time_frames.as_ref(),
            folder.by_default,
        );
        let whole = !result.verified.is_empty() && sbom.is_complete();
        return Ok(exit::worse(
            if whole {
                exit::CLEAN
            } else {
                exit::NOT_ASSESSED
            },
            theirs,
        ));
    }
    println!("\n{}:", advisories::how_many(&result.findings));

    // What is malicious before anything else: it is taken out now, whatever the time frames say. Late next, because that is what V15.2.1 asks about. Then the ones nothing could judge, which
    // count as late: not shown to be late is not shown to be on time. On time last — still known
    // vulnerabilities, each with the day it is due, and still what stops a clean result.
    use advisories::Due;
    let due = |f: &&sv_check::finding::Finding| result.due.get(&f.rule_id);
    let malicious: Vec<_> = result
        .findings
        .iter()
        .filter(|f| matches!(due(f), Some(Due::Malicious)))
        .collect();
    let late: Vec<_> = result
        .findings
        .iter()
        .filter(|f| matches!(due(f), Some(Due::Overdue { .. })))
        .collect();
    let unjudged: Vec<_> = result
        .findings
        .iter()
        .filter(|f| matches!(due(f), Some(Due::Unjudged(_)) | None))
        .collect();
    let on_time: Vec<_> = result
        .findings
        .iter()
        .filter(|f| matches!(due(f), Some(Due::Within { .. })))
        .collect();
    let print = |f: &sv_check::finding::Finding| {
        println!("\n  [{}] {}", f.severity.name(), f.title);
        if !f.description.is_empty() {
            println!("     {}", f.description);
        }
        println!("     what to do: {}", f.fix);
    };
    if !malicious.is_empty() {
        println!("\nMalicious, to be taken out now, whatever your time frames say (V15.2.1):");
        malicious.iter().for_each(|f| print(f));
    }
    if !late.is_empty() {
        println!("\nPast the time frame you set for fixing them (V15.2.1):");
        late.iter().for_each(|f| print(f));
    }
    if !unjudged.is_empty() {
        println!(
            "\nNot judged against a time frame, so each counts against V15.2.1 as though it were late:"
        );
        unjudged.iter().for_each(|f| print(f));
        if time_frames.is_none() {
            println!(
                "\n  To judge them, write your time frames in stackvet.toml:\n\n    \
                 [policy]\n    fix-within-days = {{ critical = 7, high = 30, medium = 90, low = 180 }}\n\n  \
                 with your own numbers — the ones in your security notes for V15.1.1."
            );
        }
    }
    if !on_time.is_empty() {
        println!(
            "\nInside the time frame you set — still to fix, and still why this is not a clean result:"
        );
        on_time.iter().for_each(|f| print(f));
    }
    not_the_app_audit(
        &elsewhere,
        &database,
        &folders,
        time_frames.as_ref(),
        folder.by_default,
    );
    Ok(exit::ATTENTION)
}

/// What `sv audit` found in folders stackvet.toml says are not the app, listed after the app's own,
/// one line per vulnerability, and counted all the same. Returns the status it adds.
fn not_the_app_audit(
    elsewhere: &sbom::Sbom,
    database: &[advisories::Advisory],
    folders: &[String],
    time_frames: Option<&sv_manifest::FixWithinDays>,
    by_default: bool,
) -> i32 {
    if folders.is_empty() || (elsewhere.components.is_empty() && elsewhere.is_complete()) {
        return 0;
    }
    let result =
        advisories::audit_against(elsewhere, database, time_frames, advisories::Day::today());
    let named = folders.join(", ");
    println!(
        "\nIn folders stackvet.toml says are not the app ({named}), listed apart and counted all the \
         same: naming a folder there changes where its findings are listed, never whether they count."
    );
    let mut status = 0;
    if !result.uncovered.is_empty() {
        println!(
            "  Not compared for {}, which this database holds nothing about.",
            result
                .uncovered
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        );
        status = exit::NOT_ASSESSED;
    }
    if let Some(few) = result.few_records_said() {
        println!("  Here {few}.");
        status = exit::NOT_ASSESSED;
    }
    if !result.uncomparable.is_empty() {
        println!(
            "  {} package version(s) could not be compared with any range.",
            result.uncomparable.len()
        );
        status = exit::NOT_ASSESSED;
    }
    if by_default {
        let old = advisories::grown_old(elsewhere, database, advisories::Day::today());
        if !old.is_empty() {
            println!(
                "  What was published since the data was downloaded is not in it: {}.",
                sv_cli::assemble::old_said(&old)
            );
            status = exit::NOT_ASSESSED;
        }
    }
    if !elsewhere.is_complete() {
        println!("  The list of packages there is incomplete; `sv sbom` says what is missing.");
        status = exit::NOT_ASSESSED;
    }
    if result.findings.is_empty() {
        // Only when nothing above qualifies it: "none matches" beside "not compared" reads as clean.
        if status != 0 {
            return status;
        }
        println!(
            "  {} package{} compared, and none matches a record in this database.",
            result.components_checked,
            if result.components_checked == 1 {
                ""
            } else {
                "s"
            }
        );
        return status;
    }
    println!("  {}:", advisories::how_many(&result.findings));
    for f in &result.findings {
        println!("  [{}] {}", f.severity.name(), f.title);
    }
    exit::ATTENTION
}

/// `sv bundle`: the app, its report and the record of what was checked, in one zip (see `bundle.rs`).
fn cmd_bundle(args: &[String]) -> Result<()> {
    let ReportArgs {
        app_dir,
        out,
        run_the_app,
        slow,
        run_tools,
        advisories_dir,
        address,
        ..
    } = parse_report_args(args, "a file name ending in .zip")?;
    if address.is_some() {
        bail!(
            "sv bundle packs an app of your own; to check a public project, give its address to sv report"
        );
    }
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    let app_abs = sv_frameworks::paths::canonical(&app_dir)
        .with_context(|| format!("opening {}", app_dir.display()))?;
    let name = app_abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app".to_owned());
    let folder = bundle::safe_name(&name);
    // Outside the app folder, beside it: a bundle written inside would be read back as the app.
    let zip_path = match out {
        Some(path) => path,
        None => app_abs
            .parent()
            .unwrap_or(&app_abs)
            .join(format!("{folder}-{}", sv_frameworks::names::BUNDLE_SUFFIX)),
    };
    // Resolved through whatever links lie on the way (on a Mac `/var` is a link to `/private/var`), so the same
    // folder written two ways is still recognized as the app's own.
    let zip_abs = bundle::resolve_for_writing(&if zip_path.is_absolute() {
        zip_path.clone()
    } else {
        std::env::current_dir()?.join(&zip_path)
    });
    if zip_abs.starts_with(&app_abs) {
        bail!(
            "{} is inside the app folder. Choose a place outside it, so the bundle is not read back as part of the app.",
            zip_path.display()
        );
    }

    let report = assemble_report(
        &app_abs,
        &ReportOptions::asked_of(
            "`sv bundle`",
            run_the_app,
            slow,
            run_tools,
            sv_cli::advisory_folder::choose(&app_abs, advisories_dir),
        ),
        &Loaded::load()?,
    )?;
    let command = format!("sv bundle {}", args.join(" "));
    let outcome = write_bundle(&app_abs, &zip_abs, &report, command.trim())?;
    println!("{}", outcome.summary());
    Ok(())
}

/// What `sv report` and `sv bundle` are asked for.
struct ReportArgs {
    app_dir: PathBuf,
    /// A public project's address in place of the folder (`sv report` only; backlog 0670, ADR-154).
    address: Option<String>,
    /// `--install`: with `--run`, a fetched project may have its packages downloaded (backlog 0670, part 3).
    install: bool,
    /// A folder for `sv report`, a file for `sv bundle`.
    out: Option<PathBuf>,
    /// Opt-in. Everything else these commands do reads files; this starts somebody's code. It runs
    /// behind the same fence `sv run` uses — no network beyond loopback, nothing published to this
    /// computer — and it is still their decision to make rather than a default.
    run_the_app: bool,
    /// With --run: wait out the session timeouts too.
    slow: bool,
    /// On unless --no-tools (ADR-111, the owner's decision of 13 October 2026): their findings are the ones the owner
    /// has found matter most. They are other people's programs, run with the guards ADR-032 records, and Semgrep
    /// fetches its rules from semgrep.dev as it runs; `--no-tools` is the run that starts none of them.
    run_tools: bool,
    /// With --tools, keep each tool's own report in `seen.json` (`sv report` only).
    keep_tool_output: bool,
    /// Leave out the progress and timing lines (`sv report` only; backlog 0247).
    quiet: bool,
    /// Read the hook record for this report (`sv report` only; backlog 0566, ADR-122): the person's consent, for this
    /// run alone, since the record is outside the app's folder.
    hook_record: bool,
    /// A folder the owner downloaded on purpose. `sv` never fetches advisories itself.
    advisories_dir: Option<PathBuf>,
    /// A CodeQL results file from the owner's own CI (`sv report` only; ADR-113).
    codeql_results: Option<PathBuf>,
}

fn parse_report_args(args: &[String], out_wants: &str) -> Result<ReportArgs> {
    let mut parsed = ReportArgs {
        app_dir: PathBuf::from("."),
        address: None,
        install: false,
        out: None,
        run_the_app: false,
        slow: false,
        run_tools: tools_by_default(),
        keep_tool_output: false,
        quiet: false,
        hook_record: false,
        advisories_dir: None,
        codeql_results: None,
    };
    let mut no_tools = false;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--out" => {
                parsed.out = Some(PathBuf::from(
                    rest.next()
                        .with_context(|| format!("--out needs {out_wants}"))?,
                ));
            }
            "--run" => parsed.run_the_app = true,
            "--install" => parsed.install = true,
            "--slow" => parsed.slow = true,
            // Still accepted, and the default since ADR-111: scripts and prompts that pass it keep working.
            "--tools" => parsed.run_tools = true,
            "--no-tools" => no_tools = true,
            "--keep-tool-output" => parsed.keep_tool_output = true,
            "--quiet" => parsed.quiet = true,
            "--hook-record" => parsed.hook_record = true,
            "--advisories" => {
                parsed.advisories_dir = Some(PathBuf::from(
                    rest.next().context("--advisories needs a folder")?,
                ));
            }
            "--codeql-results" => {
                parsed.codeql_results = Some(PathBuf::from(
                    rest.next()
                        .context("--codeql-results needs the CodeQL results file from your CI")?,
                ));
            }
            other if other.starts_with('-') => bail!("unknown option: {other}"),
            other if sv_cli::fetch::looks_like_address(other) => {
                parsed.address = Some(other.to_owned());
            }
            other => parsed.app_dir = sv_check::adapters::clean_folder(Path::new(other)),
        }
    }
    if no_tools {
        if args.iter().any(|a| a == "--tools") {
            bail!("--tools and --no-tools say opposite things: give one of them");
        }
        parsed.run_tools = false;
    }
    Ok(parsed)
}

/// Whether the outside tools run when neither --tools nor --no-tools is given: yes (ADR-111). Only in a debug build,
/// `SV_NO_TOOLS_FOR_TEST` turns them off, which `.cargo/config.toml` sets for every test, so a test runs the same on a
/// computer with Semgrep installed as on CI without it, and never reaches semgrep.dev; the tests of the default take
/// it away. A released `sv` has no such switch.
fn tools_by_default() -> bool {
    #[cfg(debug_assertions)]
    let on = std::env::var_os("SV_NO_TOOLS_FOR_TEST").is_none();
    #[cfg(not(debug_assertions))]
    let on = true;
    on
}

/// `sv report`, ending with its exit status (`exit`, and DESIGN, "Exit codes for CI").
/// The terminal's count of what applies: the total, then a line per status under it, adding up to
/// it. The four that rest on somebody's word are listed only when there are any, and each says
/// whose word it is.
fn summary_counts(c: &sv_report::Counts) -> String {
    use sv_report::Status;
    let mut out = format!("{} requirements apply:", c.applicable);
    for (status, n) in c.by_status() {
        let words = match status {
            Status::NeedsAttention => {
                if n == 1 {
                    "needs attention"
                } else {
                    "need attention"
                }
            }
            Status::Checked => {
                if n == 1 {
                    "was checked by an automated check"
                } else {
                    "were checked by an automated check"
                }
            }
            Status::CheckedInPart => {
                if n == 1 {
                    "was checked in part: an automated check tried some of what it asks"
                } else {
                    "were checked in part: an automated check tried some of what each asks"
                }
            }
            Status::AppTested => {
                if n == 1 {
                    "was tested only by your app's own tests: your AI coding tool's, not sv's"
                } else {
                    "were tested only by your app's own tests: your AI coding tool's, not sv's"
                }
            }
            Status::Documented => "you answered in security-notes.md: your word, not a check",
            Status::ByHand => "you checked by hand: your word, not an automated check",
            Status::Attested => {
                "you answered yes about how the app is built: your word, not a check"
            }
            Status::Stated => "your AI coding tool answered yes: the tool's word, not a check",
            Status::NotVerified => {
                if n == 1 {
                    "was not verified by anything"
                } else {
                    "were not verified by anything"
                }
            }
        };
        let always = matches!(
            status,
            Status::NeedsAttention | Status::Checked | Status::NotVerified
        );
        if n > 0 || always {
            out.push_str(&format!("\n  {n} {words}"));
        }
    }
    out
}

/// `sv report`, and, when history is on, a record of a run that failed or was stopped with Ctrl-C
/// before it wrote its report, so the dashboard does not show the last report as current (ADR-083,
/// part 2). A command line that names no app folder is not a run, and leaves no record.
fn cmd_report(args: &[String]) -> Result<i32> {
    let started = std::time::SystemTime::now();
    let mut app_seen = None;
    let result = report_command(args, started, &mut app_seen);
    if let (Err(_), Some(app)) = (&result, &app_seen) {
        keep_unfinished(
            app,
            started,
            sv_report::dashboard::Outcome::Failed,
            exit::FAILED,
        );
    }
    result
}

/// Keeps the record of a run that did not finish, when history is on; a failure to keep it is said,
/// never in place of what stopped the run.
fn keep_unfinished(
    app: &Path,
    started: std::time::SystemTime,
    outcome: sv_report::dashboard::Outcome,
    code: i32,
) {
    let mut run = sv_report::dashboard::Run::unfinished(
        &report_lock::run_record(started, b""),
        sv_report::MadeBy {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: env!("SV_GIT_COMMIT").to_owned(),
            uncommitted_changes: option_env!("SV_GIT_DIRTY").is_some(),
        }
        .describe(),
        outcome,
        code,
    );
    // The data files that did not load in this run, by name (backlog 0227, ADR-086).
    run.data_files_not_loaded = Some(sv_frameworks::data::take_not_loaded());
    if let Err(e) = history::keep(app, &run) {
        eprintln!("History is on, and this run's record could not be kept: {e:#}");
    }
}

/// Fetches the public project at `address` into a folder of its own under the current one, and says where and which
/// commit (backlog 0670, ADR-154). Started afterwards only with `--run`, after every check that reads its code, and only
/// as `fetch::why_not_start` allows (part 3).
fn fetch_project(address: &str) -> Result<PathBuf> {
    let address = sv_cli::fetch::read_address(address)?;
    eprintln!(
        "Fetching {}: one download of its code from {}, as an archive; nothing in it runs while it is unpacked and read.",
        address.shown(),
        address.host.name()
    );
    let base = std::env::current_dir().context("finding the current folder")?;
    let fetched = sv_cli::fetch::fetch(&address, &base, &mut sv_cli::fetch::Curl)
        .with_context(|| format!("fetching {}", address.shown()))?;
    let commit = fetched
        .unpacked
        .commit
        .as_deref()
        .unwrap_or("not said by the archive");
    eprintln!(
        "Fetched {} files into {} (commit {commit}). The folder stays for you to read or delete.",
        fetched.unpacked.files,
        fetched.folder.display()
    );
    if fetched.manifest_written {
        eprintln!(
            "It carried no stackvet.toml, so sv wrote one with nothing answered: what only its author could say is \
             left open."
        );
    }
    if !fetched.unpacked.left_out.is_empty() {
        eprintln!(
            "Left out, and not checked ({}):",
            fetched.unpacked.left_out.len()
        );
        for why in &fetched.unpacked.left_out {
            eprintln!("  {why}");
        }
    }
    Ok(fetched.folder)
}

fn report_command(
    args: &[String],
    started: std::time::SystemTime,
    app_seen: &mut Option<PathBuf>,
) -> Result<i32> {
    let (fail_on, args) = exit::FailOn::take(args)?;
    // Read before the run, and before this run's report is written: the baseline may be the very
    // folder it is written into.
    let (baseline, args) = baseline::Baseline::take(&args)?;
    let baseline = baseline
        .as_deref()
        .map(baseline::Baseline::load)
        .transpose()?;
    // Written from this run's report once it is sealed, in the same run: the key that seals it may not outlive the run
    // (in the GitHub Action it is thrown away with the container), and a later `sv export` could not show the report
    // is sv's (ADR-156).
    let (oscal_file, args) = sv_cli::oscal::take(&args)?;
    let args = &args[..];
    let ReportArgs {
        mut app_dir,
        address,
        install,
        out,
        run_the_app,
        slow,
        run_tools,
        keep_tool_output,
        quiet,
        hook_record,
        advisories_dir,
        codeql_results,
    } = parse_report_args(args, "a directory")?;
    if install && !run_the_app {
        bail!(
            "--install allows a fetched project's packages to be downloaded before it is started, so it goes with --run"
        );
    }
    if let Some(address) = address {
        app_dir = fetch_project(&address)?;
    }
    if install {
        if sv_cli::fetch::record_for(&app_dir).is_none() {
            bail!(
                "--install is for a project fetched from its address; an app of your own says install = true in its \
                 stackvet.toml"
            );
        }
        sv_cli::fetch::INSTALL_ALLOWED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if keep_tool_output && !run_tools {
        bail!("--keep-tool-output keeps what the tools wrote, so it cannot go with --no-tools");
    }
    sv_cli::assemble::QUIET.store(quiet, std::sync::atomic::Ordering::Relaxed);
    *app_seen = Some(app_dir.clone());
    {
        let app = app_dir.clone();
        exit::on_interrupt(Box::new(move || {
            keep_unfinished(
                &app,
                started,
                sv_report::dashboard::Outcome::Stopped,
                exit::INTERRUPTED,
            )
        }));
    }
    let advisories = sv_cli::advisory_folder::choose(&app_dir, advisories_dir.clone());
    // A default is asked for as much as a folder named for the run is: one that cannot be used is a check that did not run.
    let advisories_given = advisories != sv_cli::advisory_folder::Chosen::None;
    // Loaded before the report and kept after it, so the exit status is decided from the same
    // reading of `adapters.json` the report was made from.
    let loaded = Loaded::load()?;
    let out_dir = out.unwrap_or_else(|| sv_scan::ecosystems::default_report_dir_in(&app_dir));
    // Taken before the run, and held until its report is written, so a second run at the same time
    // is refused at once rather than replacing this one's report when it finishes (BACKLOG, "What the
    // owner hit building family-hub", item 2).
    let command = std::iter::once("sv report")
        .chain(args.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" ");
    let elsewhere = "give this run a folder of its own with --out";
    if let Some(file) = &oscal_file {
        sv_cli::oscal::refuse_inside(&out_dir, file)?;
    }
    // Said before the run, not instead of it: a report without the running-app checks over one that had them
    // (backlog 0578).
    if let Some(warning) = sv_cli::report_again::losing_the_run(&out_dir, run_the_app) {
        eprintln!("{warning}\n");
    }
    // What this report is written with, for `sv review` to write it again the same way (backlog 0578).
    let options = sv_cli::report_again::options_of(
        run_the_app,
        slow,
        run_tools,
        keep_tool_output,
        advisories_dir.as_deref(),
        codeql_results.as_deref(),
    );
    // Read before this report replaces it: where the last report's hook record ended (backlog 0566).
    let earlier_tip = hook_record
        .then(|| sv_cli::hook_record::earlier_tip(&out_dir))
        .flatten();
    let report_folder::ReportFolder {
        report, written, ..
    } = report_folder::write_report_folder(
        &app_dir,
        &out_dir,
        &command,
        elsewhere,
        false,
        || {
            // Each stage as it starts, on stderr, so a long run is seen to be moving and the
            // report on stdout is left alone (backlog 226, part 2, item 15).
            let started = std::cell::Cell::new(None);
            let mut report = assemble_report_saying(
                &app_dir,
                &ReportOptions {
                    keep_tool_output,
                    codeql_results: codeql_results.clone(),
                    ..ReportOptions::asked_of(
                        "`sv report`",
                        run_the_app,
                        slow,
                        run_tools,
                        advisories,
                    )
                },
                &loaded,
                &|n, name| {
                    // The stage before this one has ended: its time, when it was slow (backlog 0247).
                    sv_cli::assemble::stage_finished(
                        started.replace(Some((n, std::time::Instant::now()))),
                    );
                    if !sv_cli::assemble::quiet() {
                        eprintln!("{}", sv_cli::assemble::stage_line(n, name));
                    }
                },
            )?;
            sv_cli::assemble::stage_finished(started.take());
            if let Some(record) = report.run_record.as_mut() {
                record.options = Some(options.clone());
            }
            if hook_record {
                report.hook_record = Some(sv_cli::hook_record::read_for(
                    &app_dir,
                    earlier_tip.as_ref(),
                ));
            }
            if let Some(b) = &baseline {
                b.same_app(&report.app_name)?;
                report.baseline = Some(b.note(&report.findings));
            }
            Ok(report)
        },
        &mut |note| eprintln!("{note}\n"),
    )?;
    let written = written.names();

    // The slowest parts, as every report page names them, said in the terminal too (backlog 0247).
    if let Some(line) = sv_report::slowest_line(&report).filter(|_| !sv_cli::assemble::quiet()) {
        eprintln!("{line}");
    }
    let c = &report.counts;
    println!("Wrote {} files to {}:", written.len(), out_dir.display());
    for name in &written {
        println!("  {}", sv_report::one_line(name));
    }
    // A pipeline that asked for the OSCAL file and did not get it has failed, whatever the report holds: the report is
    // written either way, and the exit status says the file is missing.
    let oscal_failed = oscal_file.as_deref().is_some_and(|file| {
        let written = sv_cli::oscal::refuse_inside(&out_dir, file)
            .and_then(|()| sv_cli::oscal::export(&out_dir, Some(&app_dir)))
            .and_then(|document| {
                std::fs::write(file, document)
                    .with_context(|| format!("writing {}", file.display()))
            });
        match written {
            Ok(()) => {
                println!("Wrote the OSCAL assessment results to {}.", file.display());
                false
            }
            Err(e) => {
                eprintln!("The OSCAL assessment results were not written: {e:#}");
                true
            }
        }
    });
    // Where to start (backlog 0590, the owner's answer): the front page, then what to fix when there is any.
    println!("Open first: {}", out_dir.join("report.html").display());
    let (app, _) = sv_report::app_then_tests(&report);
    if !sv_report::fix_then_notes(app).0.is_empty() {
        println!(
            "Then: {}",
            out_dir.join(sv_report::pages::FIX_NOW.file).display()
        );
    }
    let kept = report.seen.as_ref().map_or(0, |s| s.tool_output.len());
    if keep_tool_output {
        println!(
            "Each outside tool's own report is kept in {} ({kept} of them), with the credentials \
             sv recognized cut out. It quotes the app's code, so share it as you would the code.",
            sv_report::seen::FILE
        );
    }
    // First, because the counts below mean something different depending on it.
    if let Some(status) = &report.run_status {
        println!("\n{}", status.line());
    }
    // A line per status, so the numbers add up to what applies (deep review R5): it used to give
    // three of the seven in its first sentence and the rest as "a further", as if on top.
    println!("\n{}\n", summary_counts(c));
    if c.ai_process > 0 {
        println!(
            "A further {} about how the app is built with an AI coding tool (OWASP AISVS Appendix \
             C) are counted apart; the reports list them in a section of their own.",
            c.ai_process
        );
    }
    if c.app_tested > 0 {
        println!(
            "The {} tested only by your app's own tests {} tested, not checked: your AI coding tool \
             wrote those tests, and nothing here reads whether each asks what its requirement \
             asks. They settle no threat, and stay on the list before going live.",
            c.app_tested,
            if c.app_tested == 1 { "is" } else { "are" }
        );
    }
    if c.documented > 0 {
        println!(
            "The {} you answered in security-notes.md {} documented, not checked: nothing here \
             reads whether the answer is right, or whether the app does what it says.",
            c.documented,
            if c.documented == 1 { "is" } else { "are" }
        );
    }
    if c.by_hand > 0 {
        println!(
            "The {} you checked by hand, or confirmed after your AI coding tool did, and recorded \
             in stackvet.toml with what you saw {} your word, which nothing here repeated.",
            c.by_hand,
            if c.by_hand == 1 { "is" } else { "are" }
        );
    }
    if c.attested > 0 {
        println!(
            "The {} you answered yes to in the `[design]` section of stackvet.toml, or confirmed \
             after your AI coding tool did, {} your word about how the app is built, which is the \
             weakest thing this report says: each one is still listed as a test to write.",
            c.attested,
            if c.attested == 1 { "is" } else { "are" }
        );
    }
    if c.stated > 0 {
        println!(
            "The {} your AI coding tool answered yes to or checked by hand in stackvet.toml, or \
             wrote in security-notes.md, or that do not say who answered, {} the word of the tool \
             that wrote the code, weaker still than yours: each one is still listed as a test to \
             write.",
            c.stated,
            if c.stated == 1 { "is" } else { "are" }
        );
    }
    if !report.out_of_scope.is_empty() {
        println!(
            "{} finding{} name a requirement this app is not being assessed against; the reports \
             list them.",
            report.out_of_scope.len(),
            if report.out_of_scope.len() == 1 {
                ""
            } else {
                "s"
            }
        );
    }
    if c.not_assessed > 0 {
        println!(
            "{} more could not be placed at all: nobody has answered the question that decides \
             whether they apply.",
            c.not_assessed
        );
    }
    if !report.tests_to_write.is_empty() {
        let level_one = report
            .tests_to_write
            .iter()
            .filter(|t| t.level == 1)
            .count();
        println!(
            "{} have no evidence and no test naming them ({level_one} at level 1): compliance.md \
             lists the level 1 ones under \"Tests worth writing first\", and report.json all of them.",
            report.tests_to_write.len()
        );
    }
    if !report.threats.is_empty() {
        println!(
            "{} compliance.md lists them under \"Threats\".",
            sv_report::threats::count_line(&report.threats)
        );
    }
    if let Some(line) = sv_report::lapses::one_line(&report) {
        println!("{line}");
    }
    let gaps = report_gaps(&report, &loaded.adapters, run_tools, advisories_given);
    let (status, reasons) = match &report.baseline {
        None => gaps.status(fail_on, report.findings.iter().map(|f| f.severity)),
        Some(_) => {
            if let Some(line) = sv_report::baseline_line(&report) {
                println!("{line}");
            }
            gaps.status_of(
                fail_on,
                report
                    .findings
                    .iter()
                    .filter(|f| !report.in_baseline(f))
                    .map(|f| f.severity),
                "new finding(s), not in the baseline,",
            )
        }
    };
    // What was asked for and did not all run is said here whatever the exit status: by default it
    // does not change the status (ADR-029), and a run that ends quietly reads as one where it ran.
    let unsaid: Vec<&String> = gaps
        .partly
        .iter()
        .filter(|g| !reasons.iter().any(|r| r.starts_with(g.as_str())))
        .collect();
    if !unsaid.is_empty() {
        // Not "asked for": the outside tools run without being asked since ADR-111.
        println!("\nNot everything this run tried could run (the reports say the same):");
        for gap in unsaid {
            println!("  {}", sv_report::one_line(gap));
        }
    }
    println!(
        "\nOpen report.html to read it. Nothing in there says a requirement passed, because \
         nothing here can establish that."
    );
    // History, when the person keeps it (ADR-057): after the report is written, never instead of it,
    // with what the run ends with (ADR-083, part 2).
    let kept = sv_report::dashboard::Run::of(&report).map(|mut run| {
        run.exit_code = Some(status);
        run.data_files_not_loaded = Some(sv_frameworks::data::take_not_loaded());
        history::keep(&app_dir, &run)
    });
    match kept {
        Some(Ok(Some(_))) => println!(
            "Kept a record of this run in your history (`sv history off` stops it; `sv dashboard` shows it)."
        ),
        Some(Err(e)) => eprintln!("History is on, and this run could not be kept: {e:#}"),
        _ => {}
    }
    exit::explain(status, &reasons)
        .iter()
        .for_each(|l| println!("{l}"));
    if oscal_failed {
        return Ok(exit::FAILED);
    }
    Ok(status)
}

/// What a report could not do, for its exit status. Beyond the files the checks could not read:
/// with `--run`, an app that could not be started, which always counts, because every check of the
/// running app was asked for and none ran; with `--tools`, a tool that did not run or ran only in
/// part, and with `--advisories`, a comparison that did not cover the whole app (`sv audit`'s 2),
/// which count only with `--fail-on not-assessed`, being partial rather than absent.
fn report_gaps(
    report: &sv_report::Report,
    adapters: &std::result::Result<sv_check::adapters::Adapters, String>,
    run_tools: bool,
    advisories: bool,
) -> exit::Gaps {
    let mut gaps = exit::Gaps {
        could_not_run: report.could_not_run.clone(),
        partly: report.partly_read.clone(),
    };
    if let Some(sv_report::RunStatus::CouldNotStart { why }) = &report.run_status {
        gaps.could_not_run.push(format!(
            "--run was given and the app could not be started: {why}"
        ));
    }
    // With `--tools` the report was made only if these were read, so they are here.
    let tools: Vec<String> = if run_tools {
        adapters
            .as_ref()
            .map(|a| a.all().iter().map(|t| format!("{}.", t.id)).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    for examined in &report.examined {
        let asked =
            (advisories && examined.rules == "advisory.") || tools.contains(&examined.rules);
        let short = matches!(
            examined.state,
            sv_report::ExaminedState::Partly | sv_report::ExaminedState::NotRun
        );
        if asked && short {
            gaps.partly.push(format!(
                "{} {}: {}",
                examined.rules.trim_end_matches('.'),
                if examined.state == sv_report::ExaminedState::NotRun {
                    "did not run"
                } else {
                    "covered only part of the app"
                },
                examined.why.as_deref().unwrap_or("no reason was recorded")
            ));
        }
    }
    gaps
}

/// The terminal's account of rules that met a language they were not taught.
fn untaught_lines(untaught: &[sv_check::ast::Untaught]) -> Vec<String> {
    if untaught.is_empty() {
        return Vec::new();
    }
    let mut lines = vec![
        "\nNot looked for — these rules read other languages in this app, but have not been\n\
         taught the ones named, so they claim nothing for it:"
            .to_owned(),
    ];
    for u in untaught {
        lines.push(format!(
            "  {} ({}) — not in {}",
            u.title,
            u.rule_id,
            u.languages.join(", ")
        ));
    }
    lines
}

#[cfg(test)]
mod main_tests;

#[cfg(test)]
mod main_dependency_gap_tests;

#[cfg(test)]
mod main_rate_limited_gap_tests;

#[cfg(all(test, unix))]
mod main_writing_through_links_tests;

#[cfg(test)]
mod main_report_folder_tests;

#[cfg(test)]
mod main_bundle_backstop_tests;

#[cfg(test)]
mod adapters_once_tests;

#[cfg(all(test, unix))]
mod dashboard_link_tests;
