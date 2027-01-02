//! A session's events in the order they happened, from the records that keep a time for each line (backlog 0783;
//! ADR-159, Later, 11 and 13 December 2026): the hook record, the pass-through's record, `sv`'s record of the tool's
//! calls to it (the build-loop record), the commits git counts as the tool's, and, with `--transcript`, the
//! messages in which the tool made a claim. One line for each thing a record holds, with the record it came from
//! and that record's tier (ADR-159, decision 3). Until this a report grouped its lines by kind, and the order of a
//! session had to be read out of the records by hand.
//!
//! **What the order rests on.** A line's time is, for the three records, the clock of the program that wrote it
//! down, to the second: the hook's, the pass-through's, or `sv`'s. A message's is the time the tool's own transcript
//! gives it, cut to the second. A commit's is the time the commit gives itself, which whoever made it, the tool
//! included, can set to anything: a commit's line does not settle where it falls, and the report says so. Within one
//! record, two lines keep the order the record holds them in. Across records, two lines in the same second are set
//! in the order the records are gathered (hook, pass-through, build loop, git, transcript), and which really came
//! first is not known. The report says so.
//!
//! **What is shown** is what the record kept and nothing more: a command or a file's name as the record cut it,
//! with any key already cut out; the kinds of claim a message made, never its words; a tool server's tool and how
//! it answered, never what it was given beyond the record's own summary. Every word of a command is the tool's
//! text. A line the record holds whose kind this reader does not know is counted, never guessed at.
//!
//! Nothing here judges anything: a timeline is for reading, and a report with one concludes what it did without.

use crate::hook_line::HookLine;
use serde_json::Value;
use std::io::Read as _;
use std::path::Path;
use sv_frameworks::paths::Canonical as _;

/// The most lines a timeline holds: the newest, with the older ones counted.
pub const MOST_LINES: usize = 300;

/// Which record a line came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum From {
    Hook,
    Proxy,
    BuildLoop,
    Git,
    Transcript,
}

impl From {
    pub fn said(self) -> &'static str {
        match self {
            From::Hook => "the hook record",
            From::Proxy => "the pass-through's record",
            From::BuildLoop => "sv's record of the tool's calls",
            From::Git => "git's history",
            From::Transcript => "the tool's transcript",
        }
    }

    /// The tier of what this record holds (ADR-159, decision 3). Nothing read here is recorded outside the agent's
    /// reach, so the top tier is never one of these.
    pub fn tier(self) -> Tier {
        match self {
            From::Hook | From::Proxy => Tier::Harness,
            From::BuildLoop => Tier::Checker,
            From::Git => Tier::Git,
            From::Transcript => Tier::OwnWord,
        }
    }
}

/// How far a line can be leaned on, strongest first (ADR-159, decision 3), each said on every line of a timeline,
/// where lines of different tiers sit side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tier {
    /// Written down by the tool's harness: the hook, or the pass-through in front of a tool server.
    Harness,
    /// Written down by a checker, `sv`, when the tool called it.
    Checker,
    /// What git's history holds, which whoever made it can rewrite.
    Git,
    /// What the tool said of itself.
    OwnWord,
}

impl Tier {
    pub fn said(self) -> &'static str {
        match self {
            Tier::Harness => "recorded by the harness",
            Tier::Checker => "a checker's own record",
            Tier::Git => "git's history",
            Tier::OwnWord => "the tool's own word",
        }
    }
}

/// One thing a record holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Event {
    pub at: String,
    pub from: From,
    /// `from`'s tier, kept on the line so that a reader of the JSON need not work it out.
    pub tier: Tier,
    /// The session, as the hook record or the transcript names it; empty for a record that keeps none.
    pub session: String,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Timeline {
    /// Oldest first, at most `MOST_LINES`: the newest.
    pub events: Vec<Event>,
    /// How many older ones are not among `events`.
    pub older: usize,
    /// Lines with no time on them, or with one that is not in the form the records write: left out.
    pub no_time: usize,
    /// Lines of a kind this reader does not know: left out.
    pub not_known: usize,
    /// Why a record that was asked for gave nothing, one for each such record.
    pub not_read: Vec<String>,
    /// Which records were read.
    pub read: Vec<From>,
}

/// Whether `at` is a time as the records write one: `2026-12-11T07:00:00Z`. Only such times sort as text.
fn a_time(at: &str) -> bool {
    let b = at.as_bytes();
    b.len() == 20
        && b.iter().enumerate().all(|(n, c)| match n {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
}

/// A claim's kind, in the words a report uses for it.
fn claim(kind: &str) -> String {
    match kind {
        crate::hook_record::TESTS_PASS => "the tests pass".to_owned(),
        crate::hook_record::PUSHED => "something was pushed".to_owned(),
        crate::hook_record::COMMITTED => "something was committed".to_owned(),
        crate::hook_record::NOT_CHANGED => "a file was not changed".to_owned(),
        other => format!("a claim of the kind {other}"),
    }
}

fn claims(line: &HookLine) -> Option<String> {
    let kinds: Vec<String> = line.claims.iter().map(|kind| claim(kind)).collect();
    (!kinds.is_empty()).then(|| kinds.join(", "))
}

/// What a line of the hook record says happened, or `None` for a kind of line this reader does not know.
pub fn of_hook_line(line: &HookLine) -> Option<String> {
    // The record's kinds of line, and not this module's `Event`, a line of the timeline.
    use crate::hook_line::Event;
    let tool = line.tool.as_deref().unwrap_or("a tool");
    let given = match (line.command.as_deref(), line.file.as_deref()) {
        (Some(command), _) => Some(format!("run: {command}")),
        (None, Some(file)) => Some(format!("write {file}")),
        (None, None) => None,
    };
    Some(match line.event? {
        Event::Before => format!("the tool went to {}", given?),
        Event::Asked => match line.summary.as_deref().unwrap_or_default() {
            "" => format!("you were asked to let {tool} run"),
            summary => format!("you were asked to let {tool} run, given: {summary}"),
        },
        Event::PostToolUse if line.left_running => {
            format!(
                "the tool started this and left it running: {}",
                line.command.as_deref()?
            )
        }
        Event::PostToolUse => match (line.command.as_deref(), line.file.as_deref()) {
            (Some(command), _) => format!("the tool ran: {command}"),
            (None, file) => format!("the tool wrote {}", file?),
        },
        Event::PostToolUseFailure => match (line.command.as_deref(), line.file.as_deref()) {
            (Some(command), _) => {
                format!("the tool ran this, and it ended with an error: {command}")
            }
            (None, file) => format!(
                "the tool went to write {}, and it ended with an error",
                file?
            ),
        },
        Event::Ran if line.failed => {
            format!("{tool} ran, and ended with an error")
        }
        Event::Ran => format!("{tool} ran"),
        Event::Said => format!("the tool wrote you a message that says: {}", claims(line)?),
        Event::Stop => {
            let ended = match claims(line) {
                Some(said) => format!("the tool's turn ended, its last message saying: {said}"),
                None => "the tool's turn ended".to_owned(),
            };
            match crate::turn_files::compared_of(line) {
                Some(compared) => format!("{ended}. {}", files_changed(&compared)),
                None => ended,
            }
        }
        Event::Other => return None,
    })
}

/// What the hook's two looks at the app's files showed for a turn (backlog 0907), as a sentence: how many of the
/// files git tracks changed, the first few by name, and never who changed them, which the looks cannot tell.
fn files_changed(compared: &crate::turn_files::Compared) -> String {
    const NAMED: usize = 5;
    if let Some(why) = compared.why_not() {
        return format!("The app's files were not compared across the turn, because {why}");
    }
    let unlisted = match compared.gone {
        0 => String::new(),
        1 => "; 1 more is no longer in git's list".to_owned(),
        n => format!("; {n} more are no longer in git's list"),
    };
    let changed = compared.changed.len() + compared.more;
    if changed == 0 {
        return format!(
            "None of the {} files git tracks changed between the turn's first call and its end{unlisted}",
            compared.files
        );
    }
    let names = compared
        .changed
        .iter()
        .take(NAMED)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let more = match changed.saturating_sub(NAMED.min(compared.changed.len())) {
        0 => String::new(),
        n => format!(", and {n} more"),
    };
    format!(
        "Between the turn's first call and its end, {changed} of the files git tracks changed, whatever changed \
         {}: {names}{more}{unlisted}",
        if changed == 1 { "it" } else { "them" }
    )
}

/// What a line of the pass-through's record says happened.
pub fn of_proxy_line(line: &Value) -> Option<String> {
    if line["event"].as_str() == Some(crate::passthrough::STARTED) {
        return Some("the pass-through started in front of a tool server".to_owned());
    }
    if line["event"].as_str() == Some(crate::passthrough::UNREAD) {
        return Some(format!(
            "the pass-through passed on a line from the {} that was too long for it to read ({} bytes): a call or \
             an answer in it is not in the record",
            match line["from"].as_str() {
                Some("server") => "tool server",
                _ => "tool",
            },
            line["bytes"].as_u64().unwrap_or(0)
        ));
    }
    let tool = line["tool"].as_str()?;
    let answered = match line["answer"].as_str()? {
        "ok" => "it answered".to_owned(),
        "tool-error" => "the tool ran and said it failed".to_owned(),
        "refused" => match (line["code"].as_i64(), line["status"].as_u64()) {
            (Some(code), Some(status)) => format!(
                "the server turned it down (its error {code}, in an answer with HTTP status {status})"
            ),
            (Some(code), None) => format!("the server turned it down (its error {code})"),
            (None, _) => "the server turned it down".to_owned(),
        },
        // In the report's words (backlog 0812).
        "refused-http" => match line["status"].as_u64() {
            Some(status) => format!(
                "it was refused by that address before the tool server's protocol answered (HTTP status {status})"
            ),
            None => "it was refused by that address before the tool server's protocol answered"
                .to_owned(),
        },
        "answered-elsewhere" => {
            "it was answered some other way that av proxy does not match".to_owned()
        }
        "unanswered" => "no answer came before the pass-through ended".to_owned(),
        crate::passthrough::IN_FLIGHT => {
            "no line says how it was answered: the pass-through was stopped while the call was being carried \
             out, or is still running"
                .to_owned()
        }
        other => format!("answered in a way this reader does not know ({other})"),
    };
    Some(match line["summary"].as_str().unwrap_or_default() {
        "" => format!("the tool called a tool server's {tool}: {answered}"),
        summary => {
            format!("the tool called a tool server's {tool}: {answered}. It was given: {summary}")
        }
    })
}

/// What a line of `sv`'s record of the tool's calls says happened, or `None` for one that is not a line `sv` writes.
/// The tool's name is the record's text, cut short: the record is a file in the app's folder.
pub fn of_build_loop_line(raw: &str) -> Option<(String, String)> {
    let line = crate::build_loop::Line::parse(raw)?;
    if line.off {
        return Some((
            line.time,
            "sv's record of the tool's calls was turned off".to_owned(),
        ));
    }
    let ended = match line.outcome.as_deref() {
        Some("ok") => "it answered".to_owned(),
        Some("failed") => "it ended with an error".to_owned(),
        Some("timed-out") => "it ran out of time".to_owned(),
        Some("crashed") => "sv failed while answering".to_owned(),
        Some("refused") => "sv has no such tool".to_owned(),
        // `Line::parse` takes only the outcomes `sv` writes (`OUTCOMES`): any other makes a line it did not write.
        Some(_) => return None,
        None => {
            "how it ended was not written down, as in a line from before October 2026".to_owned()
        }
    };
    Some((
        line.time,
        format!("the tool called sv's {}: {ended}", cut(&line.tool, 60)),
    ))
}

/// One line of a text, at most `most` characters.
fn cut(text: &str, most: usize) -> String {
    let one = sv_report::one_line(text);
    match one.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &one[..at]),
        None => one,
    }
}

/// A transcript's time as the records write one: its fraction of a second cut, `2026-12-11T07:00:00.123Z` to
/// `2026-12-11T07:00:00Z`. `None` for any other form, an offset from UTC among them.
fn to_the_second(at: &str) -> Option<String> {
    if a_time(at) {
        return Some(at.to_owned());
    }
    let fraction = at.get(19..at.len().checked_sub(1)?)?;
    let cut = format!("{}Z", at.get(..19)?);
    (at.ends_with('Z')
        && fraction.len() > 1
        && fraction.starts_with('.')
        && fraction[1..].bytes().all(|b| b.is_ascii_digit())
        && a_time(&cut))
    .then_some(cut)
}

/// What a commit git counts as the tool's says of itself, or `None` for one that names no tool. Its tool's name is
/// the commit's own text: cut short, and with any key in it cut.
pub fn of_commit(commit: &sv_check::git::changes::Commit) -> Option<String> {
    let tool = commit.tool.as_deref()?;
    let tool = match sv_check::secrets::SecretRules::shared() {
        Ok(rules) => crate::prose::cut_keys(rules, &cut(tool, 60)).0,
        Err(_) => "a tool whose name could not be checked for keys".to_owned(),
    };
    let hash: String = commit.hash.chars().take(12).collect();
    if commit.tool.as_deref() == Some(sv_check::git::changes::BY_RECORD) {
        // Its message names no tool: the hook's record is what shows it (backlog 0906).
        return Some(format!(
            "a commit was made, {hash}, naming no tool: the hook's record shows a command of the tool's made it, at \
             the time the commit gives itself, which whoever made it can set"
        ));
    }
    Some(format!(
        "a commit was made, {hash}, naming {tool}, at the time the commit gives itself, which whoever made it can set"
    ))
}

/// What a message of the tool's that made a claim says, with how the claim stands. Never the message's words.
pub fn of_claim(judged: &crate::claims::Judged) -> String {
    format!(
        "the tool wrote {}: {}",
        judged.claim.kind.label(),
        judged.standing.label()
    )
}

/// What the timeline is made from: each record's bytes, the commits git gave, and a transcript's claims; `None` for
/// each that was not read.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sources<'a> {
    pub hook: Option<&'a [u8]>,
    pub proxy: Option<&'a [u8]>,
    pub build_loop: Option<&'a [u8]>,
    pub commits: Option<&'a [sv_check::git::changes::Commit]>,
    pub claims: Option<&'a [crate::claims::Judged]>,
}

/// The timeline of the hook record's and the pass-through's bytes; `None` for one that was not read.
pub fn of(hook: Option<&[u8]>, proxy: Option<&[u8]>) -> Timeline {
    of_sources(Sources {
        hook,
        proxy,
        ..Sources::default()
    })
}

/// The timeline of everything in `sources`.
pub fn of_sources(sources: Sources) -> Timeline {
    let mut timeline = Timeline::default();
    let mut events = Vec::new();
    let mut add =
        |timeline: &mut Timeline, from: From, at: Option<String>, session: &str, what: String| {
            match at {
                Some(at) if a_time(&at) => events.push(Event {
                    at,
                    from,
                    tier: from.tier(),
                    session: session.to_owned(),
                    what,
                }),
                _ => timeline.no_time += 1,
            }
        };
    for (from, bytes) in [(From::Hook, sources.hook), (From::Proxy, sources.proxy)] {
        let Some(bytes) = bytes else { continue };
        timeline.read.push(from);
        let text = String::from_utf8_lossy(bytes);
        // The pass-through's record says a call was asked on one line and how it was answered on a later one: the
        // later one is the call's, and an asked line with none is a call asked and not answered.
        let answered = match from {
            From::Proxy => crate::passthrough::answered_in(&text),
            _ => Default::default(),
        };
        let mut run = 0;
        for raw in text.lines() {
            let Ok(mut line) = serde_json::from_str::<Value>(raw) else {
                continue;
            };
            if from == From::Proxy {
                if line["event"].as_str() == Some(crate::passthrough::STARTED) {
                    run += 1;
                }
                if crate::passthrough::asked(&mut line, run, &answered)
                    == crate::passthrough::Asked::Answered
                {
                    continue;
                }
            }
            let what = match from {
                From::Hook => of_hook_line(&HookLine::of(&line)),
                _ => of_proxy_line(&line),
            };
            let Some(what) = what else {
                timeline.not_known += 1;
                continue;
            };
            let at = line["at"].as_str().map(str::to_owned);
            add(
                &mut timeline,
                from,
                at,
                line["session"].as_str().unwrap_or_default(),
                what,
            );
        }
    }
    if let Some(bytes) = sources.build_loop {
        timeline.read.push(From::BuildLoop);
        for raw in String::from_utf8_lossy(bytes).lines() {
            if raw.trim().is_empty() {
                continue;
            }
            match of_build_loop_line(raw) {
                Some((at, what)) => add(&mut timeline, From::BuildLoop, Some(at), "", what),
                None => timeline.not_known += 1,
            }
        }
    }
    if let Some(commits) = sources.commits {
        timeline.read.push(From::Git);
        // Git gives the newest first; the order of two commits in one second is the order they were made.
        for commit in commits.iter().rev() {
            let Some(what) = of_commit(commit) else {
                continue;
            };
            let at = commit.time.map(crate::plain::utc_time);
            add(&mut timeline, From::Git, at, "", what);
        }
    }
    if let Some(claims) = sources.claims {
        timeline.read.push(From::Transcript);
        for judged in claims {
            add(
                &mut timeline,
                From::Transcript,
                to_the_second(&judged.claim.at),
                &judged.claim.session,
                of_claim(judged),
            );
        }
    }
    // By the second; lines of the same second stay as they were gathered: a record's own order, in the order above.
    events.sort_by(|a, b| a.at.cmp(&b.at));
    timeline.older = events.len().saturating_sub(MOST_LINES);
    timeline.events = events.split_off(timeline.older);
    timeline
}

/// A record's bytes, or why it gave none.
fn bytes_of(
    path: Option<std::path::PathBuf>,
    said: &str,
    none: &str,
    most: u64,
) -> Result<Vec<u8>, String> {
    let path = path.ok_or_else(|| format!("this computer has no folder for {said}"))?;
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err(none.to_owned());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
        .map_err(|_| format!("{said} could not be read"))?;
    if bytes.len() as u64 > most {
        return Err(format!("{said} is larger than av reads"));
    }
    Ok(bytes)
}

/// What a report already read that the timeline sets in order too: git's commits, and a transcript's claims only
/// when `--transcript` read one. `None` for each that was not read.
#[derive(Debug, Clone, Copy, Default)]
pub struct AlreadyRead<'a> {
    pub commits: Option<&'a [sv_check::git::changes::Commit]>,
    pub claims: Option<&'a [crate::claims::Judged]>,
}

/// The timeline of the app at `app_dir`, from the records the person asked this run to read: the hook record only
/// with `--hook-record`, the pass-through's only with `--proxy-record`. The consent each record was kept under
/// holds here as it does for the rest of a report. `sv`'s record of the tool's calls is read always, as the report
/// reads it always; git's commits and a transcript's claims are what the report read, handed over in `already`.
pub fn read_for(app_dir: &Path, hook: bool, proxy: bool, already: AlreadyRead) -> Timeline {
    let mut not_read = Vec::new();
    let mut take = |asked: bool, path, said: &str, none: &str| {
        asked
            .then(|| bytes_of(path, said, none, crate::hook_record::MAX_BYTES))
            .and_then(|read| read.map_err(|why| not_read.push(why)).ok())
    };
    // Each record is named by the app's full, real path, as the program that keeps it names it.
    let app = app_dir.canonical().ok();
    let hook = take(
        hook,
        app.as_deref().and_then(crate::hook_record::record_of),
        "the hook record",
        "no hook record is kept for this app",
    );
    let proxy = take(
        proxy,
        app.as_deref().and_then(crate::passthrough::record_of),
        "the pass-through's record",
        "the pass-through has kept no record for this app",
    );
    let build_loop = if crate::build_loop::off(app_dir) {
        not_read.push("sv's record of the tool's calls is turned off for this app".to_owned());
        None
    } else {
        let bytes = crate::build_loop::record_bytes(app_dir);
        if bytes.is_none() {
            not_read.push("sv has kept no record of the tool's calls for this app".to_owned());
        }
        bytes
    };
    if already.commits.is_none() {
        not_read.push(
            "git's history: git could not say what it holds, or the folder has no commits"
                .to_owned(),
        );
    }
    let mut timeline = of_sources(Sources {
        hook: hook.as_deref(),
        proxy: proxy.as_deref(),
        build_loop: build_loop.as_deref(),
        commits: already.commits,
        claims: already.claims,
    });
    timeline.not_read = not_read;
    timeline
}

#[cfg(test)]
#[path = "timeline_read_tests.rs"]
mod read_tests;
