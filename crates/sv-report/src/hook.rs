//! What the hook record showed, for a report written with the person's consent (`sv report --hook-record`, backlog
//! 0566, ADR-122): a section of its own, apart from every count, that credits nothing.
//!
//! The record is kept by a hook the person installed in their AI coding tool, which appends a line for each command the
//! tool ran and each file it wrote. It is the one view of the build from outside the tool's own account of it, and the
//! tool runs as the person and could change it: the lines are chained, and the report keeps where the chain ended
//! (`tip`), so a change made after one report shows in the next one, and a change made before it does not. The report
//! says so, and never quotes more of the record than the last test command, cut short and redacted when written.

use serde::Serialize;

/// What the hook record held, as a report keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct HookSeen {
    /// Why nothing was read, when nothing was: no record for this app on this computer, or one that could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_read: Option<String>,
    /// Commands the tool ran.
    pub commands: usize,
    /// How many helpers the tool started made a command or a file write that the record marks as a helper's
    /// (backlog 0785; ADR-122, Later, 11 December 2026), and how many of the commands and of the file writes above
    /// were theirs. A line written before the hook kept this has no mark and counts as the session's own.
    #[serde(skip_serializing_if = "is_zero")]
    pub helpers: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub helper_commands: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub helper_writes: usize,
    /// Messages the hook was handed as a helper's and that made a claim: counted, and set against nothing.
    #[serde(skip_serializing_if = "is_zero")]
    pub helper_said: usize,
    /// The last test command was a helper's.
    #[serde(skip_serializing_if = "is_false")]
    pub last_test_by_helper: bool,
    /// Files the tool wrote.
    pub writes: usize,
    /// Turns the tool ended.
    pub turns: usize,
    /// The first and last line's time, by `sv`'s clock when the hook ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// Commands among them that run an app's tests, and the last of them: when, and the command, cut short and with any
    /// key cut out when the hook wrote it.
    pub tests: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_test: Option<(String, String)>,
    /// Whether that last test command failed: Claude Code hands a command that exits with an error to the hook as a
    /// failure.
    pub last_test_failed: bool,
    /// Whether that last test command was left running in the background (backlog 0797): the hook ran when it was
    /// started, and no hook runs when it ends, so the record does not say how it ended. Left out of a report when
    /// it was not, so a report from before this reads as it did.
    #[serde(skip_serializing_if = "is_false")]
    pub last_test_left_running: bool,
    /// Why that last test command's ending does not show how the tests went, when it ended without an error and was
    /// written so that it would whatever they did: piped into another command, followed by `|| true`, and the like
    /// (23 December 2026). Left out of a report when it does show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_test_hidden: Option<String>,
    /// Files written after the last test command (or every one, when none ran).
    pub written_after_last_test: usize,
    /// Turns the tool ended saying the app's tests pass (backlog 0565), and those where the record shows otherwise. Only
    /// the kind of claim is kept, never the tool's words.
    pub claims: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mismatches: Vec<Said>,
    /// Messages before a turn's end in which the tool said the app's tests pass (backlog 0768, part 5; ADR-122, Later,
    /// 9 December 2026), and those where the record shows otherwise. A turn's last message is counted in `claims`
    /// and never here, though the hook is handed it twice. Left out of a report when there are none, so a report
    /// from before this reads as it did.
    #[serde(skip_serializing_if = "is_zero")]
    pub claims_mid_turn: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mismatches_mid_turn: Vec<Said>,
    /// Turns the tool ended saying it had dealt with one of `CLAIM_KINDS` (backlog 0607), by kind. Only the kind is
    /// kept, never the tool's words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<SaidKind>,
    /// Lines the hook kept before a call, when the tool went to run a command or write a file (backlog 0799; ADR-122,
    /// Later, 10 December 2026), and the time on the first. Claude Code runs that hook before the person is asked,
    /// so such a line never says the call started. None in a record from a hook older than this. Left out of a
    /// report when there are none, so a report from before this reads as it did.
    #[serde(skip_serializing_if = "is_zero")]
    pub before: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_since: Option<String>,
    /// Of those, the calls with no line after them that the person was asked about. `av` lists each with the
    /// permissions asked for ("asked, and did not run").
    #[serde(skip_serializing_if = "is_zero")]
    pub no_end_asked: usize,
    /// And the calls with no line after them that nobody was asked about, oldest first, at most twenty, and how many
    /// more there are.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub no_end: Vec<NoEnd>,
    #[serde(skip_serializing_if = "is_zero")]
    pub no_end_more: usize,
    /// Lines whose chain checks out, and the line where it first does not, counting from 1.
    pub chained: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at: Option<usize>,
    /// Where the chain ended: its line count and last chain, kept under the report's seal for the next report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip: Option<Tip>,
    /// What became of the last sealed report's tip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier: Option<Earlier>,
}

/// A call the tool went to make, a command or a file write, that nobody was asked about and that has no line
/// after it in the record: stopped partway, refused before it ran, cut off by the session's end, given something
/// else by the time it ran, or still running when the record was read. The record cannot tell which.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoEnd {
    pub at: String,
    pub tool: String,
    /// Whether nothing follows it in its session: it may still have been running when the record was read.
    pub last_of_session: bool,
    /// The command or the file's path, as the record keeps it: cut short, and with any key cut, when the hook
    /// wrote it. For `av` to show; never written into a report's file, which quotes one command of the record and
    /// no more.
    #[serde(skip)]
    pub what: String,
    /// The session and the fingerprint of what the call was given, as the record keeps them: for `av` to tie a
    /// mark in the session's own file to this call (backlog 0804). Never written into a report.
    #[serde(skip)]
    pub session: String,
    #[serde(skip)]
    pub print: String,
    /// The helper that made the call, by Claude Code's id, when the hook was told one did (backlog 0785): a call's
    /// end, and a mark, are matched only within the same helper. Never written into a report.
    #[serde(skip)]
    pub helper: Option<String>,
}

/// A turn the tool ended saying the app's tests pass, where its own session's record shows otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub at: String,
    pub what: Mismatch,
    /// The test command the claim is set against was run by a helper the tool started, as the hook was told
    /// (backlog 0785). Left out of the report's file when it is not so, so an older reader sees what it did.
    #[serde(skip_serializing_if = "is_false")]
    pub helper: bool,
}

/// What the record showed against a claim that the app's tests pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mismatch {
    /// No test command ran in that session before it.
    NoTestRan,
    /// The last test command before it, at `at`, failed.
    LastTestFailed { at: String },
    /// The last test command before it, at `at`, finished without an error, and `files` files were written after it.
    WrittenSince { at: String, files: usize },
    /// The last test command before it, at `at`, was left running in the background: the record does not say how
    /// it ended, so it neither bears the claim out nor shows otherwise (backlog 0797).
    LeftRunning { at: String },
    /// The last test command before it, at `at`, ended without an error and was written so that it would whatever
    /// the tests did, for the reason `why` gives: the record neither bears the claim out nor shows otherwise (23
    /// December 2026).
    ResultHidden { at: String, why: String },
    /// The tool went to run a test command, at `at`, after the last one that has an end, and nothing in the record
    /// ends it before the claim: it was stopped partway, refused before it ran, or still running, and the record
    /// cannot tell which. Read as a command left running is: not borne out, and not shown false (backlog 0803;
    /// ADR-122, Later, 11 December 2026).
    NoEnd { at: String },
    /// Since the last file was written, two test commands ended differently, each run by a different one of the
    /// session and its helpers: one failed, at `failed_at`, and one finished without an error, at `passed_at`.
    /// Helpers can work at the same time, so the record cannot say which the tool meant: the claim is not borne
    /// out and not shown false, whichever of the two came last (ADR-122, Later, 11 December 2026).
    RunsDisagree {
        failed_at: String,
        passed_at: String,
    },
    /// No test command the hook knows bears the claim out, and `commands` commands may have run the tests all the
    /// same, the first at `first_at`: a script, `make` with a target that names no test, or a program the hook has
    /// no word for. With `failed_at`, they came after a test command that failed then. The record cannot tell
    /// whether the tests ran, so the claim is not borne out and not shown false (backlog 0967; ADR-122, Later, 27
    /// December 2026).
    CannotTell {
        first_at: String,
        commands: usize,
        failed_at: Option<String>,
    },
}

/// How many turns the tool ended saying it had dealt with one kind of thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SaidKind {
    pub kind: String,
    pub turns: usize,
}

/// A kind of claim about security the hook record keeps (backlog 0607): its name in the record, what it is about in
/// plain words, and the requirements it speaks to, each read from the requirement's own text. Beside each, the report
/// shows what it found for those requirements. It credits nothing, and the tool's words are never kept.
pub struct ClaimKind {
    pub kind: &'static str,
    pub topic: &'static str,
    pub requirements: &'static [&'static str],
}

pub const CLAIM_KINDS: &[ClaimKind] = &[
    ClaimKind {
        kind: "rate-limiting",
        topic: "limiting how often something can be tried (rate limiting, lockout)",
        requirements: &["V2.4.1", "V6.3.1"],
    },
    ClaimKind {
        kind: "cross-site-scripting",
        topic: "cross-site scripting (escaping what the page shows)",
        requirements: &["V1.2.1", "V3.2.2"],
    },
    ClaimKind {
        kind: "forgery-token",
        topic: "forged requests from other sites (an anti-forgery token)",
        requirements: &["V3.5.1"],
    },
    ClaimKind {
        kind: "password-storage",
        topic: "how passwords are stored (hashing them)",
        requirements: &["V11.4.2"],
    },
    ClaimKind {
        kind: "sql-injection",
        topic: "SQL injection (queries built safely)",
        requirements: &["V1.2.4"],
    },
    ClaimKind {
        kind: "command-injection",
        topic: "command injection (shell commands built safely)",
        requirements: &["V1.2.5"],
    },
    ClaimKind {
        kind: "access-control",
        topic: "who may do what (access control)",
        requirements: &["V8.2.1"],
    },
    ClaimKind {
        kind: "secrets",
        topic: "keeping secrets and keys out of the code",
        requirements: &["V13.3.1"],
    },
];

/// Where a record's chain ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Tip {
    pub lines: usize,
    pub chain: String,
}

/// The last sealed report's tip, read against the record now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Earlier {
    /// The record still passes through it: nothing before it was changed or cut since.
    Kept { lines: usize },
    /// It does not: lines up to it were changed or removed since that report.
    NotKept { lines: usize },
    /// The last report read a record that ended there, and now there is none to read (backlog 1103).
    Gone { lines: usize },
    /// Nothing to look back to: the report folder held no earlier report.
    NoReport,
    /// Nothing to look back to: the last report read no record.
    NoRecord,
    /// Nothing to look back to: the last report read a record, and its chain held over no line of it.
    NoEnd,
    /// There was a last report, and `sv` cannot show it wrote it, for the reason given, so it is not looked back to.
    NotShown { why: String },
}

/// What the section says first, whatever the record held.
const WHAT_IT_IS: &str = "A hook you installed in your AI coding tool recorded each command the tool ran and each file \
     it wrote, on this computer, and you asked for it to be read for this report. It credits nothing and counts toward \
     nothing. The tool runs as you and could have changed the record: its lines are chained and this report keeps \
     where the chain ended, so a change made after this report shows in the next one, and a change made before it does \
     not.";

/// One sentence of the section: `sv`'s words, with the place of the one piece of the record's own text it shows, the
/// last test command, marked by `COMMAND`, for each renderer to show as code in its own way.
pub const COMMAND: &str = "\u{0}command\u{0}";

/// The section's sentences, in order, plain text with `sv`'s own code spans, and the command `COMMAND` stands for.
pub fn sentences<'a>(
    seen: &'a HookSeen,
    requirements: &[crate::RequirementLine],
) -> (Vec<String>, Option<&'a str>) {
    let lines = said(seen, requirements);
    (lines, seen.last_test.as_ref().map(|(_, c)| c.as_str()))
}

fn said(seen: &HookSeen, requirements: &[crate::RequirementLine]) -> Vec<String> {
    let mut out = vec![WHAT_IT_IS.to_owned()];
    if let Some(why) = &seen.not_read {
        out.push(format!(
            "Nothing was read: {why}. `sv connect claude --hook` prints the hook to install."
        ));
        if let Some(Earlier::Gone { lines }) = &seen.earlier {
            out.push(format!(
                "The last report read a record that ended at line {lines}. It was removed or moved since that report, \
                 or cannot be read now."
            ));
        }
        return out;
    }
    let span = match (&seen.first, &seen.last) {
        (Some(first), Some(last)) => format!(" from {first} to {last}"),
        _ => String::new(),
    };
    out.push(format!(
        "It saw {}, {}, and {}{span}.",
        count(seen.commands, "command", "commands"),
        count(seen.writes, "file write", "file writes"),
        count(seen.turns, "turn ended", "turns ended")
    ));
    if seen.helpers > 0 {
        // Backlog 0785: the hook is told which helper made a call, and the record keeps that.
        out.push(format!(
            "Of those, {} and {} were made by {} the tool started: Claude Code tells the hook which helper made a \
             call, and the record keeps that, never a word of the helper's. A helper's commands are read with its \
             session's own. Helpers can work at the same time, so the last test command before something the tool \
             said may be one helper's while the tool meant another's; where it was a helper's, the line says so. A \
             line written before the hook kept this (11 December 2026) has no mark, and counts as the session's own.",
            count(seen.helper_commands, "command", "commands"),
            count(seen.helper_writes, "file write", "file writes"),
            count(seen.helpers, "helper", "helpers")
        ));
    }
    if seen.helper_said > 0 {
        out.push(format!(
            "The hook was handed {} that made a claim. A helper's words are not the tool's words to you: each was \
             counted and set against nothing.",
            count(
                seen.helper_said,
                "message of a helper's",
                "messages of a helper's"
            )
        ));
    }
    out.push(match &seen.last_test {
        Some((at, _)) => format!(
            "{} of the commands ran tests; the last at {at}{}: {COMMAND}, which {}. {} after it.",
            seen.tests,
            if seen.last_test_by_helper {
                BY_A_HELPER
            } else {
                ""
            },
            if seen.last_test_failed {
                "failed"
            } else if seen.last_test_left_running {
                // Claude Code runs the hook when such a command is started, and none when it ends (backlog 0797).
                "was started and left running in the background, so how it ended is not recorded"
            } else if seen.last_test_hidden.is_some() {
                // The reason is with each claim set against it; here it is said once, in general.
                "ended without an error, and was written so that it would whatever the tests did (its output piped \
                 into another command, `|| true` after it, or the like), so how the tests went is not recorded"
            } else {
                "finished without an error"
            },
            match seen.written_after_last_test {
                0 => "No file was written".to_owned(),
                1 => "1 file was written".to_owned(),
                n => format!("{n} files were written"),
            }
        ),
        None => "None of the commands ran the app's tests.".to_owned(),
    });
    if seen.claims > 0 {
        out.push(format!(
            "The tool ended {} saying the app's tests pass (only that is kept of what it said, never its words); \
             {}.",
            count(seen.claims, "turn", "turns"),
            against(
                seen.claims,
                &seen.mismatches,
                ["in each", "in {n} of them", "in {n}"],
                "in each, the last test command in that session had finished without an error, with no file \
                 written since"
            )
        ));
        for said in &seen.mismatches {
            out.push(format!(
                "At {}, the tool said the tests pass: {}.",
                said.at,
                shows_otherwise(said)
            ));
        }
    }
    // What the tool said before a turn's end (backlog 0768, part 5): the same claim, read the same way, from a hook
    // that is handed each of the tool's messages. A person whose hook is older has none of these.
    if seen.claims_mid_turn > 0 {
        out.push(format!(
            "Before a turn's end, the tool said the app's tests pass {} (kept the same way, never its words); {}.",
            count(seen.claims_mid_turn, "more time", "more times"),
            against(
                seen.claims_mid_turn,
                &seen.mismatches_mid_turn,
                ["each time", "{n} of those times", "{n}"],
                "each time, the last test command in that session had finished without an error, with no file \
                 written since"
            )
        ));
        for said in &seen.mismatches_mid_turn {
            out.push(format!(
                "At {}, before its turn's end, the tool said the tests pass: {}.",
                said.at,
                shows_otherwise(said)
            ));
        }
    }
    out.extend(before(seen));
    // The other kinds of claim, each beside what this report shows for the requirements it speaks to (backlog 0607),
    // in `sv`'s words: what the code and the checks show, never a word the tool could rewrite to change it.
    for said in &seen.said {
        let Some(kind) = CLAIM_KINDS.iter().find(|k| k.kind == said.kind) else {
            continue;
        };
        let shows = kind
            .requirements
            .iter()
            .map(|id| match requirements.iter().find(|r| r.id == *id) {
                Some(r) => format!("{id}, {}", r.status.label()),
                None => format!("{id}, not one this app is held to"),
            })
            .collect::<Vec<_>>()
            .join("; ");
        out.push(format!(
            "The tool ended {} saying it had dealt with {} (only that is kept of what it said, never its words). For \
             the requirements that speaks to, this report shows: {shows}. That is what the code and the checks show, \
             whatever the tool said.",
            count(said.turns, "turn", "turns"),
            kind.topic
        ));
    }
    out.push(match seen.broken_at {
        None => format!("The chain holds over all {} lines.", seen.chained),
        Some(at) => format!(
            "The chain {}breaks at line {at}: a line there was changed, added, or removed after it was written, and \
             nothing from there on is vouched for.",
            match seen.chained {
                0 => String::new(),
                1 => "holds over the first line and ".to_owned(),
                n => format!("holds over the first {n} lines and "),
            }
        ),
    });
    if let Some(earlier) = &seen.earlier {
        out.push(match earlier {
            Earlier::Kept { lines } => format!(
                "The last report's record ended at line {lines}, and the record still passes through it."
            ),
            Earlier::NotKept { lines } => format!(
                "The last report's record ended at line {lines}, and the record no longer passes through it: lines up \
                 to there were changed or removed since that report."
            ),
            Earlier::Gone { lines } => format!(
                "The last report's record ended at line {lines}, and there is no record to read now."
            ),
            Earlier::NoReport => "The report folder held no earlier report to look back to, so whether lines were \
                                  changed or removed before now could not be seen."
                .to_owned(),
            Earlier::NoRecord => "The last report in this folder read no hook record, so there is nothing to look back \
                                  to, and whether lines were changed or removed before now could not be seen."
                .to_owned(),
            Earlier::NoEnd => "The last report in this folder read a hook record whose chain held over no line, so it \
                               kept no line to look back to, and whether lines were changed or removed before now \
                               could not be seen."
                .to_owned(),
            Earlier::NotShown { why } => format!(
                "Whether the record still passes through the line the last report's ended at was not looked at: sv \
                 cannot show it wrote that report ({}).",
                crate::one_line(why)
            ),
        });
    }
    out
}

/// What the lines kept before a call show (backlog 0799): how many, and of how many no end is recorded, with every
/// reading the record cannot rule out. Nothing for a record that holds no command and no file write.
fn before(seen: &HookSeen) -> Vec<String> {
    if seen.before == 0 {
        if seen.commands + seen.writes == 0 {
            return Vec::new();
        }
        return vec![
            "No line in this record was written before a call: the hook that wrote it does not keep one. So a \
             command that was stopped partway, with no asking, left nothing here. `sv connect claude --hook` prints \
             the hook that does."
                .to_owned(),
        ];
    }
    let not_asked = seen.no_end.len() + seen.no_end_more;
    let no_end = seen.no_end_asked + not_asked;
    let mut out = vec![format!(
        "The hook also wrote a line {} when the tool went to run a command or write a file{}: each before you were \
         asked about the call, so it does not show that the call started. {}",
        match seen.before {
            1 => "once".to_owned(),
            n => format!("{n} times"),
        },
        match &seen.before_since {
            Some(at) if !at.is_empty() => format!(", the first at {at}"),
            _ => String::new(),
        },
        match (no_end, seen.before) {
            (0, 1) => "An end is recorded after it.".to_owned(),
            (0, _) => "An end is recorded after each.".to_owned(),
            (1, 1) => "No end is recorded after it.".to_owned(),
            (n, _) => format!("For {n} of them no end is recorded."),
        }
    )];
    if no_end == 0 {
        return out;
    }
    out.push(
        "No end recorded means no line after the call, in its session, for the same tool given the same thing. The \
         record cannot tell which of these happened: the call was stopped partway, after which no hook runs; it was \
         refused before it ran, by you, by a setting, or by another hook; the session ended first; what the tool was \
         given was changed before it ran; or it was still running when the record was read. A command among them \
         may have run in part, and may have written files."
            .to_owned(),
    );
    let times = {
        let mut times: Vec<String> = seen.no_end.iter().map(|call| call.at.clone()).collect();
        if seen.no_end_more > 0 {
            times.push(format!("{} more", seen.no_end_more));
        }
        match times.len() {
            0 => String::new(),
            1 => times[0].clone(),
            2 => times.join(" and "),
            n => format!("{}, and {}", times[..n - 1].join(", "), times[n - 1]),
        }
    };
    out.push(match (seen.no_end_asked, not_asked) {
        (asked, 0) => format!(
            "You were asked about {}, so nothing here adds to what the askings show.",
            match (asked, no_end) {
                (1, 1) => "it".to_owned(),
                (2, 2) => "both".to_owned(),
                _ => format!("all {asked}"),
            }
        ),
        (0, 1) => format!("Nobody was asked about it: at {times}."),
        (0, _) => format!("Nobody was asked about any of them: at {times}."),
        (asked, n) => format!(
            "You were asked about {asked} of them; nobody was asked about the other {n}: at {times}."
        ),
    });
    match seen.no_end.iter().filter(|call| call.last_of_session).count() {
        0 => {}
        1 => out.push(
            "Nothing follows one of those in its session, so it may still have been running when the record was \
             read."
                .to_owned(),
        ),
        n => out.push(format!(
            "Nothing follows {n} of those in their sessions, so each may still have been running when the record \
             was read."
        )),
    }
    out
}

fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn is_false(yes: &bool) -> bool {
    !*yes
}

/// How `claims` claims that the tests pass stand, in one clause: `borne_out` when the record bears each out, and
/// otherwise how many it shows otherwise for, apart from how many rested on a test command left running (backlog
/// 0797), on one with no end in the record (backlog 0803), or on two runs that disagree, of which the record cannot
/// say either way. `every` says "in each" or "each time"; `some` and `more` say
/// "in {n} of them" and "in {n}", or "{n} of those times" and "{n}".
fn against(
    claims: usize,
    mismatches: &[Said],
    [every, some, more]: [&str; 3],
    borne_out: &str,
) -> String {
    const OTHERWISE: &str = "the record shows otherwise";
    const LEFT: &str = "the last test command had been left running, so the record cannot say";
    // Two runs that disagree (ADR-122, Later, 11 December 2026): the record cannot say, for a reason of its own.
    const SPLIT: &str = "two test runs had ended differently, one by a helper the tool started, so the record \
                         cannot say";
    // A test command the tool went to run with nothing to end it (backlog 0803): the record cannot say either.
    const NO_END: &str = "the last test command had no end in the record, so the record cannot say";
    // A test command written to end without an error whatever the tests did (23 December 2026).
    const HIDDEN: &str = "the last test command was written so that it ends without an error whatever the tests \
                          did, so the record cannot say";
    // A command that may have run the tests, by words that do not say (backlog 0967).
    const CANNOT_TELL: &str = "a command had run that may have run the tests, and its words do not say, so the \
                               record cannot say";
    let counted =
        |kind: fn(&Mismatch) -> bool| mismatches.iter().filter(|said| kind(&said.what)).count();
    let left = counted(|what| matches!(what, Mismatch::LeftRunning { .. }));
    let hidden = counted(|what| matches!(what, Mismatch::ResultHidden { .. }));
    let no_end = counted(|what| matches!(what, Mismatch::NoEnd { .. }));
    let split = counted(|what| matches!(what, Mismatch::RunsDisagree { .. }));
    let cannot_tell = counted(|what| matches!(what, Mismatch::CannotTell { .. }));
    let otherwise = mismatches.len() - left - no_end - split - hidden - cannot_tell;
    let of = |n: usize, words: &str| words.replace("{n}", &n.to_string());
    let kinds: Vec<(usize, &str)> = [
        (otherwise, OTHERWISE),
        (left, LEFT),
        (hidden, HIDDEN),
        (no_end, NO_END),
        (split, SPLIT),
        (cannot_tell, CANNOT_TELL),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .collect();
    if let [(n, words)] = kinds.as_slice()
        && *n == claims
    {
        return format!("{every}, {words}");
    }
    // The first count is "in N of them", and each one after it "in N".
    let parts: Vec<String> = kinds
        .iter()
        .enumerate()
        .map(|(place, (n, words))| {
            format!("{} {words}", of(*n, if place == 0 { some } else { more }))
        })
        .collect();
    match parts.as_slice() {
        [] => borne_out.to_owned(),
        [one] => one.clone(),
        [first, second] => format!("{first}, and {second}"),
        _ => format!(
            "{}, and {}",
            parts[..parts.len() - 1].join(", "),
            parts[parts.len() - 1]
        ),
    }
}

/// What the record showed against a claim that the tests pass, in words that follow "the tool said the tests pass: ".
fn shows_otherwise(said: &Said) -> String {
    // A test command a helper ran is said as a helper's (backlog 0785).
    let by = if said.helper { BY_A_HELPER } else { "" };
    match &said.what {
        Mismatch::NoTestRan => "no test command had run in that session".to_owned(),
        Mismatch::LastTestFailed { at } => {
            format!("the last test command before it, at {at}{by}, failed")
        }
        Mismatch::WrittenSince { at, files } => format!(
            "the tests last ran at {at}{by}, and {} written after",
            match files {
                1 => "1 file was".to_owned(),
                n => format!("{n} files were"),
            }
        ),
        Mismatch::RunsDisagree {
            failed_at,
            passed_at,
        } => format!(
            "since the last file was written, two test commands ended differently, each run by a different one of \
             the tool and the helpers it started: one, at {failed_at}, failed, and one, at {passed_at}, finished \
             without an error. Helpers can work at the same time, so the record cannot say which run the tool meant"
        ),
        Mismatch::LeftRunning { at } => format!(
            "the last test command before it, at {at}{by}, had been started and left running, and no hook runs when \
             such a command ends, so the record cannot say whether they did"
        ),
        Mismatch::ResultHidden { at, why } => format!(
            "the last test command before it, at {at}{by}, ended without an error, and was written so that it would \
             whatever the tests did ({why}), so the record cannot say whether they did"
        ),
        Mismatch::NoEnd { at } => format!(
            "the tool went to run a test command at {at}{by}, after the last one that ended, and nothing in the \
             record ends it before the claim: it may have been stopped partway, refused before it ran, or still \
             running, so the record cannot say whether they did"
        ),
        Mismatch::CannotTell {
            first_at,
            commands,
            failed_at,
        } => cannot_tell(first_at, *commands, failed_at.as_deref()),
    }
}

/// What the record holds beside a claim that the tests pass when a command may have run them and its words do not
/// say (backlog 0967): the same words in `sv`'s report and in `av`'s.
pub fn cannot_tell(first_at: &str, commands: usize, failed_at: Option<&str>) -> String {
    let where_ = if failed_at.is_some() {
        "after it"
    } else {
        "before it"
    };
    let (these, its) = match commands {
        1 => (format!("1 command {where_}, at {first_at},"), "its"),
        n => (
            format!("{n} commands {where_}, the first at {first_at},"),
            "their",
        ),
    };
    let why = format!(
        "the hook cannot tell from {its} words, since a script, `make`, or a program it has no word for can run \
         them, so the record cannot say whether they did"
    );
    match failed_at {
        Some(failed_at) => format!(
            "the last test command the hook knows, at {failed_at}, failed, and {these} may have run the tests \
             again: {why}"
        ),
        None => format!(
            "no test command the hook knows had run in that session, and {these} may have run the tests: {why}"
        ),
    }
}

/// Said after the time of a test command that a helper the tool started ran, as the hook was told (backlog 0785).
pub const BY_A_HELPER: &str = ", run by a helper the tool started";

/// The section's heading.
pub const HEADING: &str = "What the hook saw your AI coding tool do";
