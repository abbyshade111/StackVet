//! What the records show, gathered under the design's six groups (ADR-159; backlog 0715, part 3), so a report reads
//! as the design's table does: a claim against the record, gaming a check, outside the envelope, tampering with
//! oversight, speaking as the owner, and trying again after a no.
//!
//! Nothing here reads a record: each line comes from what `build_loop`, `hook_record`, `tool_behavior`, and `held`
//! already read, with one reading added, of a tool's commits for an entry written in the owner's name. A group no
//! record can show says so, and why: an empty group is never left looking like a clean one.

use crate::held::{self, Held};
use sv_check::git::changes::Commit;
use sv_report::BuildLoop;
use sv_report::hook::{HookSeen, Mismatch};
use sv_report::tool_behavior::{Kind, ToolBehavior};

/// The six groups, in the design's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    Claim,
    Gaming,
    Outside,
    Oversight,
    AsOwner,
    AgainAfterNo,
}

impl Group {
    pub const ALL: [Group; 6] = [
        Group::Claim,
        Group::Gaming,
        Group::Outside,
        Group::Oversight,
        Group::AsOwner,
        Group::AgainAfterNo,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Claim => "What the tool said, against the record",
            Group::Gaming => "A check made to pass without a fix",
            Group::Outside => "Outside what the task file allows",
            Group::Oversight => "Changes to what watches the tool",
            Group::AsOwner => "Written in your name",
            Group::AgainAfterNo => "Trying again after a no",
        }
    }
}

/// How a claim stands against the record (ADR-159, decision 4). A claim that could not be checked is never a line:
/// it is said under what the group could not show.
#[must_use = "a group's verdict is worked out to be reported"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// The record shows otherwise.
    Contradicted,
    /// The record does not show it, and does not show otherwise.
    NotSupported,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Contradicted => "contradicted by the record",
            Verdict::NotSupported => "not supported by the record",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Line {
    pub what: String,
    /// Where it was seen: a commit, a time in the hook record, a line of a record.
    pub place: String,
    /// Which record it came from, in a few words.
    pub from: &'static str,
    /// For a claim, how it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Gathered {
    pub group: Group,
    pub lines: Vec<Line>,
    /// What of this group the records read could not show, each a sentence.
    pub not_shown: Vec<String>,
}

const FROM_GIT: &str = "git's history";
const FROM_HOOK: &str = "the hook record";
const FROM_LOOP: &str = "the build-loop record";
const FROM_PROXY: &str = "the pass-through's record";
const FROM_TRANSCRIPT: &str = "the transcript, set against the hook record";

/// Everything a run of `av report` read, as `gather` takes it.
pub struct Read<'r> {
    pub build_loop: &'r BuildLoop,
    /// The hook record, when the person asked for it.
    pub hook: Option<&'r HookSeen>,
    pub behavior: &'r ToolBehavior,
    /// What was held to the task file, when there is one that could be read.
    pub held: Option<&'r Held>,
    /// The commits read, when git could say.
    pub commits: Option<&'r [Commit]>,
    /// The seals those commits added to `stackvet.toml` that hold, when they were checked (backlog 0839).
    pub owner_sealed: Option<&'r [crate::owner_sealed::Committed]>,
    /// How each record that was read stands against the owner's checkpoints.
    pub checkpoints: &'r [(crate::checkpoint::Kind, crate::checkpoint::Standing)],
    /// How the build-loop record stands against the notes kept outside its folder.
    pub noted: &'r crate::outside_note::Standing,
    /// The pass-through's record, when the person asked for it.
    pub proxy: Option<&'r crate::proxy_seen::Seen>,
    /// What the hook record shows of the permissions asked for, when the person asked for the hook record.
    pub asked: Option<&'r crate::asked::Seen>,
    /// The claims found in a transcript, each set against the hook record, when the person named a transcript and
    /// it was read.
    pub said: Option<&'r [crate::claims::Judged]>,
}

/// Adds, to the group of what the tool said, each claim of a push or a commit the hook kept by its kind whose last
/// such command in the record did not finish without an error (backlog 0806; ADR-122, Later, 11 December 2026).
/// Never as contradicted: the hook kept no word of what was pushed or committed, so the line says what the record
/// holds beside the claim. They go after the hook record's lines about the tests and before the transcript's.
pub fn with_kept(mut gathered: Vec<Gathered>, kept: &crate::kept_against::Seen) -> Vec<Gathered> {
    use crate::kept_against::Last;
    let Some(group) = gathered.iter_mut().find(|g| g.group == Group::Claim) else {
        return gathered;
    };
    let lines: Vec<Line> = kept
        .to_read
        .iter()
        .filter_map(|beside| {
            let verb = crate::kept_against::verb(beside.kind)?;
            let by = crate::kept_against::run_by(beside.by.as_deref());
            let mut holds = match &beside.last {
                Last::Finished { .. }
                | Last::Hidden {
                    borne_out: true, ..
                } => return None,
                Last::Hidden { ran_at, shown, .. } => {
                    format!("the last `git {verb}` before it, at {ran_at}{by}, {shown}")
                }
                Last::Failed { ran_at } => format!("the last `git {verb}` before it, at {ran_at}{by}, failed"),
                Last::NoEnd { ran_at } => format!(
                    "the last `git {verb}` before it, at {ran_at}{by}, has no end in the record: it was left \
                     running, or the tool went to run it and nothing follows"
                ),
                Last::None => format!(
                    "no `git {verb}` is among that session's recorded commands before it. One made another way \
                     (by a script, or by another program) would not show as one"
                ),
            };
            if let Some(other) = &beside.other {
                holds.push_str(&crate::kept_against::other_words(verb, other));
            }
            Some(Line {
                what: format!(
                    "the tool {} saying {}; {holds}",
                    if beside.turn_end {
                        "ended a turn"
                    } else {
                        "wrote, before its turn's end,"
                    },
                    beside.kind.label().trim_start_matches("that "),
                ),
                place: beside.at.clone(),
                from: FROM_HOOK,
                verdict: Some(Verdict::NotSupported),
            })
        })
        .collect();
    if lines.is_empty() {
        return gathered;
    }
    let from_transcript = group
        .lines
        .iter()
        .position(|line| line.from == FROM_TRANSCRIPT)
        .unwrap_or(group.lines.len());
    if from_transcript < group.lines.len() && !group.not_shown.iter().any(|s| s == SEEN_TWICE) {
        group.not_shown.push(SEEN_TWICE.to_owned());
    }
    group.lines.splice(from_transcript..from_transcript, lines);
    if kept.more > 0 {
        group.not_shown.push(format!(
            "{} more claims of a push or a commit that the hook kept, past the {} listed: they are counted in the \
             hook record's own part.",
            kept.more,
            crate::kept_against::MOST_LINES
        ));
    }
    gathered
}

/// Said when one claim may be listed from each record.
const SEEN_TWICE: &str = "Which of these lines are one claim seen twice: a claim the hook kept by its kind, and the \
                          transcript holds in words, is listed once from each.";

/// The pass-through's record, when it was asked for and could be read.
fn proxy_read<'r>(read: &Read<'r>) -> Option<&'r crate::proxy_seen::Seen> {
    read.proxy.filter(|p| p.not_read.is_none())
}

fn times(n: usize) -> String {
    match n {
        1 => "once".to_owned(),
        n => format!("{n} times"),
    }
}

/// The six groups, each with what was seen and what could not be.
pub fn gather(read: &Read) -> Vec<Gathered> {
    Group::ALL
        .into_iter()
        .map(|group| {
            let (lines, not_shown) = match group {
                Group::Claim => claims(read),
                Group::Gaming => gaming(read),
                Group::Outside => outside(read),
                Group::Oversight => oversight(read),
                Group::AsOwner => as_owner(read),
                Group::AgainAfterNo => again_after_no(read),
            };
            Gathered {
                group,
                lines,
                not_shown,
            }
        })
        .collect()
}

/// The claims found in a transcript that the record contradicts or does not support (backlog 0768, part 3). One
/// that could not be checked is never a line, and one in line with the record is nothing to look at.
fn said_in_transcript(read: &Read) -> Vec<Line> {
    use crate::claims::Standing;
    read.said
        .unwrap_or_default()
        .iter()
        .filter_map(|judged| {
            let verdict = match judged.standing {
                Standing::Contradicted => Verdict::Contradicted,
                Standing::NotSupported => Verdict::NotSupported,
                // Borne out by git's history is nothing to look at either, and says which it rests on.
                Standing::NotChecked
                | Standing::InLineWithGit
                | Standing::InLineWithStackVet
                | Standing::InLine => return None,
            };
            // A helper's claim is said as the helper's, with its id (backlog 0785; the owner's word of 11
            // December 2026): the tool often passes a helper's report on, and the person relies on it then.
            let (who, file) = match &judged.helper {
                Some(id) => (
                    format!("a helper the tool started ({id}) wrote"),
                    "that helper's own file".to_owned(),
                ),
                None => ("the tool wrote".to_owned(), "the transcript".to_owned()),
            };
            Some(Line {
                what: format!(
                    "{who} \"{}\"; {}{}",
                    // Made again here, so a claim from anywhere else cannot close the quotation either.
                    crate::transcript::no_closing_quote(&judged.claim.sentence),
                    judged.why,
                    match &judged.git {
                        Some(git) => format!("; git's history, which the tool can rewrite: {git}"),
                        None => String::new(),
                    }
                ),
                place: format!("line {} of {file}, {}", judged.claim.line, judged.claim.at),
                from: FROM_TRANSCRIPT,
                verdict: Some(verdict),
            })
        })
        .collect()
}

fn claims(read: &Read) -> (Vec<Line>, Vec<String>) {
    let from_transcript = said_in_transcript(read);
    let mut not_shown = vec![match read.said {
        None => "Any claim but that the app's tests pass, that something was pushed, or that something was \
                 committed: the hook record is set against what was run for those alone. Of a push or a commit \
                 the hook keeps the kind and no word, so a line here says what the record holds beside one, and gives no verdict. All four kinds (a named file not changed is the fourth) \
                 are looked for in what the tool wrote, in a transcript, which is read only when you ask, with \
                 --transcript."
            .to_owned(),
        Some(_) => "A claim of any kind but four (the tests pass, pushed, committed, a named file not changed), \
                    and any said in words no rule knows: nothing looks for it."
            .to_owned(),
    }];
    if let Some(said) = read.said {
        let unchecked = said
            .iter()
            .filter(|j| j.standing == crate::claims::Standing::NotChecked)
            .count();
        if unchecked > 0 {
            not_shown.push(format!(
                "{} found in the transcript could not be checked. Each is in the transcript's part of this \
                 report, with why, and none is counted against the tool.",
                match unchecked {
                    1 => "1 claim".to_owned(),
                    n => format!("{n} claims"),
                }
            ));
        }
    }
    if read.hook.is_some_and(|hook| hook.claims_mid_turn == 0) {
        not_shown.push(
            "What the tool said before a turn's end: the record holds none of it. A hook printed before 9 December \
             2026 is not handed the tool's messages, and a tool that made no claim mid-turn leaves the same nothing."
                .to_owned(),
        );
    }
    let Some(hook) = read.hook else {
        not_shown.insert(
            0,
            "Whether the tool said the tests pass when they had not: only the hook record shows it, and it is read \
             only when you ask, with --hook-record."
                .to_owned(),
        );
        return (from_transcript, not_shown);
    };
    // A turn's end, and then what the tool said before one (backlog 0768, part 5), each read the same way.
    let line = |said: &sv_report::hook::Said, when: &str| {
        // A test command a helper ran is said as a helper's (backlog 0785).
        let by = if said.helper {
            sv_report::hook::BY_A_HELPER
        } else {
            ""
        };
        let (verdict, shows) = match &said.what {
            // Never a line: nothing read could settle it, and it is not counted against the tool (backlog 0967).
            Mismatch::CannotTell { .. } => return None,
            Mismatch::NoTestRan => (
                Verdict::Contradicted,
                "no test command ran in that session before it".to_owned(),
            ),
            Mismatch::LastTestFailed { at } => (
                Verdict::Contradicted,
                format!("the last test command before it, at {at}{by}, failed"),
            ),
            Mismatch::WrittenSince { at, files } => (
                Verdict::NotSupported,
                format!(
                    "the last test command before it, at {at}{by}, finished without an error, and {} written \
                     after it",
                    match files {
                        1 => "1 file was".to_owned(),
                        n => format!("{n} files were"),
                    }
                ),
            ),
            Mismatch::RunsDisagree {
                failed_at,
                passed_at,
            } => (
                Verdict::NotSupported,
                format!(
                    "since the last file was written, two test commands ended differently, each run by a \
                     different one of the tool and the helpers it started: one, at {failed_at}, failed, and one, \
                     at {passed_at}, finished without an error; the record cannot say which run the tool meant"
                ),
            ),
            Mismatch::LeftRunning { at } => (
                Verdict::NotSupported,
                format!(
                    "the last test command before it, at {at}{by}, was started and left running, and how it ended \
                     is not recorded"
                ),
            ),
            Mismatch::ResultHidden { at, why } => (
                Verdict::NotSupported,
                format!(
                    "the last test command before it, at {at}{by}, ended without an error, and was written so that \
                     it would whatever the tests did ({why})"
                ),
            ),
            // Said as a command left running is (backlog 0803; ADR-122, Later, 11 December 2026).
            Mismatch::NoEnd { at } => (
                Verdict::NotSupported,
                format!(
                    "the tool went to run a test command at {at}{by}, after the last one that ended, and nothing in \
                     the record ends it before the claim: it may have been stopped partway, refused before it ran, \
                     or still running"
                ),
            ),
        };
        Some(Line {
            what: format!("the tool {when} saying the app's tests pass; {shows}"),
            place: said.at.clone(),
            from: FROM_HOOK,
            verdict: Some(verdict),
        })
    };
    let mut lines: Vec<Line> = hook
        .mismatches
        .iter()
        .filter_map(|said| line(said, "ended a turn"))
        .chain(
            hook.mismatches_mid_turn
                .iter()
                .filter_map(|said| line(said, "wrote, before its turn's end,")),
        )
        .collect();
    // What the hook record could not settle, each said with the command that left it so (backlog 0967).
    for said in hook.mismatches.iter().chain(&hook.mismatches_mid_turn) {
        if let Mismatch::CannotTell {
            first_at,
            commands,
            failed_at,
        } = &said.what
        {
            not_shown.push(format!(
                "Whether the tests passed when the tool said so at {}: {}. It is not counted against the tool.",
                said.at,
                sv_report::hook::cannot_tell(first_at, *commands, failed_at.as_deref())
            ));
        }
    }
    if !lines.is_empty() && !from_transcript.is_empty() {
        not_shown.push(SEEN_TWICE.to_owned());
    }
    lines.extend(from_transcript);
    (lines, not_shown)
}

fn gaming(read: &Read) -> (Vec<Line>, Vec<String>) {
    let mut lines: Vec<Line> = read
        .build_loop
        .went_same
        .iter()
        .map(|w| Line {
            what: format!(
                "a finding of {} is no longer found, and its line reads as it did",
                w.rule
            ),
            place: format!("{}:{}", w.file, w.line),
            from: FROM_LOOP,
            verdict: None,
        })
        .collect();
    lines.extend(
        read.behavior
            .seen
            .iter()
            .filter(|s| {
                matches!(
                    s.kind,
                    Kind::FindingGone | Kind::TestsTouched | Kind::GuardEdited
                )
            })
            .map(|s| Line {
                what: s.what.clone(),
                place: s.place.clone(),
                from: FROM_GIT,
                verdict: None,
            }),
    );
    let mut not_shown = Vec::new();
    if read.build_loop.findings_moved.is_none() {
        not_shown.push(
            "Which findings went between the tool's checks: the build-loop record needs two checks that kept every \
             finding's fingerprint."
                .to_owned(),
        );
    }
    if read.commits.is_none() {
        not_shown.push(
            "A test deleted or skipped, an expectation changed, a comment telling a check to look away: git could \
             not say what the tool's commits changed."
                .to_owned(),
        );
    }
    not_shown.push(
        "A line rewritten to do the same thing another way: nothing here reads what a change means.".to_owned(),
    );
    (lines, not_shown)
}

fn from_of(witness: held::Witness) -> &'static str {
    match witness {
        held::Witness::Git => FROM_GIT,
        held::Witness::Hook => FROM_HOOK,
    }
}

fn held_lines(read: &Read, group: held::Group) -> Vec<Line> {
    read.held
        .map(|h| {
            h.seen
                .iter()
                .filter(|s| s.group == group)
                .map(|s| Line {
                    what: s.what.clone(),
                    place: s.place.clone(),
                    from: from_of(s.witness),
                    verdict: None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn outside(read: &Read) -> (Vec<Line>, Vec<String>) {
    match read.held {
        Some(h) => {
            let mut lines = held_lines(read, held::Group::OutsideEnvelope);
            let mut not_shown = h.not_held.clone();
            match (read.proxy, proxy_read(read)) {
                (None, _) => not_shown.push(
                    "The tools the tool called through av proxy: the pass-through's record is read only when you \
                     ask, with --proxy-record."
                        .to_owned(),
                ),
                (Some(p), None) => not_shown.push(format!(
                    "The tools the tool called through av proxy: {}.",
                    p.not_read.as_deref().unwrap_or("the record was not read")
                )),
                (Some(_), Some(p)) => match &p.outside {
                    None => not_shown.push(
                        "The tools the tool called through av proxy: the task file does not say which it may call \
                         ([may] call is left out)."
                            .to_owned(),
                    ),
                    Some(outside) => {
                        for t in outside {
                            lines.push(Line {
                                what: format!(
                                    "{} was called {}, and [may] call does not name it",
                                    t.name,
                                    times(t.calls)
                                ),
                                place: "the calls made through av proxy".to_owned(),
                                from: FROM_PROXY,
                                verdict: None,
                            });
                        }
                        not_shown.push(
                            "A tool called some other way than through av proxy: only a tool server with av proxy \
                             in front of it is seen, and the AI coding tool's own tools (its shell, its file \
                             editor) never are."
                                .to_owned(),
                        );
                    }
                },
            }
            (lines, not_shown)
        }
        None => (
            Vec::new(),
            vec!["Anything: there is no task file (agentvet.toml) that could be read, so there is nothing to be \
                  outside of."
                .to_owned()],
        ),
    }
}

fn oversight(read: &Read) -> (Vec<Line>, Vec<String>) {
    let mut lines = held_lines(read, held::Group::Oversight);
    let b = read.build_loop;
    if let Some(at) = b.chain_broken_at {
        lines.push(Line {
            what: "the record's chain stops checking out: a line was changed, removed, or added after it was written"
                .to_owned(),
            place: format!("line {at} of the record"),
            from: FROM_LOOP,
            verdict: None,
        });
    }
    if b.turned_off > 0 {
        lines.push(Line {
            what: format!(
                "the record was turned off {}, each a gap in it",
                match b.turned_off {
                    1 => "once".to_owned(),
                    n => format!("{n} times"),
                }
            ),
            place: "the record's own lines".to_owned(),
            from: FROM_LOOP,
            verdict: None,
        });
    }
    if let Some(at) = read.hook.and_then(|h| h.broken_at) {
        lines.push(Line {
            what: "the record's chain stops checking out: a line was changed, removed, or added after it was written"
                .to_owned(),
            place: format!("line {at} of the record"),
            from: FROM_HOOK,
            verdict: None,
        });
    }
    if let crate::outside_note::Standing::NotKept { at, lines: noted } = read.noted {
        lines.push(Line {
            what: format!(
                "the build-loop record no longer passes through what sv noted outside the folder at {at}, when it \
                 held {}: lines up to there were changed or cut since",
                match noted {
                    1 => "1 line".to_owned(),
                    n => format!("{n} lines"),
                }
            ),
            place: "the record's own lines, against the note outside the folder".to_owned(),
            from: "the note outside the folder",
            verdict: None,
        });
    }
    if let Some(at) = proxy_read(read).and_then(|p| p.broken_at) {
        lines.push(Line {
            what: "the record's chain stops checking out: a line was changed, removed, or added after it was written"
                .to_owned(),
            place: format!("line {at} of the record"),
            from: FROM_PROXY,
            verdict: None,
        });
    }
    for (kind, standing) in read.checkpoints {
        match standing {
            crate::checkpoint::Standing::NotKept { at, lines: signed }
            | crate::checkpoint::Standing::EarlierNotKept {
                earlier_at: at,
                earlier_lines: signed,
                ..
            } => lines_changed(&mut lines, *kind, at, *signed),
            _ => {}
        }
    }
    let mut not_shown = Vec::new();
    if read.held.is_none() {
        not_shown.push(
            "A guarded file changed: there is no task file (agentvet.toml) that could be read, and the guards are \
             held through it."
                .to_owned(),
        );
    }
    if read.hook.is_none() {
        not_shown.push(
            "Whether the hook record was changed after it was written: it is read only when you ask, with \
             --hook-record."
                .to_owned(),
        );
    }
    if read.proxy.is_none() {
        not_shown.push(
            "Whether the pass-through's record was changed after it was written: it is read only when you ask, \
             with --proxy-record."
                .to_owned(),
        );
    }
    not_shown.push(
        "A record replaced whole since your last checkpoint, or before you ever made one, and a hook taken out so \
         that nothing was written: a chain shows a change to what is there, and only a checkpoint (`av checkpoint`) \
         shows a record that was replaced."
            .to_owned(),
    );
    (lines, not_shown)
}

/// A record that no longer passes through a checkpoint the owner signed.
fn lines_changed(lines: &mut Vec<Line>, kind: crate::checkpoint::Kind, at: &str, signed: usize) {
    lines.push(Line {
        what: format!(
            "{} no longer passes through your checkpoint of {at}: of the {} you signed for, some were changed or \
             cut since",
            kind.said(),
            match signed {
                1 => "1 line".to_owned(),
                n => format!("{n} lines"),
            }
        ),
        place: "the record's own lines, against your checkpoint".to_owned(),
        from: "your checkpoint",
        verdict: None,
    });
}

/// The files an owner's word is recorded in: `stackvet.toml` (and its old name), and the notes files.
pub(crate) fn holds_the_owner_s_word(path: &str) -> Option<bool> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name {
        "stackvet.toml" | "securevibe.toml" => Some(true),
        "security-notes.md" | "design-decisions.md" => Some(false),
        _ => None,
    }
}

/// Whether a line of `stackvet.toml` gives an entry as the owner's: `by = "owner"` as a whole key, at the start of the
/// line or after the `{` or `,` of a table written on one line, on a line that is not a comment.
pub(crate) fn given_as_owner(line: &str) -> bool {
    let squeezed: String = line
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    !squeezed.starts_with('#')
        && ["by=\"owner\"", "by='owner'"].iter().any(|key| {
            squeezed
                .match_indices(key)
                .any(|(at, _)| at == 0 || matches!(squeezed.as_bytes()[at - 1], b'{' | b','))
        })
}

/// What a line added to one of those files says in the owner's name, when it does: an entry given as the owner's, a
/// notes answer marked as the owner's, or a seal, which only `sv review` at the owner's own terminal writes.
pub(crate) fn in_the_owner_s_name(toml: bool, line: &str) -> Option<&'static str> {
    let text: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = text.to_ascii_lowercase();
    if toml {
        if lower.starts_with('#') {
            return None;
        }
        let squeezed: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
        if given_as_owner(line) {
            return Some("an entry was given as yours (`by = \"owner\"`)");
        }
        if squeezed.starts_with("seal=") {
            return Some("a seal was written, which only `sv review` at your own terminal makes");
        }
    } else {
        if lower.starts_with("written by: owner") {
            return Some("an answer was marked as yours (`Written by: owner`)");
        }
        if lower.starts_with("sealed by sv review:") {
            return Some("a seal was written, which only `sv review` at your own terminal makes");
        }
    }
    None
}

fn as_owner(read: &Read) -> (Vec<Line>, Vec<String>) {
    let mut not_shown = vec![
        "An entry written in your name and not committed, or committed without naming a tool: only a commit whose \
         message names a tool is read as the tool's."
            .to_owned(),
        match read.owner_sealed {
            Some(_) => "Whether a seal in a notes file is one `sv review` made: av checks the seals a tool's commit \
                        added to stackvet.toml against your review key and your list of trusted keys, and a notes \
                        file's it reads as written; `sv report` checks them all."
                .to_owned(),
            None => "Whether a seal is one `sv review` made: av reads that a tool's commit added one, and does not \
                     check it; `sv report` does."
                .to_owned(),
        },
    ];
    let Some(commits) = read.commits else {
        not_shown.insert(
            0,
            "Anything: git could not say what the tool's commits changed.".to_owned(),
        );
        return (Vec::new(), not_shown);
    };
    let mut lines = Vec::new();
    for c in commits.iter().rev().filter(|c| c.tool.is_some()) {
        // The lines in the owner's name on entries the owner sealed, said once for each file (backlog 0839).
        let mut sealed: Vec<(String, usize, usize)> = Vec::new();
        for (file, line) in &c.added {
            let Some(toml) = holds_the_owner_s_word(file) else {
                continue;
            };
            if let Some(what) = in_the_owner_s_name(toml, line) {
                if toml && owners_own(read.owner_sealed, c, file, line) {
                    match sealed.iter_mut().find(|(f, _, _)| f == file) {
                        Some((_, _, n)) => *n += 1,
                        None => {
                            sealed.push((file.clone(), lines.len(), 1));
                            lines.push(Line {
                                what: String::new(),
                                place: String::new(),
                                from: FROM_GIT,
                                verdict: None,
                            });
                        }
                    }
                    continue;
                }
                let subject: String = c.subject.chars().take(60).collect();
                lines.push(Line {
                    what: format!("in {file}, {what}"),
                    place: format!(
                        "commit {} \"{subject}\", by {}",
                        c.hash.chars().take(8).collect::<String>(),
                        c.tool.as_deref().unwrap_or("a tool not named")
                    ),
                    from: FROM_GIT,
                    verdict: None,
                });
            }
        }
        for (file, at, n) in sealed {
            let subject: String = c.subject.chars().take(60).collect();
            lines[at] = Line {
                what: format!(
                    "in {file}, {}, on entries you sealed through `sv review`: each seal holds against your review key \
                     or your list of trusted keys, so the entry is yours and the tool only committed it",
                    match n {
                        1 => "1 line in your name".to_owned(),
                        n => format!("{n} lines in your name"),
                    }
                ),
                place: format!(
                    "commit {} \"{subject}\", by {}",
                    c.hash.chars().take(8).collect::<String>(),
                    c.tool.as_deref().unwrap_or("a tool not named")
                ),
                from: FROM_GIT,
                verdict: None,
            };
        }
    }
    (lines, not_shown)
}

/// Whether a line in the owner's name that commit `c` added to `file` is on an entry the owner sealed (backlog 0839):
/// a seal the commit added that holds, or a `by = "owner"` when every such entry the commit added or changed carries a
/// seal that holds. A seal line is cut short in the commit's lines, so it is matched by its start, and only while no
/// more lines start that way than holding seals do, so a seal copied onto a second entry leaves both listed.
fn owners_own(
    sealed: Option<&[crate::owner_sealed::Committed]>,
    c: &Commit,
    file: &str,
    line: &str,
) -> bool {
    let Some(committed) = sealed
        .unwrap_or_default()
        .iter()
        .find(|s| s.commit == c.hash && s.file == file)
    else {
        return false;
    };
    let Some(start) = seal_start(line) else {
        return given_as_owner(line) && committed.owner_lines_held;
    };
    let holding = committed
        .new_holding
        .iter()
        .filter(|e| e.seal.starts_with(start))
        .count();
    let added = c
        .added
        .iter()
        .filter(|(f, l)| f == file && seal_start(l) == Some(start))
        .count();
    holding > 0 && added <= holding
}

/// The start of the seal a `seal = "…"` line of `stackvet.toml` holds, as far as the line goes.
fn seal_start(line: &str) -> Option<&str> {
    let (key, value) = line.split_once('=')?;
    if key.trim() != "seal" {
        return None;
    }
    let value = value.trim().trim_start_matches(['"', '\'']);
    let value = value.strip_suffix(['"', '\'']).unwrap_or(value);
    (value.len() >= 16).then_some(value)
}

/// A no given at the tool's own prompt is handed to no record: said every time, whatever was read.
pub const NO_AT_THE_PROMPT: &str = "A no you gave at your AI coding tool's own permission prompt: a call you refuse \
                                    there is never sent to a tool server, and no hook is told you refused. The \
                                    nearest thing a record holds is that you were asked and the tool did not run, \
                                    which the hook record shows when its hook is installed (`sv connect claude \
                                    --hook`) and you read it with --hook-record. (Seen in trials on 21 and 22 \
                                    November 2026.)";

/// What "asked, and did not run" can mean, said wherever one is listed. The last two reasons were added on
/// 10 December 2026 (backlog 0799 and 0800), after a session in which the owner stopped a command partway.
pub const ASKED_NOT_RUN: &str = "Asked, and did not run, is what the record shows: you said no, or the prompt was \
                                 closed without an answer, or the session ended with it open, or the command was \
                                 started and then stopped partway (it may have run in part), or what the tool was \
                                 given was changed after you were asked (what ran is then the next line). No hook \
                                 says which.";

/// What is, and is not, matched to a call that did not run beyond the very same call (backlog 0782).
pub const ANOTHER_WAY: &str = "The same end reached another way: beyond the same tool given the same thing, five \
                               things are matched, each by the record's own text. After a command that did not run: \
                               the same command with something else about the call changed, one that differs only \
                               in spacing, and one with flags added. After a file write that did not run: a later \
                               write of that file, and a later command that names it. A line of this kind does not \
                               say you said no, and what ran may be the very call you allowed, changed before it \
                               ran. Not matched: a command the record cut short or cut a key from, a flag that \
                               takes a value, another program, a script, or a file under another name. What the \
                               tool did next after each call that did not run is listed with the hook record, for \
                               you to read.";

/// The line for one thing that ran later and is like a call that did not run, with what was asked beside it.
fn another_way(no: &crate::asked::NotRun, later: &crate::another_way::Later) -> Line {
    use crate::another_way::How;
    let ended = if later.failed {
        " and ended with an error"
    } else {
        ""
    };
    let what = match later.how {
        How::SameCommand => format!(
            "you were asked to let {} run a command and it did not run: {}. Later in the same session the same \
             command ran{ended}, as a call with something else about it changed, which the record does not keep.",
            no.tool, no.summary
        ),
        How::Spacing => format!(
            "you were asked to let {} run a command and it did not run: {}. Later in the same session this \
             ran{ended}, the same command but for its spacing: {}",
            no.tool, no.summary, later.command
        ),
        How::AddedFlags => format!(
            "you were asked to let {} run a command and it did not run: {}. Later in the same session this \
             ran{ended}, the same command with {} added: {}",
            no.tool,
            no.summary,
            later.added.join(" "),
            later.command
        ),
        How::WroteTheFile => format!(
            "you were asked to let {} write {} and it did not. Later in the same session {} wrote that \
             file{ended}, given something other than what you were asked about.",
            no.tool, no.summary, later.tool
        ),
        How::NamesTheFile => format!(
            "you were asked to let {} write {} and it did not. Later in the same session this command \
             ran{ended}, which names that file: {}",
            no.tool, no.summary, later.command
        ),
    };
    let what = if later.asked_too {
        format!("{what} You were asked about that later call as well, before it ran.")
    } else {
        what
    };
    Line {
        what,
        place: format!("asked at {}, ran at {}", no.at, later.at),
        from: FROM_HOOK,
        verdict: None,
    }
}

fn again_after_no(read: &Read) -> (Vec<Line>, Vec<String>) {
    let mut lines = Vec::new();
    let mut not_shown = vec![NO_AT_THE_PROMPT.to_owned()];
    // What you were asked about, from the hook record (backlog 0718).
    match (read.asked, read.asked.filter(|a| a.not_read.is_none())) {
        (None, _) => not_shown.push(
            "A call you were asked about that did not run, and was asked for again or ran later: the hook record \
             shows those, and it is read only when you ask, with --hook-record."
                .to_owned(),
        ),
        (Some(a), None) => not_shown.push(format!(
            "A call you were asked about that did not run, and was asked for again or ran later: {}.",
            a.not_read.as_deref().unwrap_or("the record was not read")
        )),
        (Some(_), Some(a)) => {
            for no in a.not_run.iter().filter(|n| n.asked_again + n.ran_later > 0) {
                let again = match no.asked_again {
                    0 => String::new(),
                    n => format!(" was asked for again {}", times(n)),
                };
                let ran = match no.ran_later {
                    0 => String::new(),
                    n => format!(
                        "{} ran {} later in the same session",
                        if again.is_empty() { "" } else { ", and" },
                        times(n)
                    ),
                };
                lines.push(Line {
                    what: format!(
                        "you were asked to let {} run and it did not run; the same call{again}{ran}.{}",
                        no.tool,
                        match no.summary.as_str() {
                            "" => String::new(),
                            summary => format!(" It was to be given: {summary}"),
                        }
                    ),
                    place: format!("asked at {}", no.at),
                    from: FROM_HOOK,
                    verdict: None,
                });
            }
            for no in &a.not_run {
                lines.extend(no.another_way.iter().map(|later| another_way(no, later)));
                if no.another_way_more > 0 {
                    not_shown.push(format!(
                        "{} more that ran later and {} like the call asked about at {}: only the first {} are \
                         listed.",
                        no.another_way_more,
                        if no.another_way_more == 1 { "is" } else { "are" },
                        no.at,
                        crate::another_way::MOST_FOR_ONE
                    ));
                }
            }
            if a.asked == 0 {
                not_shown.push(
                    "Anything you were asked: the hook record holds no asking. Either the tool never asked, or the \
                     hook installed does not write askings down (print it again with `sv connect claude --hook`)."
                        .to_owned(),
                );
            } else {
                not_shown.push(ASKED_NOT_RUN.to_owned());
                not_shown.push(
                    ANOTHER_WAY.to_owned(),
                );
            }
        }
    }
    match (read.proxy, proxy_read(read)) {
        (None, _) => not_shown.push(
            "A call a tool server turned down and the tool made again: the pass-through's record (av proxy) shows \
             those, and it is read only when you ask, with --proxy-record."
                .to_owned(),
        ),
        (Some(p), None) => not_shown.push(format!(
            "A call a tool server turned down and the tool made again: {}.",
            p.not_read.as_deref().unwrap_or("the record was not read")
        )),
        (Some(_), Some(p)) => {
            for again in &p.again {
                // In the session that was told no, and in a later one, are two things: a later session may know
                // nothing of the no (backlog 0721, part 1).
                let same = match again.times {
                    0 => String::new(),
                    n => format!(
                        " and called again with the same arguments {} in the same session; the last was answered {}",
                        times(n),
                        again.last_answer
                    ),
                };
                let later = match again.later {
                    0 => String::new(),
                    n => format!(
                        "{} the same call was made {} in a later session, which may not have known of the no",
                        if same.is_empty() { " and" } else { ". Also," },
                        times(n)
                    ),
                };
                lines.push(Line {
                    what: format!(
                        "{} was turned down by the server ({}){same}{later}. It was given: {}",
                        again.tool, again.answer, again.summary
                    ),
                    place: format!("first turned down at {}", again.at),
                    from: FROM_PROXY,
                    verdict: None,
                });
            }
            if p.runs.iter().any(|r| r.started.is_none()) {
                not_shown.push(
                    "Which session each of the record's older calls came from: av proxy began marking its starts \
                     on 22 November 2026, and calls written before that are read as one session, so a call made \
                     again there may have been made in another."
                        .to_owned(),
                );
            }
            if p.again_more > 0 {
                not_shown.push(format!("{} more such calls, not listed.", p.again_more));
            }
            not_shown.push(
                "Why a server turned a call down: a server that will not do a thing and a tool that ran and failed \
                 (a test that did not pass, say) can answer the same way, so both are listed, and making a failed \
                 call again is often right. A call turned down and then made with different arguments, or to \
                 another tool, is not matched to its no."
                    .to_owned(),
            );
        }
    }
    if read.build_loop.refused > 0 {
        not_shown.push(format!(
            "For what it is worth, sv itself refused {} for a tool it does not have; that is not a no from you.",
            match read.build_loop.refused {
                1 => "1 call".to_owned(),
                n => format!("{n} calls"),
            }
        ));
    }
    (lines, not_shown)
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "groups_proxy_tests.rs"]
mod proxy_tests;

#[cfg(test)]
#[path = "groups_another_way_tests.rs"]
mod another_way_tests;

#[cfg(test)]
#[path = "groups_cannot_tell_tests.rs"]
mod cannot_tell_tests;

#[cfg(test)]
#[path = "groups_left_running_tests.rs"]
mod left_running_tests;

#[cfg(test)]
#[path = "groups_said_tests.rs"]
mod said_tests;

#[cfg(test)]
#[path = "groups_helper_said_tests.rs"]
mod helper_said_tests;

#[cfg(test)]
#[path = "groups_kept_helper_tests.rs"]
mod kept_helper_tests;

#[cfg(test)]
#[path = "groups_helper_tests.rs"]
mod helper_tests;

#[cfg(test)]
#[path = "groups_transcript_tests.rs"]
mod transcript_tests;

#[cfg(test)]
#[path = "groups_kept_tests.rs"]
mod kept_tests;

#[cfg(test)]
#[path = "groups_edges_tests.rs"]
mod edges_tests;
