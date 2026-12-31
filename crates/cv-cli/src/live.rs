//! `cv live github <owner>/<repo>`: a repository's settings, read from GitHub with a token from the environment
//! (ADR-157, decisions 5 and 6, and its Later entry of 21 November 2026; backlog 0717). `cv live cloudflare <zone>`: a
//! zone's settings, read from Cloudflare the same way (its Later entry of 22 November 2026; backlog 0732). Never run by
//! `cv check`.
//!
//! The token comes from the environment, never from an option, since options are kept in shell history: `GH_TOKEN`, or
//! else `GITHUB_TOKEN`, for GitHub; `CLOUDFLARE_API_TOKEN` alone for Cloudflare. It is handed to `curl` on its standard
//! input and appears nowhere else: the terminal and `report.json` show only its first characters and its length.

use crate::set_aside::{Reviewed, live as set_aside};
use cv_live::cloudflare::{self, Zone};
use cv_live::github::{self, Reading, Repo};
use cv_live::judge::{judge, token_words};
use cv_rules::outcome::{Evidence, Outcome};
use std::path::{Path, PathBuf};
use sv_core::exit::FailOn;
use sv_core::options::{Problem, Takes};

pub const USAGE: &str = "\
  cv live github <owner>/<repo> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]
  cv live cloudflare <zone> [--app <folder>] [--out <folder>] [--fail-on attention|not-assessed|any]

cv live github reads one GitHub repository's settings with the token in GH_TOKEN (or GITHUB_TOKEN): the rules on its
default branch, what workflows may do, which actions may run, its environments, and secret scanning. Every request is a
GET to api.github.com, and each is listed in the report. A classic token that can write is refused. GitHub does not
say a fine-grained token's permissions, so cv cannot confirm one is read-only: make it with read-only access to the
repository's Administration and Actions, and nothing else.

cv live cloudflare reads one Cloudflare zone's settings with the token in CLOUDFLARE_API_TOKEN: its SSL/TLS mode, the
lowest TLS version, TLS 1.3, Always Use HTTPS, HSTS, Automatic HTTPS Rewrites, its cache rules, and what its DNS records
say about mail sent in its name (DMARC, SPF, and DKIM) and certificates made for it (CAA), with DNSSEC. Every request is
a GET to api.cloudflare.com, and each is listed in the report. A Global API Key and Wrangler's own sign-in token are
refused before anything is sent. Cloudflare does not show a token its own permissions unless it may read every API
token, which cv does not ask for, so cv cannot confirm the token is read-only: make it with Zone Read, Zone Settings
Read, Cache Rules Read, and DNS Read for the one zone, and nothing else. DNS Read tells cv whether the SSL/TLS mode
guards a connection to a server at all, and what the records say; the report never keeps a record's name or address.

With --app <folder>, cv live cloudflare also reads that folder's Django settings, offline, as cv check reads them, and
joins the two: a zone in Flexible mode, with a proxied record to a server, under Django's HSTS, is a finding. The folder
is yours to name: nothing in either says which app a zone serves.

With --app <folder>, both also compare the account with the folder's Terraform plans as JSON (terraform show -json):
a setting the plan intends that the account does not hold is drift, a finding of its own. Only a plan certainly about
this zone (its zone_id) or this repository (its name, with the provider's owner written in the plan) is compared, and
only the settings the Terraform files set; anything else is not assessed.

With --app <folder>, both read the findings a person set aside in that folder's stackvet.toml, through sv review. An
entry covers one account's one setting as it was: it ends when the setting changes, and after 90 days.

Each writes report.json into --out, by default ./cv-live-report.";

/// Which account to read.
pub enum Target {
    GitHub(String),
    Cloudflare(String),
}

pub struct Options {
    pub target: Target,
    pub out: Option<PathBuf>,
    pub fail_on: FailOn,
    /// `--app <folder>`: the app's folder, read offline for the joins and for drift against its Terraform plans
    /// (backlog 0733).
    pub app: Option<PathBuf>,
}

/// What either form takes after the provider's name.
const LIVE: Takes = Takes {
    command: "cv live",
    word: Some("repository or zone"),
    flags: &[],
    valued: &["--app", "--out", "--fail-on"],
    maybe_valued: &[],
};

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut rest = args.iter();
    let provider = match rest.next().map(String::as_str) {
        Some(p @ ("github" | "cloudflare")) => p,
        Some(other) => {
            return Err(format!(
                "cv live knows two providers, github and cloudflare; {} is not one yet",
                plain_word(other).unwrap_or("what was given")
            ));
        }
        None => {
            return Err(
                "cv live needs a provider: cv live github <owner>/<repo>, or cv live cloudflare <zone>".to_owned(),
            );
        }
    };
    // `--token=<value>` too, before anything that names an option back: until 23 December 2026 that form fell to "cv
    // live does not know …", which printed the whole token.
    if args
        .iter()
        .any(|a| a == "--token" || a.starts_with("--token="))
    {
        return Err(format!(
            "cv never takes a token as an option, since options are kept in shell history; put it in {}",
            if provider == "github" {
                "GH_TOKEN"
            } else {
                cloudflare::TOKEN_ENV
            }
        ));
    }
    let args = LIVE
        .read(rest.as_slice())
        .map_err(|why| match &why.problem {
            // Only the option's name, and only one that reads as a name.
            Problem::Unknown(name) => match plain_word(name.trim_start_matches('-')) {
                Some(_) => format!("cv live does not know {name}"),
                None => "cv live does not know one of the options it was given".to_owned(),
            },
            Problem::OptionForValue(name, _) => {
                format!("`{name}` needs a value after it, and was given another option")
            }
            // The second word is not said back: a token pasted after the repository would be printed whole.
            Problem::SecondWord(_) => {
                "one at a time: cv live reads one repository or zone, and was given a second word"
                    .to_owned()
            }
            _ => why.to_string(),
        })?;
    // What was given is not said back here either.
    let (fail_on, args) = FailOn::take(&args).map_err(|_| {
        "--fail-on takes attention, attention:SEVERITY, not-assessed, or any, several separated by commas"
            .to_owned()
    })?;
    let mut repo = None;
    let mut out = None;
    let mut app = None;
    let mut rest = args.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--out" => out = rest.next().map(PathBuf::from),
            "--app" => app = rest.next().map(PathBuf::from),
            _ => repo = Some(arg),
        }
    }
    let target = match provider {
        "github" => {
            Target::GitHub(repo.ok_or("cv live github needs a repository: <owner>/<repo>")?)
        }
        _ => {
            Target::Cloudflare(repo.ok_or("cv live cloudflare needs a zone, such as stackvet.dev")?)
        }
    };
    Ok(Options {
        target,
        out,
        fail_on,
        app,
    })
}

/// `word` when it is safe to say back in a message: at most 24 letters, digits, and hyphens, with none of the
/// underscores every token `cv` knows has (`ghp_`, `github_pat_`, `cfut_`). Anything else may be a token typed in
/// the wrong place, and a message that says it back puts it on the screen and in a pipeline's log.
fn plain_word(word: &str) -> Option<&str> {
    (!word.is_empty()
        && word.len() <= 24
        && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    .then_some(word)
}

/// The token from the environment, `GH_TOKEN` first; `None` when neither holds one.
fn token() -> Option<String> {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .map(|t| t.trim().to_owned())
        .find(|t| !t.is_empty())
}

pub fn run(options: &Options) -> u8 {
    match &options.target {
        Target::GitHub(repo) => run_github(repo, options),
        Target::Cloudflare(zone) => run_cloudflare(zone, options),
    }
}

fn run_github(repo: &str, options: &Options) -> u8 {
    let repo = match Repo::parse(repo) {
        Ok(repo) => repo,
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    };
    let Some(token) = token() else {
        eprintln!(
            "cv: no token in GH_TOKEN or GITHUB_TOKEN, so nothing was read. Make a fine-grained token with read-only \
             access to {} (Administration and Actions), and put it in GH_TOKEN.",
            repo.full()
        );
        return super::FAILED;
    };
    let mut curl = match cv_live::Curl::new(github::HEADERS) {
        Ok(curl) => curl,
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    };
    if let Some(app) = &options.app
        && !app.is_dir()
    {
        eprintln!("cv: --app {} is not a folder", app.display());
        return super::FAILED;
    }
    let reading = github::read(&repo, &token, &mut curl);
    drop(token);
    let mut evidence = judge(&reading);
    let drift = options
        .app
        .as_ref()
        .map(|app| cv_live::drift::github(&cv_rules::Folder::read(app).plans, &reading, &repo));
    for one in drift.iter().flatten() {
        evidence.add(&cv_live::drift::GITHUB_DRIFT, one);
    }
    let reviewed = set_aside::settle(
        options.app.as_deref(),
        &mut evidence,
        &set_aside::Reading {
            account: reading.account(),
            rules: cv_live::github_rules().collect(),
            stopped: reading.stopped.as_deref(),
        },
    );
    print!("{}", listing(&reading, &evidence, &reviewed));
    print_drift(drift.as_deref());
    print!("{}", reviewed.listing());
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(sv_frameworks::names::LIVE_REPORT_DIR));
    match write_report(
        &out,
        &format!("The GitHub repository {}, read live", repo.full()),
        &reading,
        &evidence,
        options.app.as_deref(),
        drift.as_deref(),
        &reviewed,
    ) {
        Ok(path) => println!("\nWrote {}", path.display()),
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    }
    exit_code(&reading, &evidence, &options.fail_on)
}

fn run_cloudflare(zone: &str, options: &Options) -> u8 {
    let zone = match Zone::parse(zone) {
        Ok(zone) => zone,
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    };
    let Some(token) = std::env::var(cloudflare::TOKEN_ENV)
        .ok()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
    else {
        eprintln!(
            "cv: no token in {}, so nothing was read. Make a Cloudflare API token with Zone Read, Zone Settings Read, \
             Cache Rules Read, and DNS Read for {} only, and put it in {}.",
            cloudflare::TOKEN_ENV,
            zone.0,
            cloudflare::TOKEN_ENV
        );
        return super::FAILED;
    };
    let mut curl = match cv_live::Curl::new(cloudflare::HEADERS) {
        Ok(curl) => curl,
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    };
    if let Some(app) = &options.app
        && !app.is_dir()
    {
        eprintln!("cv: --app {} is not a folder", app.display());
        return super::FAILED;
    }
    let reading = cloudflare::read(&zone, &token, &mut curl);
    drop(token);
    let mut evidence = cv_live::cloudflare_judge::judge(&reading);
    let joined = options.app.as_ref().map(|app| join_app(app, &reading));
    if let Some(one) = &joined {
        evidence.add(&cv_rules::joins::FLEXIBLE_UNDER_HSTS, one);
    }
    let drift = options
        .app
        .as_ref()
        .map(|app| cv_live::drift::cloudflare(&cv_rules::Folder::read(app).plans, &reading));
    for one in drift.iter().flatten() {
        evidence.add(&cv_live::drift::CLOUDFLARE_DRIFT, one);
    }
    let reviewed = set_aside::settle(
        options.app.as_deref(),
        &mut evidence,
        &set_aside::Reading {
            account: reading.account(),
            rules: cv_live::cloudflare_rules().collect(),
            stopped: reading.stopped.as_deref(),
        },
    );
    let said = cv_live::cloudflare_judge::token_words(&reading);
    print!(
        "{}",
        cloudflare_listing(&reading, &evidence, &said, &reviewed)
    );
    if let (Some(app), Some(one)) = (&options.app, &joined) {
        println!(
            "\nJoined with {}: {}: {}",
            app.display(),
            one.outcome.name(),
            match &one.outcome {
                Outcome::Joined { found: said, .. } | Outcome::JoinHolds { said, .. } =>
                    said.clone(),
                Outcome::Unknown { why } => why.clone(),
                _ => String::new(),
            }
        );
    }
    print_drift(drift.as_deref());
    print!("{}", reviewed.listing());
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(sv_frameworks::names::LIVE_REPORT_DIR));
    let report = serde_json::json!({
        "tool": "cv",
        "version": env!("CARGO_PKG_VERSION"),
        "commit": env!("CV_GIT_COMMIT"),
        "live": {
            "account": reading.account(),
            "reading": &reading,
            "token_said": said,
            "evidence": &evidence,
            "app": options.app.as_ref().map(|a| a.display().to_string()),
            "joins": joined.as_slice(),
            "drift": drift,
        },
    });
    let pages = pages(
        &format!("The Cloudflare zone {}, read live", zone.0),
        &evidence,
        &reading.unread,
        &reading.stopped,
        &reviewed,
    );
    match write_json(
        &out,
        report,
        pages,
        &format!("the Cloudflare zone {}", zone.0),
    ) {
        Ok(path) => println!("\nWrote {}", path.display()),
        Err(why) => {
            eprintln!("cv: {why}");
            return super::FAILED;
        }
    }
    if options
        .fail_on
        .attention_for(evidence.findings.iter().map(|f| f.severity))
    {
        return super::ATTENTION;
    }
    if reading.stopped.is_some()
        || (options.fail_on.not_assessed
            && (!evidence.not_assessed.is_empty() || !reading.unread.is_empty()))
    {
        return super::NOT_ASSESSED;
    }
    super::CLEAN
}

/// What the terminal says for a Cloudflare zone: the token first, before any finding, then each setting as read.
fn cloudflare_listing(
    reading: &cloudflare::Reading,
    evidence: &Evidence,
    said: &str,
    reviewed: &Reviewed,
) -> String {
    let mut out = format!("cv live cloudflare {}\n", reading.zone);
    out.push_str(&format!(
        "Token: {}. {said}\n",
        reading.token.token.as_str()
    ));
    out.push_str(&format!(
        "Asked Cloudflare {} times, each a GET to {}.\n",
        reading.requests.len(),
        cloudflare::HOST
    ));
    if let Some(why) = &reading.stopped {
        out.push_str(&format!("Stopped: {why}\n"));
    }
    if !reading.settings.values.is_empty() {
        out.push_str("\nAs read:\n");
        for (id, value) in &reading.settings.values {
            out.push_str(&format!(
                "  {id:<26} {}\n",
                cv_live::cloudflare_judge::shown(value)
            ));
        }
    }
    if let Some(rules) = &reading.settings.cache_rules {
        out.push_str(&format!(
            "  {:<26} {} rule(s)\n",
            "cache rules",
            rules.len()
        ));
        for rule in rules {
            out.push_str(&format!(
                "    {}{}: {}\n",
                if rule.description.is_empty() {
                    "(no name)"
                } else {
                    &rule.description
                },
                if rule.enabled { "" } else { " (off)" },
                rule.expression
            ));
        }
    }
    findings_and_credits(&mut out, evidence);
    for u in &reading.unread {
        out.push_str(&format!("  not read       {u}\n"));
    }
    out.push_str(&totals(evidence, reviewed));
    out
}

/// How many of each, as both providers' listings end.
fn totals(evidence: &Evidence, reviewed: &Reviewed) -> String {
    let aside = match reviewed.false_alarms().count() {
        0 => String::new(),
        n => format!(" ({n} more set aside as a false alarm, named below)"),
    };
    format!(
        "\n{} findings{aside}, {} credits (each in part), {} not assessed.\n",
        evidence.findings.len(),
        evidence.verified.len(),
        evidence.not_assessed.len()
    )
}

/// The findings, the credits, and what was not assessed, as both providers' listings show them.
fn findings_and_credits(out: &mut String, evidence: &Evidence) {
    for f in &evidence.findings {
        out.push_str(&format!("\n  finding        {} ({})\n", f.title, f.rule_id));
        out.push_str(&format!("                 {}\n", f.description));
    }
    for v in &evidence.verified {
        out.push_str(&format!(
            "\n  checked in part {} ({})\n",
            v.scope, v.check_id
        ));
    }
    for n in &evidence.not_assessed {
        out.push_str(&format!(
            "\n  not assessed   {} ({}): {}\n",
            n.unit, n.rule_id, n.why
        ));
    }
}

fn exit_code(reading: &Reading, evidence: &Evidence, fail_on: &FailOn) -> u8 {
    if fail_on.attention_for(evidence.findings.iter().map(|f| f.severity)) {
        return super::ATTENTION;
    }
    // A reading that stopped settled nothing, whatever was asked.
    if reading.stopped.is_some()
        || (fail_on.not_assessed
            && (!evidence.not_assessed.is_empty() || !reading.unread.is_empty()))
    {
        return super::NOT_ASSESSED;
    }
    super::CLEAN
}

/// What the terminal says: the token first, before any finding (ADR-157, decision 5), then each setting.
fn listing(reading: &Reading, evidence: &Evidence, reviewed: &Reviewed) -> String {
    let mut out = format!("cv live github {}\n", reading.repository);
    out.push_str(&format!(
        "Token: {} ({}). {}\n",
        reading.token.token.as_str(),
        match reading.token.kind {
            github::TokenKind::Classic => "a classic token",
            github::TokenKind::FineGrained => "a fine-grained token",
            github::TokenKind::Installation => "a GitHub App's token",
            github::TokenKind::Unknown => "a token of a kind cv does not know",
        },
        token_words(reading)
    ));
    out.push_str(&format!(
        "Asked GitHub {} times, each a GET to api.github.com.\n",
        reading.requests.len()
    ));
    if let Some(why) = &reading.stopped {
        out.push_str(&format!("Stopped: {why}\n"));
    }
    findings_and_credits(&mut out, evidence);
    for u in &reading.unread {
        out.push_str(&format!("  not read       {u}\n"));
    }
    out.push_str(&totals(evidence, reviewed));
    out
}

/// Writes GitHub's `report.json` into `out`.
fn write_report(
    out: &Path,
    what: &str,
    reading: &Reading,
    evidence: &Evidence,
    app: Option<&Path>,
    drift: Option<&[cv_rules::outcome::Assessed]>,
    reviewed: &Reviewed,
) -> Result<PathBuf, String> {
    let report = serde_json::json!({
        "tool": "cv",
        "version": env!("CARGO_PKG_VERSION"),
        "commit": env!("CV_GIT_COMMIT"),
        "live": {
            "account": reading.account(),
            "reading": reading,
            "token_said": token_words(reading),
            "evidence": evidence,
            "app": app.map(|a| a.display().to_string()),
            "drift": drift,
        },
    });
    write_json(
        out,
        report,
        pages(what, evidence, &reading.unread, &reading.stopped, reviewed),
        &format!("the GitHub repository {}", reading.repository),
    )
}

/// The four pages of a live report (backlog 0735): each setting not assessed, each answer not read, and a reading
/// that stopped, listed with what was not examined.
fn pages<'a>(
    what: &str,
    evidence: &'a Evidence,
    unread: &[String],
    stopped: &Option<String>,
    reviewed: &'a Reviewed,
) -> super::pages::Pages<'a> {
    super::pages::Pages {
        what: what.to_owned(),
        command: "cv live",
        findings: evidence.findings.iter().collect(),
        credits: evidence.verified.iter().collect(),
        not_examined: super::not_assessed(evidence)
            .into_iter()
            .chain(unread.iter().cloned())
            .chain(
                stopped
                    .iter()
                    .map(|why| format!("The reading stopped: {why}")),
            )
            .collect(),
        reviewed,
        sarif: false,
        since: None,
    }
}

/// Writes `report` as `report.json` into `out`, refusing a folder that holds anything else, as `cv check` does, and
/// saying first what changed since the report of `subject` that was there (backlog 0900).
fn write_json(
    out: &Path,
    mut report: serde_json::Value,
    mut pages: super::pages::Pages,
    subject: &str,
) -> Result<PathBuf, String> {
    // In the names `cv check`'s report has them under, and before the comparison with the last report, which reads them.
    for (name, value) in [
        ("set_aside", serde_json::json!(pages.reviewed.set_aside)),
        (
            "reviews_not_counted",
            serde_json::json!(pages.reviewed.not_counted),
        ),
        (
            "reviews_left_to_others",
            serde_json::json!(pages.reviewed.elsewhere),
        ),
    ] {
        report[name] = value;
    }
    pages.since = super::since::compare(out, super::seal::Report::Live, subject, &mut report);
    if let Some(since) = &pages.since {
        print!("{}", since.terminal());
    }
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    let mut files = vec![("report.json", (text + "\n").into_bytes())];
    files.extend(super::pages::write(pages));
    super::write_sealed(out, super::seal::Report::Live, &files)
}

/// Each drift pair, one line apiece: the same, different, or not assessed and why (backlog 0733).
fn print_drift(drift: Option<&[cv_rules::outcome::Assessed]>) {
    let Some(drift) = drift else { return };
    println!("\nDrift against the folder's Terraform plans:");
    for one in drift {
        let said = match &one.outcome {
            Outcome::Joined { found, .. } => format!("differs: {found}"),
            Outcome::JoinHolds { said, .. } => format!("same: {said}"),
            Outcome::Unknown { why } => format!("not assessed: {why}"),
            _ => String::new(),
        };
        println!("  {}, `{}`: {said}", one.unit, one.setting);
    }
}

/// The app's folder read offline, as `cv check` reads it, and joined with the zone (backlog 0733, join 3).
fn join_app(app: &std::path::Path, reading: &cloudflare::Reading) -> cv_rules::outcome::Assessed {
    use cv_live::cloudflare_judge::{Guards, guards};
    use cv_rules::joins::Behind;
    let folder = cv_rules::Folder::read(app);
    let (mode, behind) = match &reading.stopped {
        Some(why) => (None, Behind::NotKnown(why.clone())),
        None => (
            reading.settings.text("ssl"),
            match guards(&reading.settings) {
                Guards::Servers(n) => Behind::Servers(n),
                Guards::Nothing { .. } => Behind::Nothing,
                Guards::Undecided(why) => Behind::NotKnown(why),
                Guards::Unread => {
                    Behind::NotKnown("the zone's DNS records were not read".to_owned())
                }
            },
        ),
    };
    cv_rules::joins::flexible_under_hsts(&folder, &reading.zone, mode, &behind)
}
