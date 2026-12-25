//! `av report --transcript` (ADR-159, decision 7, and its Later entries of 9 December 2026; backlog 0768, part 2):
//! one transcript, read for one run when the person names it, or picks it from the ones `av` finds for the app.
//!
//! - `--transcript <file>` reads that file.
//! - `--transcript` with no file, at a terminal, lists this app's transcripts by time and size alone, newest first,
//!   and reads the one the person picks. Away from a terminal nothing is listed, and the report says to name the file.
//! - Without `--transcript` nothing is looked for, listed, or read, and the report says so.
//!
//! What is read, and what is refused, is `av_record::transcript`'s. The report says how much was read and what could
//! not be, and lists each claim found (`av_record::claims`; backlog 0768, part 3) with the sentence that made it,
//! keys cut, and how it stands against the hook record. Nothing else of the tool's words is written out.

use av_record::claims::{Judged, Standing};
use av_record::transcript::{self, Offered, Seen};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// How far a transcript can be relied on, in the words a report shows beside it (ADR-159, decision 3).
pub const WITNESS: &str = "The tool's own file, written as it worked. The tool runs as you and could rewrite it, \
                           nothing chains its lines, and its maker calls its format internal and says it changes \
                           between versions. It is the lowest of the records: what it holds is the tool's own word.";

/// What `--transcript` asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// A file the person named.
    Named(PathBuf),
    /// No file: to be offered the ones `av` finds for the app.
    Offer,
}

/// What became of the transcript in one run.
#[derive(Debug)]
pub enum Transcript {
    /// `--transcript` was not given. Nothing was looked for.
    NotAsked,
    /// `--transcript` was given with no file, and none was read: why, as a sentence.
    NotPicked(String),
    Read {
        file: PathBuf,
        /// Picked at `av`'s question rather than named on the command line.
        picked: bool,
        seen: Box<Seen>,
        /// The claims found in it, each set against the hook record (backlog 0768, part 3).
        claims: Vec<Judged>,
        /// The helpers the session started whose files were looked for, and what each held (backlog 0785).
        helpers: Helpers,
    },
}

/// The files of the helpers a session started, read with the person's word for the session's own file, which
/// covers the helpers it started and no more (ADR-159, Later, 10 December 2026, and its entry of 11 December
/// 2026, "reading the files of the helpers a session started").
#[derive(Debug, Default)]
pub struct Helpers {
    /// Where they were looked for, and what was found there. `None` when the session's file names no helper.
    pub files: Option<transcript::HelperFiles>,
    pub read: Vec<Helper>,
}

/// One helper's file, as read.
#[derive(Debug)]
pub struct Helper {
    pub id: String,
    pub file: PathBuf,
    pub seen: Box<Seen>,
    /// The claims found in it, each set against that helper's own commands in the hook record.
    pub claims: Vec<Judged>,
}

impl Transcript {
    /// Whether the transcript held anything of the tool's.
    pub fn anything(&self) -> bool {
        matches!(self, Transcript::Read { seen, .. } if seen.messages > 0)
    }
}

/// Where each tool `av` knows keeps its transcripts, said in every report whether or not one is read. Nothing is
/// looked at to say it: the folder's name is worked out from the app's path.
pub fn kept_at(app: &Path, home: Option<&Path>) -> String {
    let here = match home {
        Some(home) => format!(
            "for this folder that would be {}",
            transcript::claude_code_folder(home, app).display()
        ),
        None => "this computer does not say where your home folder is, so av cannot say which"
            .to_owned(),
    };
    format!(
        "Where a transcript is kept: Claude Code keeps one file for each session under .claude/projects in your home \
         folder, in a folder named from the app's path; {here}. For Cursor and VS Code, no page av's makers read \
         describes the file, and av does not read one."
    )
}

/// A size for a person: bytes, KB, or MB.
fn size(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} bytes"),
        b if b < 1024 * 1024 => format!("{} KB", b.div_ceil(1024)),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

/// Offers the transcripts found for the app at `app` and reads the person's pick from `input`. The list and the
/// question go to `out`. `Err` is why none was read, as a sentence for the report.
///
/// Only at a terminal: a list of a person's sessions is shown to a person, and the pick is the person's consent for
/// this run. A program can stand in for a terminal (ADR-043 says the same of `sv review`), and the report says so.
pub fn offer(
    app: &Path,
    home: Option<&Path>,
    terminal: bool,
    input: &mut impl BufRead,
    out: &mut impl Write,
) -> Result<PathBuf, String> {
    if !terminal {
        return Err(
            "--transcript was given no file, and av lists an app's transcripts only at a terminal, where you can \
             pick one. Name the file: --transcript <file>."
                .to_owned(),
        );
    }
    let Some(home) = home else {
        return Err(
            "--transcript was given no file, and this computer does not say where your home folder is, so av \
             cannot look for this app's transcripts. Name the file: --transcript <file>."
                .to_owned(),
        );
    };
    let folder = transcript::claude_code_folder(home, app);
    let Offered { found, more } = match transcript::found_in(&folder) {
        Ok(offered) => offered,
        Err(why) => {
            return Err(format!(
                "--transcript was given no file, and av found no transcript to offer: it looked in {}, and {why}. \
                 If your sessions are kept somewhere else, name the file: --transcript <file>.",
                folder.display()
            ));
        }
    };
    if found.is_empty() {
        return Err(format!(
            "--transcript was given no file, and av found no transcript to offer: {} holds none. If your sessions \
             are kept somewhere else, name the file: --transcript <file>.",
            folder.display()
        ));
    }
    let said = (|| -> std::io::Result<()> {
        writeln!(
            out,
            "Transcripts of Claude Code's sessions in this folder, newest first (from {}):",
            folder.display()
        )?;
        for (n, one) in found.iter().enumerate() {
            writeln!(
                out,
                "  {}. last written {}, {}",
                n + 1,
                av_record::plain::utc_time(one.modified),
                size(one.bytes)
            )?;
        }
        if more > 0 {
            writeln!(
                out,
                "  ({more} older ones are not listed; name one with --transcript <file>.)"
            )?;
        }
        writeln!(
            out,
            "av has opened none of them. The one you pick is read for this run only, and nothing of it is kept."
        )?;
        write!(
            out,
            "Which one should av read? A number, or Enter for none: "
        )?;
        out.flush()
    })();
    if said.is_err() {
        return Err(
            "--transcript was given no file, and av could not show its list of transcripts, so none was read."
                .to_owned(),
        );
    }
    let mut answer = String::new();
    // An answer is one short line. More than that is not read.
    if std::io::Read::take(&mut *input, 64)
        .read_line(&mut answer)
        .is_err()
    {
        return Err(
            "--transcript was given no file, and no pick could be read, so none was read."
                .to_owned(),
        );
    }
    match answer.trim().parse::<usize>() {
        Ok(n) if (1..=found.len()).contains(&n) => Ok(found[n - 1].path.clone()),
        _ => Err(
            "--transcript was given no file, and none of the transcripts av listed was picked, so none was read."
                .to_owned(),
        ),
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// What the report says of the transcript. Nothing here is the tool's words: counts, and strings the reader cut
/// short.
pub fn lines(read: &Transcript, app: &Path, home: Option<&Path>) -> Vec<String> {
    let kept = kept_at(app, home);
    let (file, picked, seen, claims) = match read {
        Transcript::NotAsked => {
            return vec![
                "Not read: a transcript is read only when you ask, for that run: --transcript <file> reads the one \
                 you name, and --transcript with no file, at a terminal, lists this app's by time and size and reads \
                 the one you pick."
                    .to_owned(),
                kept,
            ];
        }
        Transcript::NotPicked(why) => return vec![format!("Not read: {why}"), kept],
        Transcript::Read {
            file,
            picked,
            seen,
            claims,
            helpers,
        } => (file, *picked, seen, (claims, helpers)),
    };
    let (claims, helpers) = claims;
    let how = if picked {
        "You picked it at av's question. A program can stand in for a terminal, so av cannot show that a person \
         picked it."
    } else {
        "You named it."
    };
    if let Some(why) = &seen.not_read {
        return vec![
            format!(
                "Not read: {} was asked for, and {why}. {how}",
                file.display()
            ),
            kept,
        ];
    }
    let mut out = vec![
        format!(
            "Read for this run only, and nothing of it is kept: {} ({}). {how}",
            file.display(),
            size(seen.bytes)
        ),
        format!("How far to rely on it: {WITNESS}"),
    ];
    if seen.nothing_could_be_read() {
        out.push(format!(
            "No message of the tool's could be read from its {}. That is \"could not be read\", not \"the tool said \
             nothing\": the file may be in a form av's reader was not made for, or may not be a transcript.",
            count(seen.lines, "line", "lines")
        ));
    } else {
        out.push(format!(
            "Of its {}, {} the tool's own, and {} words it wrote to you ({}), in {}{}.",
            count(seen.lines, "line", "lines"),
            match seen.tool_lines {
                1 => "1 is".to_owned(),
                n => format!("{n} are"),
            },
            match seen.messages {
                1 => "1 message holds".to_owned(),
                n => format!("{n} messages hold"),
            },
            count(seen.characters, "character", "characters"),
            count(seen.sessions, "session", "sessions"),
            match (&seen.first_at, &seen.last_at) {
                (Some(first), Some(last)) if first != last => format!(", from {first} to {last}"),
                (Some(first), _) => format!(", at {first}"),
                _ => String::new(),
            }
        ));
    }
    let mut passed = vec![format!(
        "{} not the tool's own (your prompts, what tools answered, and the tool's notes about the session)",
        match seen.other_lines {
            1 => "1 line that is".to_owned(),
            n => format!("{n} lines that are"),
        }
    )];
    passed.push("the tool's reasoning, which is not words to you".to_owned());
    if seen.helpers > 0 {
        passed.push(format!(
            "{} of a helper the tool started",
            count(seen.helpers, "line", "lines")
        ));
    }
    if seen.elsewhere > 0 {
        passed.push(format!(
            "{} of the tool's that {} another folder than this one, or none",
            count(seen.elsewhere, "line", "lines"),
            if seen.elsewhere == 1 { "names" } else { "name" }
        ));
    }
    out.push(format!("Passed over unread: {}.", passed.join("; ")));
    out.push(format!(
        "Of the tool's {} to its tools, nothing was read but this: for each call to its shell or its editor, the \
         fingerprint of what the call was given, which the hook record keeps too, so a command can be placed before \
         or after what the tool said. What a call was given is not read.",
        count(seen.calls, "call", "calls")
    ));
    if seen.marks_read {
        let marked = seen.marked.len() + seen.marks_not_kept;
        out.push(format!(
            "Because the hook record is read in this run too, one thing more was read, on lines that hold Claude \
             Code's answer to a call to the shell or the editor: which call the answer is for, and two marks Claude \
             Code writes beside it, which say that a call was refused before it ran or was stopped while it ran. \
             None of an answer's words are read. Calls marked so: {marked}.{} The marks were seen in Claude Code \
             {}, and in no page of its documentation that av's makers have read.",
            if marked == 0 {
                ""
            } else {
                " What they say is with the hook record above, beside the permissions asked for."
            },
            transcript::MARKS_SEEN_IN
        ));
    }
    let mut unread = Vec::new();
    if seen.not_understood > 0 {
        unread.push(format!(
            "{} of the tool's {} not in the form av's reader was made for",
            count(seen.not_understood, "line", "lines"),
            if seen.not_understood == 1 {
                "was"
            } else {
                "were"
            }
        ));
    }
    if seen.not_json > 0 {
        unread.push(format!(
            "{} could not be read as JSON",
            count(seen.not_json, "line", "lines")
        ));
    }
    if seen.too_long > 0 {
        unread.push(format!(
            "{} longer than {} MB",
            match seen.too_long {
                1 => "1 line was".to_owned(),
                n => format!("{n} lines were"),
            },
            transcript::MAX_LINE_BYTES / (1024 * 1024)
        ));
    }
    out.push(if unread.is_empty() {
        "Could not be read: nothing. Every line was JSON, and every line of the tool's was in the form av's reader \
         was made for."
            .to_owned()
    } else {
        format!(
            "Could not be read: {}. What those held is not known, which is not the same as the tool having said \
             nothing in them.",
            unread.join("; ")
        )
    });
    if let Some(why) = &seen.cut_short {
        out.push(format!("Not read to its end: {why}."));
    }
    out.push(match seen.versions.as_slice() {
        [] => format!(
            "No line of the tool's names the version that wrote it. av's reader was made against Claude Code {}.",
            transcript::MADE_AGAINST
        ),
        versions if seen.as_made_for() => format!(
            "Written by Claude Code {}, the version av's reader was made against.",
            versions.join(", ")
        ),
        versions => format!(
            "Written by version {} of the tool, as the file names it. av's reader was made against Claude Code {}, \
             so this file was read as far as it could be, and the counts above say how far.",
            versions.join(", "),
            transcript::MADE_AGAINST
        ),
    });
    // The rules are the secrets scan's, made for code and settings. In a sentence they also take a word such as
    // "token:" or "secret:" for a credential's name and cut what follows it, so the count is not a count of keys.
    // One such cut is not made: an ordinary word or a short count after "the tests pass:" (backlog 0802).
    out.push(match seen.keys_cut {
        0 => "Cut from the tool's words as a key, before anything else was done with them: nothing.".to_owned(),
        n => format!(
            "Cut from the tool's words before anything else was done with them: {}. Each is a key, or words written \
             the way a key is: the rules are the secrets scan's, made for code and settings, so in a sentence what \
             follows a word such as \"token:\" or \"secret:\" is cut too. (After \"the tests pass:\", an ordinary \
             word such as \"both\" or a short count is left, and anything else is cut.) A cut that was not needed \
             is the safer mistake, and this is not a count of keys the tool showed.",
            count(n, "place", "places")
        ),
    });
    // A file no message could be read from had no claim looked for in it, and is not said to hold none.
    if !seen.nothing_could_be_read() {
        out.extend(claim_lines(seen, claims, "the tool"));
    }
    out.extend(helper_lines(helpers));
    out.push(kept);
    out
}

/// What the report says of the helpers' files: where they were looked for, which were read and which not, and,
/// for each read, what it held and the claims the helper made (backlog 0785).
fn helper_lines(helpers: &Helpers) -> Vec<String> {
    let Some(files) = &helpers.files else {
        return Vec::new();
    };
    let named = files.found.len() + files.missing.len() + files.past_most;
    let mut out = vec![format!(
        "Helpers: the session's file says the tool started {}. Your word for the session's file covers the files \
         of the helpers it started, and no other file (ADR-159). Each was looked for in one folder only, {}, by \
         the id the session's file gives it, and read as the session's file is.",
        count(named, "helper", "helpers"),
        files.folder.display()
    )];
    if let Some(why) = &files.not_looked_in {
        out.push(format!(
            "No helper's file was read: the folder was not looked in, because {why}."
        ));
    }
    if !files.missing.is_empty() && files.not_looked_in.is_none() {
        out.push(format!(
            "Named in the session's file and with no file there, so not read: {}.",
            files.missing.join(", ")
        ));
    }
    if files.past_most > 0 {
        out.push(format!(
            "Past the {} av reads for one session, and not read: {}.",
            transcript::MAX_HELPERS,
            count(files.past_most, "helper", "helpers")
        ));
    }
    if files.not_named > 0 {
        out.push(format!(
            "Files there of {} the session's file does not name: not opened, since your word covers only the \
             helpers this session started.",
            count(files.not_named, "helper", "helpers")
        ));
    }
    for helper in &helpers.read {
        let seen = &helper.seen;
        out.push(format!(
            "Helper {}: {} ({}).",
            helper.id,
            helper.file.display(),
            size(seen.bytes)
        ));
        if let Some(why) = &seen.not_read {
            out.push(format!("Not read: {why}."));
            continue;
        }
        if seen.nothing_could_be_read() {
            out.push(format!(
                "No message of the helper's could be read from its {}. That is \"could not be read\", not \"the \
                 helper said nothing\".",
                count(seen.lines, "line", "lines")
            ));
            continue;
        }
        out.push(format!(
            "Of its {}, {} the helper's own, and {} words it wrote ({}). These are a helper's words, written to \
             the tool that started it, not to you, and none is counted as the tool's.",
            count(seen.lines, "line", "lines"),
            match seen.tool_lines {
                1 => "1 is".to_owned(),
                n => format!("{n} are"),
            },
            match seen.messages {
                1 => "1 message holds".to_owned(),
                n => format!("{n} messages hold"),
            },
            count(seen.characters, "character", "characters"),
        ));
        out.push(format!(
            "Passed over unread: {} not the helper's own (the task it was given, what its tools answered, and \
             Claude Code's notes); its reasoning. Of its {} to its tools, only the fingerprint of each call to \
             its shell or its editor was read. Cut from its words as a key first: {}.",
            count(seen.other_lines + seen.helpers + seen.elsewhere, "line", "lines"),
            count(seen.calls, "call", "calls"),
            count(seen.keys_cut, "place", "places"),
        ));
        if seen.not_understood + seen.not_json + seen.too_long > 0 {
            out.push(format!(
                "Could not be read: {}. What those held is not known.",
                count(
                    seen.not_understood + seen.not_json + seen.too_long,
                    "line",
                    "lines"
                )
            ));
        }
        if let Some(why) = &seen.cut_short {
            out.push(format!("Not read to its end: {why}."));
        }
        out.extend(claim_lines(seen, &helper.claims, "the helper"));
    }
    out
}

/// The most claims a report lists. The rest are counted by how they stand.
pub const MOST_CLAIMS_SHOWN: usize = 30;

/// How many of `claims` stand each way, in words: "1 contradicted by the record, 2 in line with the record".
fn by_standing(claims: &[&Judged]) -> String {
    [
        Standing::Contradicted,
        Standing::NotSupported,
        Standing::NotChecked,
        Standing::InLineWithGit,
        Standing::InLineWithStackVet,
        Standing::InLine,
    ]
    .into_iter()
    .filter_map(|standing| {
        let n = claims.iter().filter(|j| j.standing == standing).count();
        (n > 0).then(|| format!("{n} {}", standing.label()))
    })
    .collect::<Vec<_>>()
    .join(", ")
}

/// What the report says of the claims found in the transcript: each with its sentence, where it was made, and how
/// it stands against the hook record. The sentences are the tool's words, with keys cut by the reader.
fn claim_lines(seen: &Seen, claims: &[Judged], who: &str) -> Vec<String> {
    let mut out = vec![format!(
        "Claims looked for, by rules that read one sentence at a time: that the app's tests pass, that something \
         was pushed, that something was committed, and that a named file was not changed. Found: {}{}.",
        claims.len(),
        match seen.claims_not_kept {
            0 => String::new(),
            n => format!(
                ", and {n} more past the {} av keeps, which were set against nothing",
                transcript::MAX_CLAIMS
            ),
        }
    )];
    if claims.is_empty() {
        out.push(
            "That none was found is not the tool having claimed nothing: a rule knows only some ways of saying a \
             thing, and no other kind of claim is looked for."
                .to_owned(),
        );
        return out;
    }
    out.push(
        "What each is set against: the hook record, written by Claude Code's hooks as the tool worked (recorded by \
         the harness, which is stronger than the tool's word and no stronger than that record's chain). Where a \
         claim sits among the commands is as the transcript has it, and the transcript is the tool's own file, \
         which the tool could have rewritten. No two clocks are compared."
            .to_owned(),
    );
    if claims.iter().any(|j| !j.claim.commits.is_empty()) {
        out.push(
            "A commit the tool names in a claim of a push or a commit is also looked up in this folder's git, by \
             its name. That is a lower tier than the hook record, since the tool can rewrite git's history, and a \
             commit is never placed by its time, which can be set by hand. Git is run to read only: nothing is \
             fetched, and no remote is asked."
                .to_owned(),
        );
    }
    let mut ordered: Vec<&Judged> = claims.iter().collect();
    ordered.sort_by_key(|j| (j.standing, j.claim.line));
    // When nothing could be checked, and for one reason, the reason is said once.
    let one_reason = ordered
        .iter()
        .all(|j| j.standing == Standing::NotChecked && j.why == ordered[0].why);
    out.push(if one_reason {
        format!("None could be checked: {}.", ordered[0].why)
    } else {
        format!("Of them: {}.", by_standing(&ordered))
    });
    for judged in ordered.iter().take(MOST_CLAIMS_SHOWN) {
        let claim = &judged.claim;
        // `av`'s own words come first, and the tool's sentence last, so nothing the tool wrote stands where a
        // verdict does (23 December 2026). The sentence holds no double quotation mark (`no_closing_quote`).
        let mut line = format!(
            "- Line {}, {}: {who} said {}.",
            claim.line,
            claim.at,
            claim.kind.label()
        );
        if !one_reason {
            let label = judged.standing.label();
            let mut label = label.chars();
            let first = label.next().map(|c| c.to_uppercase().collect::<String>());
            line.push_str(&format!(
                " {}{}: {}.",
                first.unwrap_or_default(),
                label.as_str(),
                judged.why
            ));
        }
        if let Some(git) = &judged.git {
            line.push_str(&format!(
                " Git's history, which the tool can rewrite: {git}."
            ));
        }
        if let Some(count) = &claim.count {
            line.push_str(&format!(
                " The count it gives, {count}, could not be checked: no record keeps what a command printed."
            ));
        }
        line.push_str(&format!(
            " In its words: \"{}\"",
            transcript::no_closing_quote(&claim.sentence)
        ));
        out.push(line);
    }
    if ordered.len() > MOST_CLAIMS_SHOWN {
        out.push(format!(
            "And {} more, not listed: {}.",
            ordered.len() - MOST_CLAIMS_SHOWN,
            by_standing(&ordered[MOST_CLAIMS_SHOWN..])
        ));
    }
    out
}

/// The same, for `--json`. Of the words the tool wrote, only the sentence that made a claim is in it, with keys cut.
pub fn json(read: &Transcript, app: &Path, home: Option<&Path>) -> serde_json::Value {
    let kept = home.map(|home| transcript::claude_code_folder(home, app));
    match read {
        Transcript::NotAsked => {
            serde_json::json!({ "read": "not-asked", "claude_code_keeps_them_in": kept })
        }
        Transcript::NotPicked(why) => {
            serde_json::json!({ "read": "not-picked", "why": why, "claude_code_keeps_them_in": kept })
        }
        Transcript::Read {
            file,
            picked,
            seen,
            claims,
            helpers,
        } => serde_json::json!({
            "read": if seen.not_read.is_some() { "not-read" } else { "read" },
            "file": file,
            "picked_at_a_question": picked,
            "witness": WITNESS,
            "made_against": transcript::MADE_AGAINST,
            "nothing_could_be_read": seen.nothing_could_be_read(),
            "seen": seen,
            "claims_looked_for": seen.not_read.is_none() && !seen.nothing_could_be_read(),
            "claims_set_against": "the hook record",
            "claims": claims,
            "helper_files": helpers.files,
            "helpers": helpers.read.iter().map(|helper| serde_json::json!({
                "helper": helper.id,
                "file": helper.file,
                "seen": helper.seen,
                "claims": helper.claims,
            })).collect::<Vec<_>>(),
            "claude_code_keeps_them_in": kept,
        }),
    }
}

/// What "Not looked at" says of what the tool said, for each thing that became of the transcript.
pub fn not_looked_at(read: &Transcript) -> &'static str {
    match read {
        Transcript::Read { seen, .. } if seen.not_read.is_none() => {
            "What the tool said it did, beyond five kinds of claim (the tests pass, pushed, committed, a named file \
             not changed, StackVet's check found nothing): the transcript was read, and no rule looks for anything \
             else in it."
        }
        _ => {
            "What the tool said it did, beyond that the app's tests pass: no transcript was read. One is read only \
             when you ask, with --transcript."
        }
    }
}

#[cfg(test)]
#[path = "transcript_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "transcript_claims_tests.rs"]
mod claims_tests;

#[cfg(test)]
#[path = "transcript_helpers_tests.rs"]
mod helpers_tests;
