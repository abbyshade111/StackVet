//! `cv`, ConfigVet's command (ADR-157; backlogs 0687 and 0693). One command, `cv check <folder>`, which reads the
//! folder's deployment files, prints what each rule settled, runs the outside tools over the same files (hadolint,
//! Checkov, Trivy, and kube-linter, `tools`), and writes `report.json`. Neither it nor the tools as it runs them open a network
//! connection. `cv mcp` (`mcp`; ADR-166) offers the same rules to an AI coding tool: it reads files, writes nothing,
//! and runs no outside tool.
//!
//! Exit codes follow `sv`'s (ADR-029): 0 when the run finished; 1 only with `--fail-on attention` and a finding; 2 when
//! a deployment file could not be read or the folder holds none (always), or with `--fail-on not-assessed` and anything
//! not assessed, a setting read past included; 3 when `cv` itself failed and there is no result. 1 outranks 2.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::dbg_macro,
        clippy::todo,
        clippy::unimplemented
    )
)]
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

// `println!`, `eprintln!`, and `print!` for this program, in place of the standard ones: a file name can hold characters
// that move a terminal's cursor or rewrite what it shows, so every control character is written out, as `sv` and `av` do.
macro_rules! println {
    () => { ::std::println!() };
    ($($arg:tt)*) => { ::std::println!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}
macro_rules! eprintln {
    ($($arg:tt)*) => { ::std::eprintln!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}
macro_rules! print {
    ($($arg:tt)*) => { ::std::print!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}

mod live;
mod mcp;
mod pages;
mod read_lists;
mod requirements;
mod seal;
mod set_aside;
mod since;
mod tools;

use cv_rules::outcome::Outcome;
use cv_rules::{Checked, check_declared, defaults::Table};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use sv_core::Finding;
use sv_core::exit::{ATTENTION, CLEAN, FAILED, FailOn, NOT_ASSESSED};
use sv_core::options::Takes;

const USAGE: &str = "\
cv: ConfigVet reviews the files that say how an app is deployed.

Usage:
  cv check <folder> [--out <folder>] [--fail-on attention|not-assessed|any] [--no-tools]
  cv live github <owner>/<repo> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]
  cv live cloudflare <zone> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]
  cv verify <report folder>
  cv export --oscal <report folder> [--out <file>]
  cv mcp [--root <folder>]
  cv --version

cv check reads the folder's Dockerfiles, compose files, Kubernetes manifests (a Helm chart's templates and what a
Kustomize overlay patches only in part: give it what helm template or kubectl kustomize writes), AWS CloudFormation templates (their Amazon ECS containers), systemd services (.service files and their drop-ins), Terraform plans (as JSON) and Terraform's own .tf files (what is
written out in them; a plan also holds what variables and modules come to), nginx
configuration, Caddyfiles, Traefik's settings (its files, a container's flags, labels), and vercel.json, netlify.toml, fly.toml, and render.yaml, with the app's package.json and its Django, Flask, Rails, Laravel, and Next.js settings, and says for each setting whether it is set safely, set unsafely, missing with
a safe or an unsafe default, or not assessed. It then runs hadolint, Checkov, Trivy, and kube-linter over the same files, where
they are installed, unless --no-tools is given; a tool that is not installed is said so, never counted as a pass. It
writes report.json, report.sarif (the findings, for editors, CI, and GitHub's Security tab), and four pages to read
(report.html, security.md, fix-now.md, and not-examined.md) into --out, by default <folder>/cv-report, seals the folder as sv seals its reports, and opens no network connection. cv verify <report folder>
says whether cv on this computer wrote that report and nothing has changed it since. cv export --oscal writes a sealed
report of cv check as OSCAL assessment results, as sv export --oscal does.

cv live github and cv live cloudflare, only when asked for by name, read one GitHub repository's settings with the
token in GH_TOKEN, or one Cloudflare zone's with the token in CLOUDFLARE_API_TOKEN: every request a GET to
api.github.com or api.cloudflare.com, each listed in its report. See `cv live --help`.

cv mcp offers cv check's own rules to an AI coding tool, over the Model Context Protocol: it reads the files in a
folder inside --root, writes nothing, runs no other tool, and cannot run cv live. See `cv mcp --help`.";

/// Each subcommand's own usage, printed for `--help` or `-h` after it (backlog 0822).
const CHECK_USAGE: &str = "\
Usage:
  cv check <folder> [--out <folder>] [--fail-on attention|not-assessed|any] [--no-tools]

Reads the folder's deployment files and says for each setting whether it is set safely, set unsafely, missing with a
safe or an unsafe default, or not assessed. Writes its report into --out, by default <folder>/cv-report, and seals it.
  --out <folder>     where the report goes
  --fail-on attention     exit 1 when anything needs attention; attention:high for high and critical alone
  --fail-on not-assessed  exit 2 when any setting, file, or tool was not assessed
  --fail-on any           both, as attention,not-assessed is, and as giving --fail-on twice is
  --no-tools         run none of hadolint, Checkov, Trivy, or kube-linter";

const VERIFY_USAGE: &str = "\
Usage:
  cv verify <report folder>

Says whether cv on this computer wrote that report and nothing has changed it since.";

const EXPORT_USAGE: &str = "\
Usage:
  cv export --oscal <report folder> [--out <file>]

Writes a sealed report of cv check as OSCAL assessment results, to <file> or to standard output.";

/// Whether `--help` or `-h` is among a subcommand's words: its usage is printed, and nothing else is done.
fn asks_for_help(args: &[String]) -> bool {
    args.iter().any(|a| a == "--help" || a == "-h")
}

/// What each command takes, read as `sv` and `av` read theirs (`sv_core::options`).
const CHECK: Takes = Takes {
    command: "cv check",
    word: Some("folder"),
    flags: &["--no-tools"],
    valued: &["--out", "--fail-on"],
    maybe_valued: &[],
};
const VERIFY: Takes = Takes {
    command: "cv verify",
    word: Some("report folder"),
    flags: &[],
    valued: &[],
    maybe_valued: &[],
};
const EXPORT: Takes = Takes {
    command: "cv export",
    word: Some("report folder"),
    flags: &["--oscal"],
    valued: &["--out"],
    maybe_valued: &[],
};

#[derive(Debug)]
struct Options {
    folder: PathBuf,
    out: Option<PathBuf>,
    fail_on: FailOn,
    tools: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let args = CHECK.read(args).map_err(|why| why.to_string())?;
    let (fail_on, args) = FailOn::take(&args).map_err(|why| why.to_string())?;
    let mut folder = None;
    let mut out = None;
    let mut tools = true;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--no-tools" => tools = false,
            "--out" => out = rest.next().map(PathBuf::from),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    Ok(Options {
        folder: folder.ok_or("cv check needs a folder")?,
        out,
        fail_on,
        tools,
    })
}

/// The report folder and the file `cv export --oscal` was given.
fn parse_export(args: &[String]) -> Result<(PathBuf, Option<PathBuf>), String> {
    let args = EXPORT.read(args).map_err(|why| why.to_string())?;
    let (mut oscal, mut folder, mut out) = (false, None, None);
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--oscal" => oscal = true,
            "--out" => out = rest.next().map(PathBuf::from),
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    match folder {
        Some(folder) if oscal => Ok((folder, out)),
        _ => Err("cv export takes --oscal <report folder> [--out <file>]".to_owned()),
    }
}

/// Says why a command's words were refused, with that command's own usage alone, so the reason stays on the screen.
fn refused(why: &str, usage: &str) -> ExitCode {
    eprintln!("cv: {why}\n\n{usage}");
    ExitCode::from(FAILED)
}

fn main() -> ExitCode {
    // On a thread whose stack holds the deepest tree that is read (`sv_frameworks::deep_stack`).
    match sv_frameworks::deep_stack::run(sv_frameworks::deep_stack::MAIN, on_a_deep_stack) {
        Ok(code) => code,
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

fn on_a_deep_stack() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let (Some(sub), true) = (
        args.first(),
        asks_for_help(args.get(1..).unwrap_or_default()),
    ) {
        let usage = match sub.as_str() {
            "check" => Some(CHECK_USAGE.to_owned()),
            "live" => Some(format!("Usage:\n{}", live::USAGE)),
            "verify" => Some(VERIFY_USAGE.to_owned()),
            "export" => Some(EXPORT_USAGE.to_owned()),
            "mcp" => Some(mcp::USAGE.to_owned()),
            _ => None,
        };
        if let Some(usage) = usage {
            println!("{usage}");
            return ExitCode::from(CLEAN);
        }
    }
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            // With the commit it was built from, as `sv --version` and `av --version` say theirs (backlog 0738).
            println!(
                "cv {} (commit {})",
                env!("CV_VERSION"),
                env!("CV_GIT_COMMIT")
            );
            ExitCode::from(CLEAN)
        }
        Some("check") => match parse(&args[1..]) {
            Ok(options) => ExitCode::from(run(&options)),
            Err(why) => refused(&why, CHECK_USAGE),
        },
        Some("live") => match args.get(1).map(String::as_str) {
            Some("--help" | "-h") | None => {
                println!("Usage:\n{}", live::USAGE);
                ExitCode::from(if args.len() > 1 { CLEAN } else { FAILED })
            }
            _ => match live::parse(&args[1..]) {
                Ok(options) => ExitCode::from(live::run(&options)),
                Err(why) => {
                    eprintln!("cv: {why}\n\nUsage:\n{}", live::USAGE);
                    ExitCode::from(FAILED)
                }
            },
        },
        Some("export") => match parse_export(&args[1..]) {
            Ok((folder, file)) => ExitCode::from(export_oscal(&folder, file.as_deref())),
            Err(why) => refused(&why, EXPORT_USAGE),
        },
        Some("verify") => match VERIFY.read(&args[1..]).as_deref() {
            Ok([folder]) => ExitCode::from(verify(Path::new(folder))),
            Ok(_) => refused("cv verify takes one report folder", VERIFY_USAGE),
            Err(why) => refused(&why.to_string(), VERIFY_USAGE),
        },
        Some("mcp") => ExitCode::from(mcp::cmd(&args[1..])),
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            ExitCode::from(CLEAN)
        }
        Some(other) => {
            eprintln!("{USAGE}\n\ncv: unknown command: {other}");
            ExitCode::from(FAILED)
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(FAILED)
        }
    }
}

fn run(options: &Options) -> u8 {
    if !options.folder.is_dir() {
        eprintln!("cv: {} is not a folder", options.folder.display());
        return FAILED;
    }
    // When the run started, as `sv`'s run record says it: what the OSCAL export dates its observations by.
    let started = av_record::plain::utc_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    );
    let table = match Table::load() {
        Ok(table) => table,
        Err(why) => {
            eprintln!("cv: the table of defaults could not be read: {why}. Nothing was checked.");
            return FAILED;
        }
    };
    let (not_the_app, declared, reviews) = NotTheApp::with_declared(&options.folder);
    let mut checked = check_declared(&options.folder, &table, declared);
    not_the_app.mark_left_out(&mut checked);
    let mut tools = if options.tools {
        match (tools::load(), sv_check::secrets::SecretRules::shared()) {
            (Ok(adapters), Ok(rules)) => Some(tools::run(
                &adapters,
                &options.folder,
                &checked.read,
                &mut checked.evidence.findings,
                rules,
            )),
            (Err(why), _) => {
                eprintln!(
                    "cv: the outside tools' descriptions could not be read: {why:#}. Nothing was checked."
                );
                return FAILED;
            }
            (_, Err(why)) => {
                eprintln!(
                    "cv: the rules that keep secrets out of a tool's words could not be read: {why}. Nothing was checked."
                );
                return FAILED;
            }
        }
    } else {
        None
    };
    // Findings in the folders `stackvet.toml` names as not the app are marked, as `sv` marks them: they still count,
    // and `--fail-on` still sees them, but they are listed apart (backlog 0756; ADR-031).
    sv_check::finding::mark_not_the_app(&not_the_app.folders, &mut checked.evidence.findings);
    if let Some(tools) = tools.as_mut() {
        sv_check::finding::mark_not_the_app(&not_the_app.folders, &mut tools.findings);
    }
    // What a person set aside in `[[finding-review]]`, by `sv`'s rules, before anything is counted (backlog 0903).
    let reviewed = set_aside::settle(&options.folder, &reviews, &mut checked, tools.as_mut());
    print!("{}", listing(&options.folder, &checked, &reviewed));
    print!("{}", not_the_app.listing());
    print!("{}", tool_listing(tools.as_ref()));
    print!("{}", reviewed.listing());
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| options.folder.join("cv-report"));
    match write_report(
        &out,
        &options.folder,
        &started,
        &checked,
        tools.as_ref(),
        &not_the_app,
        &reviewed,
    ) {
        Ok(path) => println!("\nWrote {}", path.display()),
        Err(why) => {
            eprintln!("cv: {why}");
            return FAILED;
        }
    }
    exit_code(&checked, tools.as_ref(), &options.fail_on)
}

fn exit_code(checked: &Checked, tools: Option<&tools::Tools>, fail_on: &FailOn) -> u8 {
    let found = checked.evidence.findings.iter();
    let by_tools = tools.into_iter().flat_map(|t| &t.findings);
    if fail_on.attention_for(found.chain(by_tools).map(|f| f.severity)) {
        return ATTENTION;
    }
    let gaps = !checked.unread.is_empty() || checked.read.is_empty();
    // A file read in part is a setting `cv` could not settle, like any other: exit 2 only when asked (backlog 0750).
    let in_part = !checked.in_part.is_empty();
    // A tool that did not run, or ran over part of what it was given, left something not assessed.
    let tool_gaps = tools.is_some_and(|t| t.tools.iter().any(|l| l.status != tools::Status::Ran));
    // A setting read past, with no rule for it, was not assessed either (backlog 0848): listed with what was not
    // examined, so it counts as the rest of that list does.
    let read_past = !checked.read_past.is_empty();
    // Nor was a deployment file left out for being where test code is kept, unless the owner has said that the folder is
    // not the app (backlog 1005; ADR-157, Later, 29 December 2026).
    let left_out = checked.left_out.iter().any(|l| !l.named_not_the_app);
    // Nor was a file of a kind `cv` has no reader for (backlog 1036). It is no file that `cv` failed to read, so on its own
    // it fails nobody's build: a folder with nothing else in it is one with nothing read, which does.
    let no_reader = !checked.no_reader.is_empty();
    if gaps
        || (fail_on.not_assessed
            && (!checked.evidence.not_assessed.is_empty()
                || tool_gaps
                || in_part
                || read_past
                || no_reader
                || left_out))
    {
        return NOT_ASSESSED;
    }
    CLEAN
}

/// What the terminal says of the outside tools: each one's run, then what they found that `cv`'s rules did not.
fn tool_listing(tools: Option<&tools::Tools>) -> String {
    let Some(tools) = tools else {
        return "\nThe outside tools were not run (--no-tools).\n".to_owned();
    };
    let mut out = String::from("\nOutside tools\n");
    for line in &tools.tools {
        let version = line
            .version
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default();
        out.push_str(&format!("  {:<11} {}{version}", line.name, line.status));
        if line.status.ran() {
            out.push_str(&format!(
                ": {} findings, {} of them also cv's own",
                line.findings, line.agreed
            ));
        }
        out.push('\n');
        // Said only when it differs, or cannot be told: the measured version is the ordinary case (backlog 0746).
        if let Some(m) = line.measured.as_ref().filter(|m| m.same != Some(true)) {
            out.push_str(&format!("  {:<11} {}\n", "", m.said));
        }
        for said in &line.said {
            out.push_str(&format!("  {:<11} {said}\n", ""));
        }
    }
    // The app's own first; those in the folders `stackvet.toml` names as not the app after them, apart (backlog 0756).
    let (apart, own): (Vec<_>, Vec<_>) = tools.findings.iter().partition(|f| f.marked_test_code);
    for f in &own {
        out.push_str(&format!(
            "  {} ({}{}) at {} line {}\n",
            f.title,
            f.rule_id,
            also(f),
            f.location.file,
            f.location.line
        ));
    }
    if !apart.is_empty() {
        out.push_str(&format!(
            "  In folders stackvet.toml names as not the app ({} findings, which still count):\n",
            apart.len()
        ));
        for f in &apart {
            out.push_str(&format!(
                "    {} ({}{}) at {} line {}\n",
                f.title,
                f.rule_id,
                also(f),
                f.location.file,
                f.location.line
            ));
        }
    }
    out
}

/// The other tools that reported a finding too, for the terminal (backlog 0757).
fn also(f: &sv_core::Finding) -> String {
    if f.also_reported_by.is_empty() {
        String::new()
    } else {
        format!(", also {}", f.also_reported_by.join(", "))
    }
}

/// The shape of `cv check`'s `report.json`, for a reader to refuse a shape it was not written for (backlog 0755). Raised
/// when a name is removed or changes meaning; adding one does not raise it.
const REPORT_FORMAT: u64 = 1;

/// Whether one family of findings was looked for, in `sv`'s shape (`examined` in `sv`'s `report.json`): `cv.` for `cv`'s
/// own rules, and each tool's prefix. A finding no entry's `rules` starts it was not looked for; one that stops
/// appearing under a family that `ran` was looked for and not found (backlog 0755).
#[derive(Debug, serde::Serialize)]
struct Examined {
    rules: String,
    /// `ran`, `partly`, `not-run`, or `nothing-to-examine`, as `sv` says them.
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<String>,
}

fn examined(checked: &Checked, tools: Option<&tools::Tools>) -> Vec<Examined> {
    let own = if checked.read.is_empty() && !checked.assessed.is_empty() {
        Examined {
            rules: "cv.".to_owned(),
            state: "partly",
            why: Some("only the app's own settings were read, and no deployment file".to_owned()),
        }
    } else if checked.read.is_empty() {
        Examined {
            rules: "cv.".to_owned(),
            state: "nothing-to-examine",
            why: Some(
                if !checked.no_reader.is_empty() && checked.left_out.is_empty() {
                    "every deployment file found is of a kind cv has no reader for"
                } else if checked.left_out.is_empty() {
                    "no Dockerfile, compose file, Kubernetes manifest, Terraform file, CloudFormation template, or systemd service was found"
                } else {
                    "every deployment file found was left out, being where test code is kept"
                }
                .to_owned(),
            ),
        }
    } else if !checked.unread.is_empty() || !checked.in_part.is_empty() {
        Examined {
            rules: "cv.".to_owned(),
            state: "partly",
            why: Some("a deployment file, or part of one, could not be read".to_owned()),
        }
    } else if checked.left_out.iter().any(|l| !l.named_not_the_app) {
        Examined {
            rules: "cv.".to_owned(),
            state: "partly",
            why: Some("a deployment file was left out, being where test code is kept".to_owned()),
        }
    } else {
        Examined {
            rules: "cv.".to_owned(),
            state: "ran",
            why: None,
        }
    };
    let mut out = vec![own];
    match tools {
        None => {
            for id in ["hadolint", "checkov", "trivy", "kube-linter"] {
                out.push(Examined {
                    rules: format!("{id}."),
                    state: "not-run",
                    why: Some("--no-tools".to_owned()),
                });
            }
        }
        Some(tools) => {
            for line in &tools.tools {
                let why = (!line.said.is_empty()).then(|| line.said.join("; "));
                let state = match line.status {
                    tools::Status::Ran => "ran",
                    tools::Status::InPart => "partly",
                    tools::Status::NothingToRead => "nothing-to-examine",
                    tools::Status::NotRun => "not-run",
                };
                out.push(Examined {
                    rules: format!("{}.", line.id),
                    state,
                    why,
                });
            }
        }
    }
    out
}

/// `stackvet.toml`'s `[repository] not-the-app`, read and guarded as `sv` reads it (backlog 0756): the folders used, the
/// entries refused with why, and whether the file could be read at all. With no `stackvet.toml`, empty.
#[derive(Debug, Default, serde::Serialize)]
struct NotTheApp {
    /// The file it was read from, relative to the folder, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    folders: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    refused: Vec<String>,
    /// Why `stackvet.toml` could not be read, when it could not: then nothing is listed apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    unread: Option<String>,
}

impl NotTheApp {
    #[cfg(test)]
    fn read(folder: &Path) -> NotTheApp {
        Self::with_declared(folder).0
    }

    /// The one read of `stackvet.toml`, for the three things `cv` takes from it: the folders that are not the app; the
    /// header a proxy names who is signed in with, which a rule joins to the compose file (backlog 0821); and the
    /// findings a person set aside (`set_aside`; backlog 0903). A file that could not be read declares nothing, and the
    /// listing says it was not read.
    fn with_declared(
        folder: &Path,
    ) -> (
        NotTheApp,
        cv_rules::Declared,
        Vec<sv_manifest::FindingReview>,
    ) {
        let mut declared = cv_rules::Declared::default();
        let mut reviews = Vec::new();
        let read = match sv_manifest::locate(folder) {
            Ok(None) => NotTheApp::default(),
            Ok(Some(located)) => {
                let from = located
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                match sv_manifest::Manifest::load(&located.path) {
                    Ok(mut manifest) => {
                        reviews = std::mem::take(&mut manifest.finding_review);
                        let (folders, refused) = manifest.not_the_app();
                        declared.identity_header =
                            manifest
                                .identity_header()
                                .map(|header| cv_rules::IdentityHeader {
                                    file: from.clone().unwrap_or_else(|| {
                                        sv_frameworks::names::MANIFEST.to_owned()
                                    }),
                                    header: header.to_owned(),
                                });
                        NotTheApp {
                            from,
                            folders,
                            refused,
                            unread: None,
                        }
                    }
                    Err(why) => NotTheApp {
                        from,
                        unread: Some(format!("{why:#}")),
                        ..NotTheApp::default()
                    },
                }
            }
            Err(why) => NotTheApp {
                unread: Some(format!("{why:#}")),
                ..NotTheApp::default()
            },
        };
        (read, declared, reviews)
    }

    /// Marks the deployment files left out in the folders named here, by the match that marks findings.
    fn mark_left_out(&self, checked: &mut Checked) {
        for left in &mut checked.left_out {
            left.named_not_the_app = sv_scan::under_any(&left.file, &self.folders);
        }
    }

    /// What the terminal says of it: nothing when there is no `stackvet.toml` and nothing to say.
    fn listing(&self) -> String {
        let mut out = String::new();
        if let Some(why) = &self.unread {
            out.push_str(&format!(
                "\nstackvet.toml could not be read ({why}), so no finding is listed apart as not the app, none it \
                 sets aside is set aside, and what it says of how people sign in was not used.\n"
            ));
        }
        // A folder also named like test code is not read at all, so no finding there can count (backlog 1005).
        let (left_out, read): (Vec<&str>, Vec<&str>) = self
            .folders
            .iter()
            .map(String::as_str)
            .partition(|f| sv_scan::files::is_test_path(&format!("{f}/x")));
        if !read.is_empty() {
            out.push_str(&format!(
                "\nstackvet.toml names as not the app: {}. Findings there still count, and are listed apart.\n",
                read.join(", ")
            ));
        }
        if !left_out.is_empty() {
            out.push_str(&format!(
                "\nstackvet.toml names as not the app: {}. cv reads nothing there, as in every folder named like test \
                 code; each deployment file it left out is named above.\n",
                left_out.join(", ")
            ));
        }
        for refused in &self.refused {
            out.push_str(&format!("  not used: {refused}\n"));
        }
        out
    }
}

/// One line of what `cv check` prints. A line break in a file's name is written out, so that no name can begin a line of
/// its own and read as `cv`'s words (backlog 0879).
fn line(out: &mut String, text: &str) {
    out.push_str(&sv_report::one_line(text));
    out.push('\n');
}

/// What a person reads on the terminal: what was read, then each setting with its outcome.
fn listing(folder: &Path, checked: &Checked, reviewed: &set_aside::Reviewed) -> String {
    let mut out = format!("cv check {}\n", folder.display());
    if checked.read.is_empty() {
        out.push_str(if checked.unread.is_empty()
            && checked.left_out.is_empty()
            && checked.no_reader.is_empty()
        {
            "No Dockerfile, compose file, Kubernetes manifest, Terraform file, CloudFormation template, or systemd service was found, so no deployment setting \
             was assessed.\n"
        } else {
            "No deployment setting was assessed: no Dockerfile, compose file, Kubernetes manifest, Terraform file, CloudFormation template, or systemd service was \
             read. What is here and was not read is named below.\n"
        });
        if !checked.assessed.is_empty() {
            out.push_str("What is said below is of the app's own settings.\n");
        }
    } else {
        line(
            &mut out,
            &format!("Read {} deployment files:", checked.read.len()),
        );
        for (layer, file) in &checked.read {
            line(&mut out, &format!("  {file} ({})", layer.name()));
        }
    }
    for part in &checked.in_part {
        line(
            &mut out,
            &format!(
                "Read {} in part: {} (line {}) not read: {}",
                part.file, part.part, part.line, part.why
            ),
        );
    }
    for unread in &checked.unread {
        line(
            &mut out,
            &format!("Could not read {}: {}", unread.file, unread.why),
        );
    }
    for one in &checked.no_reader {
        line(
            &mut out,
            &format!("Has no reader for {}", no_reader_said(one)),
        );
    }
    for left in &checked.left_out {
        line(&mut out, &format!("Left out {}", left_out_said(left)));
    }
    for past in &checked.read_past {
        line(
            &mut out,
            &format!("Read past in {}: {}", past.file, read_past_said(past)),
        );
    }
    let mut last_rule = "";
    for one in &checked.assessed {
        if one.rule_id != last_rule {
            out.push_str(&format!("\n{} ({})\n", one.setting, one.rule_id));
            last_rule = one.rule_id;
        }
        let detail = match &one.outcome {
            Outcome::SetSafe { value, at } | Outcome::SetUnsafe { value, at } => {
                format!("`{value}` at {} line {}", at.file, at.line)
            }
            Outcome::MissingDefaultSafe { defaults }
            | Outcome::MissingDefaultUnsafe { defaults } => defaults
                .iter()
                .map(|d| format!("{}: {} ({})", d.subject, d.default, d.sources[0].url))
                .collect::<Vec<_>>()
                .join("; "),
            Outcome::Unknown { why } => why.clone(),
            Outcome::Joined { found: said, at } | Outcome::JoinHolds { said, at } => {
                format!("{said} ({} line {})", at.file, at.line)
            }
        };
        line(
            &mut out,
            &format!("  {:<24} {}: {detail}", one.outcome.name(), one.unit),
        );
        if let Some(by) = one.reported_by {
            line(
                &mut out,
                &format!("  {:<24} `sv check` reports this as {by}", ""),
            );
        }
    }
    let apart = checked
        .evidence
        .findings
        .iter()
        .filter(|f| f.marked_test_code)
        .count();
    let false_alarms = (reviewed.false_alarms())
        .filter(|s| s.finding.rule_id.starts_with(set_aside::OWN))
        .count();
    out.push_str(&format!(
        "\n{} findings{}{}, {} credits (each in part), {} not assessed.\n",
        checked.evidence.findings.len(),
        if apart > 0 {
            format!(" ({apart} of them in folders stackvet.toml names as not the app)")
        } else {
            String::new()
        },
        if false_alarms > 0 {
            format!(" ({false_alarms} more set aside as false alarms, named below)")
        } else {
            String::new()
        },
        checked.evidence.verified.len(),
        checked.evidence.not_assessed.len()
    ));
    out
}

/// The app's name, as `sv` names it: its folder's own name.
fn app_name(folder: &Path) -> String {
    sv_frameworks::paths::canonical(folder)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "the app".to_owned())
}

/// The requirement rows (`requirements`), each with the requirement's own words when the frameworks can be read.
fn requirement_rows(
    checked: &Checked,
    tools: Option<&tools::Tools>,
    reviewed: &set_aside::Reviewed,
) -> Vec<serde_json::Value> {
    let frameworks = sv_frameworks::Frameworks::load(&sv_frameworks::data::file("frameworks")).ok();
    let text = |id: &str| -> Option<String> {
        frameworks
            .as_ref()
            .and_then(|f| f.get(id))
            .map(|r| r.description.clone())
    };
    let findings: Vec<&Finding> = checked
        .evidence
        .findings
        .iter()
        .chain(tools.iter().flat_map(|t| t.findings.iter()))
        .collect();
    let false_alarms: Vec<&Finding> = reviewed.false_alarms().map(|s| &s.finding).collect();
    requirements::rows(
        &checked.rules,
        &findings,
        &false_alarms,
        &checked.evidence.verified,
        &text,
    )
}

/// `cv export --oscal <folder> [--out <file>]`: a report of `cv check` whose seal holds, as OSCAL assessment results,
/// made by `sv`'s own builder (backlog 0735; ADR-156; ADR-157, Later, 10 December 2026). Printed, or written to the
/// file, never into the report folder, whose seal would then no longer hold.
fn export_oscal(folder: &Path, file: Option<&Path>) -> u8 {
    if !folder.is_dir() {
        eprintln!("cv: {} is not a folder", folder.display());
        return FAILED;
    }
    let (bytes, place, seal) = match seal::proven_check_report(folder) {
        Ok(proven) => proven,
        Err(why) => {
            eprintln!(
                "cv: cv cannot show it wrote the report in {}: {why}. An OSCAL file is written only from a report of \
                 cv check that cv wrote on this computer, unchanged since; run cv check again.",
                folder.display()
            );
            // Nothing is written, so there is no result: as `sv export` ends.
            return FAILED;
        }
    };
    if let Some(file) = file {
        let parent = file
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        if sv_frameworks::paths::canonical(parent).ok()
            == sv_frameworks::paths::canonical(folder).ok()
        {
            eprintln!(
                "cv: {} is inside the report folder, whose seal would then no longer hold; write it somewhere else",
                file.display()
            );
            return FAILED;
        }
    }
    let result = (|| -> anyhow::Result<String> {
        let report: serde_json::Value = serde_json::from_slice(&bytes)?;
        let crosswalk: serde_json::Value = sv_frameworks::data::read_json(
            &sv_frameworks::data::file("asvs-800-53-crosswalk.json"),
        )?;
        let provenance = sv_report::oscal::Provenance {
            report_sha256: sv_check::report_seal::sha256(&bytes),
            seal: (!seal.is_empty()).then(|| match place {
                sv_check::report_seal::Place::Here => seal.clone(),
                sv_check::report_seal::Place::Elsewhere => {
                    format!("{seal} (sealed in the folder it was written in, and moved since)")
                }
                // Not reached: an earlier report put back is refused before this (`proven_check_report`).
                sv_check::report_seal::Place::Earlier => {
                    format!("{seal} (an earlier report of its folder, put back over a newer one)")
                }
            }),
            app_commit: None,
            image: None,
        };
        let document = sv_report::oscal::assessment_results(&report, &crosswalk, &provenance)?;
        Ok(serde_json::to_string_pretty(&document)? + "\n")
    })();
    let text = match result {
        Ok(text) => text,
        Err(why) => {
            eprintln!("cv: the OSCAL document could not be made: {why:#}");
            return FAILED;
        }
    };
    match file {
        None => {
            print!("{}", sv_report::visible_json(&text));
            CLEAN
        }
        Some(file) => match std::fs::write(file, text) {
            Ok(()) => {
                println!("Wrote {}", file.display());
                CLEAN
            }
            Err(why) => {
                eprintln!("cv: {} could not be written: {why}", file.display());
                FAILED
            }
        },
    }
}

/// `cv verify <folder>`: whether `cv` on this computer wrote the report there and nothing has changed it since
/// (backlog 0735). 0 when it holds, 1 when it does not, and 3 when nobody could look: there is no folder, or this
/// computer's report key cannot be read (backlog 0923).
fn verify(folder: &Path) -> u8 {
    if !folder.is_dir() {
        eprintln!("cv: {} is not a folder", folder.display());
        return FAILED;
    }
    match seal::verify(folder) {
        Ok((report, place)) => {
            let which = match report {
                seal::Report::Check => "cv check",
                seal::Report::Live => "cv live",
            };
            match place {
                sv_check::report_seal::Place::Here => println!(
                    "{which} wrote this report on this computer, in this folder, and nothing has changed it since."
                ),
                sv_check::report_seal::Place::Elsewhere => println!(
                    "{which} wrote this report on this computer, in another folder, and it was copied or moved \
                     here; nothing has changed it since."
                ),
                sv_check::report_seal::Place::Earlier => {
                    println!(
                        "{which} wrote this report on this computer, in this folder, and nothing has changed it \
                         since. But it is not the newest: cv has sealed a newer report in this folder since, and \
                         this earlier one was put back in its place. Write the report again."
                    );
                    println!("{}", sv_check::report_seal::WHAT_A_SEAL_RESTS_ON);
                    return ATTENTION;
                }
            }
            // Said after every seal that holds, as `av verify` says it (backlog 0862).
            println!("{}", sv_check::report_seal::WHAT_A_SEAL_RESTS_ON);
            CLEAN
        }
        Err(why) => {
            println!("cv cannot show it wrote this report: {why}.");
            match why {
                sv_check::report_seal::NotShown::CouldNotLook(_) => FAILED,
                sv_check::report_seal::NotShown::Looked(_) => ATTENTION,
            }
        }
    }
}

/// Writes `files` into the report folder `out` and seals them (backlog 0735), refusing a folder that is a link or
/// holds anything but the report's own files and marker, so `cv` never writes over a person's own files, and writing
/// each file without following a link at its name (`sv_check::report_seal`). Gives the path of
/// `report.json`. A report that could not be sealed still stands, and the terminal says why.
pub(crate) fn write_sealed(
    out: &Path,
    report: seal::Report,
    files: &[(&str, Vec<u8>)],
) -> Result<PathBuf, String> {
    let mut ours: Vec<&str> = vec![seal::MARKER];
    ours.extend(seal::CHECK_FILES.iter().chain(seal::LIVE_FILES.iter()));
    sv_check::report_seal::folder_for_report(out, "cv", &ours)?;
    // A marker from an earlier run is no longer true of what is about to be written: it goes first, and is written
    // again last. So does a page this run does not write.
    sv_check::report_seal::remove_earlier(out, seal::MARKER)?;
    for name in seal::CHECK_FILES.iter().chain(seal::LIVE_FILES.iter()) {
        if !files.iter().any(|(f, _)| f == name) {
            sv_check::report_seal::remove_earlier(out, name)?;
        }
    }
    // Never through a link at a file's name (23 December 2026): the default folder is inside the folder checked,
    // and an app can ship `cv-report/security.md` as a link to a file of the owner's.
    for (name, bytes) in files {
        sv_check::report_seal::write_without_following(out, name, bytes)
            .map_err(|e| e.to_string())?;
    }
    let written: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (*f, b.as_slice())).collect();
    match seal::seal(report, out, &written) {
        Ok(Some(key)) => println!(
            "Made this computer's report key, which seals what cv and sv write: {}",
            key.display()
        ),
        Ok(None) => {}
        Err(why) => eprintln!("cv: the report was written but not sealed: {why}"),
    }
    Ok(out.join("report.json"))
}

/// What the run did not examine, each said once, for SARIF's notes: a family of rules not run or run in part, a file
/// not read, and a part of one not read. SARIF has no word for "not examined", so this is what keeps an empty list of
/// results from reading as a clean run (backlog 0735).
fn not_examined(checked: &Checked, tools: Option<&tools::Tools>) -> Vec<String> {
    let mut out: Vec<String> = examined(checked, tools)
        .into_iter()
        .filter(|e| e.state != "ran")
        .map(|e| match e.why {
            Some(why) => format!("the {}* rules, {}: {why}", e.rules, e.state),
            None => format!("the {}* rules, {}", e.rules, e.state),
        })
        .collect();
    out.extend(
        checked
            .unread
            .iter()
            .map(|u| format!("{}: {}", u.file, u.why)),
    );
    out.extend(
        checked
            .in_part
            .iter()
            .map(|p| format!("{} line {}, {}: {}", p.file, p.line, p.part, p.why)),
    );
    out.extend(checked.no_reader.iter().map(no_reader_said));
    out.extend(checked.left_out.iter().map(left_out_said));
    out.extend(
        checked
            .read_past
            .iter()
            .map(|p| format!("{}: {}", p.file, read_past_said(p))),
    );
    out
}

/// What is said of a deployment file of a kind `cv` cannot read: neither a finding nor a credit (backlog 1036).
pub(crate) fn no_reader_said(one: &cv_rules::no_reader::NoReader) -> String {
    format!(
        "{} ({}): cv has no reader for this kind of file, so nothing in it was assessed",
        one.file, one.kind
    )
}

/// What is said of a deployment file left out for where it is: neither a finding nor a credit (backlog 1005).
pub(crate) fn left_out_said(left: &cv_rules::LeftOut) -> String {
    format!(
        "{} ({}): {}{}, so nothing in it was assessed",
        left.file,
        left.kind,
        left.why,
        if left.named_not_the_app {
            ", and stackvet.toml names it as not the app"
        } else {
            ""
        },
    )
}

/// What `cv` read past in one part of a file, in a person's words (backlog 0820): neither a finding nor a credit.
pub(crate) fn read_past_said(past: &cv_rules::ReadPast) -> String {
    let names: Vec<String> = past.settings.iter().map(|s| format!("`{s}`")).collect();
    format!(
        "{} (line {}) sets {}, which cv read past: it has no rule for {}, so {} not assessed, safe or not",
        past.part,
        past.line,
        names.join(", "),
        if names.len() == 1 { "it" } else { "them" },
        if names.len() == 1 {
            "it was"
        } else {
            "they were"
        },
    )
}

/// Writes `report.json`, `report.sarif`, and the four pages (`pages`) into `out`, refusing a folder that holds anything else, so `cv` never
/// writes over a person's own files.
fn write_report(
    out: &Path,
    folder: &Path,
    started: &str,
    checked: &Checked,
    tools: Option<&tools::Tools>,
    not_the_app: &NotTheApp,
    reviewed: &set_aside::Reviewed,
) -> Result<PathBuf, String> {
    let mut report = serde_json::json!({
        "report_format": REPORT_FORMAT,
        "tool": "cv",
        "version": env!("CV_VERSION"),
        "commit": env!("CV_GIT_COMMIT"),
        "examined": examined(checked, tools),
        "checked": checked,
        "outside_tools": tools,
        "not_the_app": not_the_app,
        // What the OSCAL export reads (backlog 0735), in `sv`'s shape: the app, when the run started, and each ASVS
        // requirement `cv` speaks to with its status.
        "app_name": app_name(folder),
        "run_record": { "started": started },
        "requirements": requirement_rows(checked, tools, reviewed),
        // What a person set aside, and the entries that do not count, in `sv`'s names and shape (backlog 0903).
        "set_aside": reviewed.set_aside,
        "reviews_not_counted": reviewed.not_counted,
        "reviews_for_sv": reviewed.for_sv,
    });
    // What changed since the report that is in `out`, read before anything there is written over (backlog 0900).
    let since = since::compare(
        out,
        seal::Report::Check,
        &format!("the configuration files in {}", app_name(folder)),
        &mut report,
    );
    if let Some(since) = &since {
        print!("{}", since.terminal());
    }
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    // The same findings as SARIF, made by `sv`'s own writer (backlog 0735; ADR-157, Later, 10 December 2026): `cv`'s
    // and the outside tools', each once. Every finding of `cv check` is in a file, so the anchor for one with no file
    // is never used.
    let every: Vec<&Finding> = checked
        .evidence
        .findings
        .iter()
        .chain(tools.iter().flat_map(|t| t.findings.iter()))
        .collect();
    let driver = sv_report::sarif::Driver {
        name: "cv",
        version: env!("CV_VERSION"),
        commit: env!("CV_GIT_COMMIT"),
    };
    let unexamined = not_examined(checked, tools);
    let sarif = sv_report::sarif::findings(&driver, &every, &reviewed.set_aside, &unexamined, ".");
    // The four pages the owner chose (backlog 0735, 10 December 2026): a setting not assessed is listed with what was
    // not examined, never among the credits.
    let mut files = vec![
        ("report.json", (text + "\n").into_bytes()),
        ("report.sarif", (sarif + "\n").into_bytes()),
    ];
    files.extend(pages::write(pages::Pages {
        what: format!("The configuration files in {}", app_name(folder)),
        command: "cv check",
        findings: every,
        credits: checked.evidence.verified.iter().collect(),
        not_examined: unexamined
            .into_iter()
            .chain(not_assessed(&checked.evidence))
            .collect(),
        reviewed,
        sarif: true,
        since,
    }));
    write_sealed(out, seal::Report::Check, &files)
}

/// Each setting a rule could not assess, and why, in a person's words, for the pages' list of what was not examined.
pub(crate) fn not_assessed(evidence: &cv_rules::outcome::Evidence) -> Vec<String> {
    evidence
        .not_assessed
        .iter()
        .map(|n| format!("{}, {}: {}", n.rule_id, n.unit, n.why))
        .collect()
}

#[cfg(test)]
#[path = "not_the_app_tests.rs"]
mod not_the_app_tests;
