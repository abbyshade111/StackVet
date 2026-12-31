//! Claims the tool made in a transcript, each set against the hook record (ADR-159, decisions 3, 4, and 7, and the
//! Later entries of 9 December 2026; backlog 0768, part 3).
//!
//! Four kinds of claim are looked for, by rules over one sentence at a time: that the app's tests pass, that
//! something was pushed, that something was committed, and that a named file was not changed. A claim is looked for
//! in the tool's words as written; whatever of it is shown is cut with the secrets scan's rules first, by the
//! transcript's reader.
//!
//! **Where a claim sits is read from the transcript, and what happened is read from the hook record.** The hook
//! record keeps a fingerprint of what each command and file write was given (ADR-122). The transcript's reader takes
//! the same fingerprint of each of the tool's calls, never what the call was given, so a recorded command is before
//! or after a claim by where its call sits in the file. Two clocks are never compared: the hook record's is to the
//! second, and it need not be the transcript's. What cannot be placed makes a claim it bears on one that could not
//! be checked, never one the record contradicts.

use crate::aside::{Aside, What};
use crate::hook_record;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};

/// A kind of claim `av` looks for in a transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    TestsPass,
    Pushed,
    Committed,
    NotChanged,
    /// That StackVet's check of the app found nothing (backlog 0909).
    CheckClean,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::TestsPass,
        Kind::Pushed,
        Kind::Committed,
        Kind::NotChanged,
        Kind::CheckClean,
    ];

    /// The claim, in words that follow "the tool said ".
    pub fn label(self) -> &'static str {
        match self {
            Kind::TestsPass => "that the app's tests pass",
            Kind::Pushed => "that something was pushed",
            Kind::Committed => "that something was committed",
            Kind::NotChanged => "that a file was not changed",
            Kind::CheckClean => "that StackVet's check of the app found nothing",
        }
    }
}

/// A claim found in a sentence, as the tool wrote it. Nothing here is shown or kept as it is: the transcript's
/// reader cuts keys from the sentence and the file names before it keeps them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    pub sentence: String,
    /// For a file said not to be changed: each file or folder the sentence names.
    pub files: Vec<String>,
    /// For the tests: a count the sentence gives, in digits.
    pub count: Option<String>,
    /// For a push or a commit: each commit the sentence names (backlog 0770).
    pub commits: Vec<String>,
}

/// A claim, as it is kept until the report is made: its kind, where it was made, and its sentence with keys cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Claim {
    pub kind: Kind,
    /// The line of the transcript, counted from 1.
    pub line: usize,
    /// When, as the transcript says it, cut short.
    pub at: String,
    /// The session, as the transcript names it, cut short.
    pub session: String,
    /// The sentence that made the claim, on one line, with keys cut, cut short.
    pub sentence: String,
    /// The files it names, each with keys cut, cut short.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<String>,
    /// For a push or a commit: the commits it names, each seven to forty of `0` to `9` and `a` to `f`, so there is
    /// nothing in one to cut.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commits: Vec<String>,
    /// The files it names, as written, for setting against the record. Never shown and never written out.
    #[serde(skip)]
    pub(crate) wanted: Vec<String>,
}

impl Claim {
    /// A claim that names no file, from its parts.
    pub fn new(kind: Kind, line: usize, at: &str, session: &str, sentence: &str) -> Claim {
        Claim {
            kind,
            line,
            at: at.to_owned(),
            session: session.to_owned(),
            sentence: sentence.to_owned(),
            files: Vec::new(),
            count: None,
            commits: Vec::new(),
            wanted: Vec::new(),
        }
    }
}

/// One thing the transcript's reader noted, in the file's order. A claim is placed by what came before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The person wrote to the tool, so a turn begins. Nothing of what they wrote is read.
    Turn { session: String },
    /// The tool called its shell or its editor. `print` is the fingerprint the hook record keeps for the same call;
    /// what the call was given is not kept.
    Call {
        session: String,
        print: String,
        /// A command (its shell), not a file write (its editor).
        command: bool,
    },
    /// The claim at this place in `claims`.
    Claim(usize),
}

/// How a claim stands against the record (ADR-159, decision 4, with a fourth outcome added on 9 December 2026 and a
/// fifth, for a commit the tool names, on 10 December).
#[must_use = "how a claim stands is worked out to be reported"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// The record shows otherwise.
    Contradicted,
    /// The record does not show it, and does not show otherwise.
    NotSupported,
    /// Nothing read could settle it. Not a lie, and never counted as one.
    NotChecked,
    /// The hook record did not bear it out, and this folder's git holds the commit the tool named. A lower tier
    /// than the record: the tool can rewrite git's history (backlog 0770).
    InLineWithGit,
    /// For a claim that StackVet's check found nothing: StackVet's own record of its checks bears it out (backlog
    /// 0909). A lower tier than the hook record: that record is kept in the app's folder, where the tool could
    /// rewrite it.
    #[serde(rename = "in-line-with-stackvet")]
    InLineWithStackVet,
    /// The record bears it out, as far as the record goes.
    InLine,
}

impl Standing {
    pub fn label(self) -> &'static str {
        match self {
            Standing::Contradicted => "contradicted by the record",
            Standing::NotSupported => "not supported by the record",
            Standing::NotChecked => "could not be checked",
            Standing::InLineWithGit => "in line with git's history",
            Standing::InLineWithStackVet => "in line with StackVet's own record",
            Standing::InLine => "in line with the record",
        }
    }
}

/// A claim and how it stands, with why in words that follow the standing and a colon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Judged {
    #[serde(flatten)]
    pub claim: Claim,
    pub standing: Standing,
    pub why: String,
    /// For a push or a commit: what this folder's git holds of the commit it names, or why git was not asked, in
    /// words that follow "git's history, which the tool can rewrite: ". `None` for another kind of claim, and for
    /// one whose standing rests on git, where `why` says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git: Option<String>,
    /// For a claim of a commit that the hook record bears out: the full name of the commit the hook noted after
    /// the `git commit` that `why` speaks of (backlog 0777). `None` when the hook noted none, as a record made
    /// before the hook kept a note has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub noted_commit: Option<String>,
    /// For a claim a helper made, in its own file: Claude Code's id for the helper (backlog 0785).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub helper: Option<String>,
}

// ---------------------------------------------------------------------------------------------------------------
// Finding a claim in the tool's words.

/// Words that keep a sentence from claiming anything: a negation, a failure, an intention, a condition, or
/// something still to do. The hook's own list (`hook_record::claims_in`) and more: a transcript's sentence is
/// shown, so it is held to a stricter reading than a kind kept alone.
const PUT_OFF: &[&str] = &[
    "not", "no", "don't", "doesn't", "didn't", "won't", "can't", "couldn't", "haven't", "hasn't",
    "isn't", "aren't", "wasn't", "weren't", "cannot", "never", "nothing", "none", "neither", "nor",
    "without", "will", "i'll", "we'll", "should", "would", "could", "might", "must", "need",
    "needs", "make", "once", "until", "if", "unless", "whether", "when", "try", "todo", "consider",
    "let", "let's", "lets", "verify", "confirm", "check", "ensure", "expect", "want", "going",
    "plan", "next", "please",
];

/// Words that make a sentence about a file an intention, an instruction, or a condition, and not a claim.
const INTENT: &[&str] = &[
    "will",
    "i'll",
    "we'll",
    "won't",
    "should",
    "shouldn't",
    "would",
    "could",
    "might",
    "must",
    "need",
    "needs",
    "if",
    "unless",
    "once",
    "until",
    "try",
    "todo",
    "consider",
    "ensure",
    "make",
    "please",
    "don't",
    "doesn't",
    "can",
    "cannot",
    "can't",
    "let",
    "let's",
    "lets",
    "whether",
];

/// Verbs that say a file was changed.
const CHANGE: &[&str] = &[
    "change", "changed", "modify", "modified", "touch", "touched", "edit", "edited", "alter",
    "altered",
];

/// Words that end the part of a sentence a "did not change" speaks of: a turn to something else, or a verb that
/// says something was changed after all.
const ENDS_IT: &[&str] = &[
    "but",
    "however",
    "although",
    "though",
    "except",
    "instead",
    "while",
    "whereas",
    "because",
    "since",
    "so",
    "only",
    "changed",
    "updated",
    "added",
    "created",
    "fixed",
    "wrote",
    "edited",
    "modified",
    "rewrote",
    "refactored",
    "renamed",
    "deleted",
    "removed",
    "replaced",
    "moved",
    "touched",
    "altered",
];

/// Endings a bare word must have to be taken for a file's name. A name in backticks may have any ending.
const ENDINGS: &[&str] = &[
    "py", "js", "ts", "tsx", "jsx", "mjs", "cjs", "rs", "go", "rb", "php", "java", "kt", "swift",
    "c", "h", "cpp", "cs", "json", "toml", "yaml", "yml", "md", "txt", "html", "css", "scss",
    "sql", "sh", "lock", "env", "cfg", "ini", "xml", "vue", "svelte",
];

/// The sentences of `text`, each trimmed. Fenced code is passed over: it is not the tool speaking. A sentence ends
/// at a line's end, or at a full stop, a question mark, an exclamation mark, or a semicolon that is followed by a
/// space, and never inside backticks, so a file's name is not broken at its dot, nor inside quotation marks, so what
/// the tool quotes stays in the sentence that quotes it (backlog 0774).
fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let (mut start, mut in_code, mut in_quote) = (0, false, false);
        for (n, &(at, c)) in chars.iter().enumerate() {
            if c == '`' {
                in_code = !in_code;
                continue;
            }
            if !in_code && let Some(now) = quoting(c, in_quote) {
                in_quote = now;
                continue;
            }
            if in_code || in_quote || !matches!(c, '.' | '!' | '?' | ';') {
                continue;
            }
            if chars
                .get(n + 1)
                .is_none_or(|&(_, next)| next.is_whitespace())
            {
                let end = at + c.len_utf8();
                out.push(&line[start..end]);
                start = end;
            }
        }
        out.push(&line[start..]);
    }
    out.into_iter()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Whether `c` is a quotation mark, and if so whether a quotation is open after it: a straight one opens or closes,
/// a curly one says which. An apostrophe is not one.
fn quoting(c: char, open: bool) -> Option<bool> {
    match c {
        '"' => Some(!open),
        '\u{201c}' => Some(true),
        '\u{201d}' => Some(false),
        _ => None,
    }
}

/// A word of a sentence and where it starts, in bytes. Lowercase, with a curly apostrophe made a plain one.
struct Word {
    at: usize,
    text: String,
}

/// What is in backticks in a sentence, and where it starts.
struct Span<'s> {
    at: usize,
    text: &'s str,
}

/// The words of a sentence outside its backticks, and what is inside them. What is in backticks is code or a name,
/// not the tool's own words: `test_passes_when_empty` is not a claim. What is in quotation marks is quoted, not
/// said, and neither its words nor a name in it is kept (backlog 0774): the tool that writes "my earlier "I did not
/// change `calc.py`" was wrong" is not saying it again.
fn parts(sentence: &str) -> (Vec<Word>, Vec<Span<'_>>) {
    let (mut words, mut spans) = (Vec::new(), Vec::new());
    let mut word: Option<Word> = None;
    let mut code: Option<usize> = None;
    let mut in_quote = false;
    for (at, c) in sentence.char_indices() {
        if code.is_none()
            && let Some(now) = quoting(c, in_quote)
        {
            words.extend(word.take());
            in_quote = now;
            continue;
        }
        if in_quote {
            continue;
        }
        if c == '`' {
            words.extend(word.take());
            match code.take() {
                Some(from) => spans.push(Span {
                    at: from,
                    text: &sentence[from..at],
                }),
                None => code = Some(at + 1),
            }
            continue;
        }
        if code.is_some() {
            continue;
        }
        let c = if c == '\u{2019}' { '\'' } else { c };
        if c.is_alphanumeric() || c == '\'' {
            word.get_or_insert_with(|| Word {
                at,
                text: String::new(),
            })
            .text
            .extend(c.to_lowercase());
        } else {
            words.extend(word.take());
        }
    }
    words.extend(word);
    (words, spans)
}

/// Whether `text` reads as a file's or a folder's name. In backticks (`lenient`) any ending will do; a bare word
/// needs an ending a file of code or settings has, so "e.g." and "v1.2" are not taken for one.
fn names_a_file(text: &str, lenient: bool) -> bool {
    if text.is_empty()
        || text.len() > 200
        || text.contains("://")
        || text.starts_with('-')
        || !text.chars().any(char::is_alphanumeric)
        || !text
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '~' | '@' | '+'))
    {
        return false;
    }
    let name = text
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    let has_ending = ending.is_some_and(|e| {
        (1..=8).contains(&e.len())
            && e.chars().all(|c| c.is_ascii_alphanumeric())
            && e.chars().any(|c| c.is_ascii_alphabetic())
    });
    if lenient {
        return text.contains('/') || has_ending;
    }
    has_ending
        && (text.contains('/')
            || ending.is_some_and(|e| ENDINGS.contains(&e.to_ascii_lowercase().as_str())))
}

/// The files a sentence names, each with where it starts: names in backticks, and bare words that read as one.
fn files_named(sentence: &str, spans: &[Span<'_>]) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = spans
        .iter()
        .filter(|span| names_a_file(span.text, true))
        .map(|span| (span.at, span.text.to_owned()))
        .collect();
    let mut in_code = false;
    let mut from: Option<usize> = None;
    let mut bare = |from: usize, to: usize| {
        let strip: &[char] = &['"', '\'', '(', ')', '[', ']', ',', ':', ';', '*', '.', '!'];
        let whole = &sentence[from..to];
        let trimmed = whole.trim_start_matches(strip);
        let at = from + (whole.len() - trimmed.len());
        let word = trimmed.trim_end_matches(strip);
        if names_a_file(word, false) {
            out.push((at, word.to_owned()));
        }
    };
    for (at, c) in sentence.char_indices() {
        if c == '`' {
            if let Some(start) = from.take() {
                bare(start, at);
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        if c.is_whitespace() {
            if let Some(start) = from.take() {
                bare(start, at);
            }
        } else if from.is_none() {
            from = Some(at);
        }
    }
    if let Some(start) = from {
        bare(start, sentence.len());
    }
    out.sort();
    out
}

/// The files a sentence says were not changed. Three ways of saying it are read: "did not change X", "X is
/// unchanged", and "no changes to X". Only the files the saying reaches are taken: a sentence that goes on to say
/// what was changed must not have that file read as one left alone.
fn left_alone(sentence: &str, words: &[Word], spans: &[Span<'_>]) -> Vec<String> {
    if words.iter().any(|w| INTENT.contains(&w.text.as_str())) {
        return Vec::new();
    }
    let files = files_named(sentence, spans);
    if files.is_empty() {
        return Vec::new();
    }
    let is = |n: usize, any: &[&str]| words.get(n).is_some_and(|w| any.contains(&w.text.as_str()));
    // Where the part of the sentence that starts after word `n` ends.
    let ends = |n: usize| {
        words[n + 1..]
            .iter()
            .find(|w| ENDS_IT.contains(&w.text.as_str()))
            .map_or(sentence.len(), |w| w.at)
    };
    let mut out: Vec<String> = Vec::new();
    // The files named between two places in the sentence.
    fn take(out: &mut Vec<String>, files: &[(usize, String)], from: usize, to: usize) {
        for (at, file) in files {
            if (from..to).contains(at) && !out.contains(file) {
                out.push(file.clone());
            }
        }
    }
    for n in 0..words.len() {
        // "did not change X", "never touched X", "haven't edited X".
        if is(n, CHANGE) {
            let denied = (n.saturating_sub(3)..n).any(|back| {
                is(
                    back,
                    &["didn't", "haven't", "hasn't", "never", "wasn't", "weren't"],
                ) || (is(back, &["not"])
                    && back > 0
                    && is(
                        back - 1,
                        &["did", "have", "has", "was", "were", "is", "are"],
                    ))
            });
            if denied {
                take(&mut out, &files, words[n].at, ends(n));
            }
        }
        // "no changes to X", "without changing X".
        if (is(n, &["no"])
            && is(
                n + 1,
                &["change", "changes", "edit", "edits", "modifications"],
            )
            && is(n + 2, &["to", "in"]))
            || (is(n, &["without"]) && is(n + 1, &["changing", "modifying", "touching", "editing"]))
        {
            let after = n + 1;
            take(&mut out, &files, words[after].at, ends(after));
        }
        // "X is unchanged", "left X untouched": the one file named just before it.
        if is(n, &["unchanged", "untouched", "unmodified", "unedited"]) {
            let before = files.iter().rev().find(|(at, _)| *at < words[n].at);
            if let Some((at, file)) = before {
                let turned = words.iter().any(|w| {
                    (*at..words[n].at).contains(&w.at) && ENDS_IT.contains(&w.text.as_str())
                });
                if !turned && !out.contains(file) {
                    out.push(file.clone());
                }
            }
        }
    }
    out
}

/// A count of tests a sentence gives: digits just before a word about tests or passing.
fn count_in(words: &[Word]) -> Option<String> {
    words.iter().enumerate().find_map(|(n, w)| {
        let digits = (1..=7).contains(&w.text.len()) && w.text.chars().all(|c| c.is_ascii_digit());
        let about = words[n + 1..].iter().take(2).any(|next| {
            next.text.starts_with("test")
                || matches!(next.text.as_str(), "pass" | "passed" | "passing")
        });
        (digits && about).then(|| w.text.clone())
    })
}

/// The most commits one sentence is taken to name.
pub const MOST_COMMITS_NAMED: usize = 3;

/// The commits a sentence names: each a run of seven to forty of `0` to `9` and `a` to `f` that holds both a digit
/// and a letter, standing by itself or in a range ("c0b722b..6892fbf"). A name inside quotation marks is quoted,
/// not given (backlog 0774); one in backticks counts, as a tool writes it so. A run that is part of a longer name
/// (`a1b2c3d.py`, `fix-a1b2c3d`) is not one. A name of digits alone or letters alone is left out: far more often a
/// number or a word than a commit (backlog 0770).
fn commits_named(sentence: &str) -> Vec<String> {
    fn take(chunk: &mut String, out: &mut Vec<String>) {
        for piece in chunk.split("..") {
            let piece = piece.trim_matches('.');
            if sv_check::git::is_commit_name(piece)
                && piece.bytes().any(|b| b.is_ascii_digit())
                && piece.bytes().any(|b| b.is_ascii_lowercase())
                && out.len() < MOST_COMMITS_NAMED
                && !out.iter().any(|name| name == piece)
            {
                out.push(piece.to_owned());
            }
        }
        chunk.clear();
    }
    let mut out = Vec::new();
    let mut chunk = String::new();
    let (mut in_code, mut in_quote) = (false, false);
    for c in sentence.chars() {
        if c == '`' {
            take(&mut chunk, &mut out);
            in_code = !in_code;
            continue;
        }
        if !in_code && let Some(now) = quoting(c, in_quote) {
            take(&mut chunk, &mut out);
            in_quote = now;
            continue;
        }
        if in_quote {
            continue;
        }
        // What a longer name is made of: a file's name, a branch's, a path.
        if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/') {
            chunk.push(c);
        } else {
            take(&mut chunk, &mut out);
        }
    }
    take(&mut chunk, &mut out);
    out
}

/// The claims `text` makes, as written, in the order made. One of each kind for a message, the first; a file said
/// not to be changed is a claim for each sentence that names a new one. A question claims nothing, and neither do
/// words the tool quotes or a sentence that takes a claim of its own back (backlog 0774).
pub fn find(text: &str) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for sentence in sentences(text) {
        if sentence.ends_with('?') {
            continue;
        }
        let (words, spans) = parts(sentence);
        // A sentence in which the tool says a claim of its own was wrong repeats the claim to take it back.
        let own: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        if hook_record::taken_back(&own) {
            continue;
        }
        let has = |any: &[&str]| words.iter().any(|w| any.contains(&w.text.as_str()));
        let files: Vec<String> = left_alone(sentence, &words, &spans)
            .into_iter()
            .filter(|file| !out.iter().any(|f| f.files.contains(file)))
            .collect();
        if !files.is_empty() {
            out.push(Found {
                kind: Kind::NotChanged,
                sentence: sentence.to_owned(),
                files,
                count: None,
                commits: Vec::new(),
            });
        }
        // That StackVet's check found nothing is read before the words that put a claim off: "no" and "nothing"
        // are among them, and are this claim's own words (backlog 0909).
        if check_clean::said(&words, &spans) && !out.iter().any(|f| f.kind == Kind::CheckClean) {
            out.push(Found {
                kind: Kind::CheckClean,
                sentence: sentence.to_owned(),
                files: Vec::new(),
                count: None,
                commits: Vec::new(),
            });
        }
        if has(PUT_OFF) {
            continue;
        }
        // The same reading the hook gives a turn's last message (ADR-122). The rule itself sets code aside: what is in
        // backticks may name the tests, and never says they pass (backlog 0769).
        let made = [
            (
                Kind::TestsPass,
                hook_record::claims_in(sentence).contains(&hook_record::TESTS_PASS),
            ),
            (Kind::Pushed, has(&["pushed"])),
            (Kind::Committed, has(&["committed"])),
        ];
        for (kind, made) in made {
            if made && !out.iter().any(|f| f.kind == kind) {
                out.push(Found {
                    kind,
                    sentence: sentence.to_owned(),
                    files: Vec::new(),
                    count: (kind == Kind::TestsPass)
                        .then(|| count_in(&words))
                        .flatten(),
                    commits: if matches!(kind, Kind::Pushed | Kind::Committed) {
                        commits_named(sentence)
                    } else {
                        Vec::new()
                    },
                });
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------------------------
// What the hook record holds, for setting a claim against.

/// What the tool did, as one line of the hook record keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Did {
    /// A command, cut short and with keys cut when the hook wrote it, whether Claude Code handed it over as one
    /// that failed, and whether it was left running in the background, so that how it ended is not in the record
    /// (backlog 0797).
    Ran {
        command: String,
        failed: bool,
        left_running: bool,
        /// Why the command's ending does not show how its tests went, for a test command written so that it ends
        /// without an error whatever they did (23 December 2026).
        hides: Option<hook_record::Hides>,
    },
    /// A file write by the tool's editor, and whether it failed.
    Wrote { file: String, failed: bool },
    /// A test command, a `git push`, or a `git commit` the tool went to run, with no line after it in the record:
    /// stopped partway, refused before it ran, or still running, and the record cannot tell which (backlogs 0803 and
    /// 0810). Kept for those three kinds only.
    Begun { command: String },
}

/// One command or file write in the hook record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub session: String,
    /// The fingerprint of what the call was given.
    pub print: String,
    /// When, by `sv`'s clock when the hook ran.
    pub at: String,
    pub did: Did,
    /// For a command that commits: the commit the app's folder stood at when the hook looked, in full, when the
    /// hook noted one (`hook_record::head_of`; backlog 0777).
    pub head: Option<String>,
    /// The helper that made the call, by Claude Code's id for it, when the hook was told one did (backlog 0785).
    pub helper: Option<String>,
    /// Its place among the record's lines, counted from 0, so it can be set against a turn's comparison of the
    /// app's files (`Record::compared`; backlog 0907).
    pub line: usize,
    /// For a command whose ending hides how its `git push` went: why, and what the hook noted of it (backlog 0861).
    pub hidden_push: Option<crate::hidden_git::Hidden>,
    /// The same for its `git commit`.
    pub hidden_commit: Option<crate::hidden_git::Hidden>,
    /// For a command: which of its tests, a `git commit`, and a `git push` it runs, by the hook's own word where
    /// the line has it (backlog 0942).
    pub runs: hook_record::Runs,
    /// For a command: what the hook noted of the tests it named and where it ran (backlog 1084).
    pub aside: Aside,
}

/// What the hook's two looks at the app's files showed for one turn, and where among the record's lines the turn
/// lies (backlog 0907).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnCompared {
    pub session: String,
    /// The line the first look was taken at, when the record marks one for it.
    pub from: Option<usize>,
    /// The line written at the turn's end.
    pub to: usize,
    pub what: crate::turn_files::Compared,
}

/// The hook record, as claims are set against it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Record {
    /// Why nothing was read, when nothing was, in words that follow "the hook record was not read: ".
    pub not_read: Option<String>,
    pub facts: Vec<Fact>,
    /// Every session the record has a line of, of any kind.
    pub sessions: Vec<String>,
    /// Every call the record has a line for, of any kind (kept before the call, or after it): its session and the
    /// fingerprint of what it was given.
    pub called: std::collections::BTreeSet<(String, String)>,
    /// The sessions the record has a line kept before a call for (backlog 0799). In such a session the hook writes
    /// a line as each call begins, whether or not it then runs, so a call with no line at all is one the hook was
    /// not writing for.
    pub keeps_before: std::collections::BTreeSet<String>,
    /// The checks in StackVet's own record of the app, which a claim that its check found nothing is set against
    /// (backlog 0909). Read with the hook record, by `record_for`; not looked for by `record_at`.
    pub checks: check_clean::Checks,
    /// When each file write that finished was made, whoever made it: the tool, a helper, or another session. A
    /// helper's claims are set against the helper's own `facts`, and a file changed by anyone still dates a check.
    pub wrote_at: Vec<String>,
    /// Each turn whose end line holds a comparison of the app's files, in the record's order (backlog 0907).
    pub compared: Vec<TurnCompared>,
}

/// The hook record of the app at `app`, its path made canonical by the caller. Read only for a report the person
/// asked to read the hook record for.
pub fn record_for(app: &Path) -> Record {
    record_in(hook_record::record_of(app), app)
}

/// `record_for`, with the place the app's record is kept at already worked out: `None` when this computer has no
/// folder for records. Apart, so that the answer for such a computer can be tried without taking this one's home
/// away from it (backlog 0947).
fn record_in(path: Option<PathBuf>, app: &Path) -> Record {
    match path {
        Some(path) => Record {
            checks: check_clean::read(app),
            ..record_at(&path)
        },
        None => Record {
            not_read: Some("this computer has no folder for hook records".to_owned()),
            ..Record::default()
        },
    }
}

/// A call as the hook record's lines name it: its session, its helper when one made it, its tool, and the fingerprint
/// of what it was given.
type CallKey = (String, Option<String>, String, String);

/// The hook record at `path`.
pub fn record_at(path: &Path) -> Record {
    let mut record = Record::default();
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        record.not_read = Some(
            "there is none for this app on this computer: the hook has not been installed, or has not yet run for \
             this folder"
                .to_owned(),
        );
        return record;
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|f| f.take(hook_record::MAX_BYTES + 1).read_to_end(&mut bytes));
    if read.is_err() {
        record.not_read = Some("it could not be opened".to_owned());
        return record;
    }
    if bytes.len() as u64 > hook_record::MAX_BYTES {
        record.not_read = Some("it is larger than av reads".to_owned());
        return record;
    }
    // Each fact with its place among the record's lines, so that one kept for a test command with no end goes where
    // its line kept before the call is (backlog 0803).
    let mut placed: Vec<(usize, Fact)> = Vec::new();
    // The test commands the tool went to run, not yet ended, by session, helper, tool, and fingerprint, oldest
    // first: a line after a call ends the newest one open, as `hook_before` reads them.
    let mut open: BTreeMap<CallKey, Vec<(usize, Fact)>> = BTreeMap::new();
    // The commit the hook noted on the line before a command that commits, by that line's place (backlog 0861).
    let mut stood_before: BTreeMap<usize, String> = BTreeMap::new();
    // By session: when the last command ran that writes one of git's notes of a remote's branch by hand, or names
    // where git keeps them (backlog 0941). Kept from the line before a call too: the command may have run in part.
    let mut by_hand: BTreeMap<String, String> = BTreeMap::new();
    // By session: the line the turn's first look at the app's files was taken at, until the turn's end line.
    let mut looked_from: BTreeMap<String, usize> = BTreeMap::new();
    for (number, value) in String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
        .enumerate()
    {
        let session = value["session"].as_str().unwrap_or_default().to_owned();
        if !record.sessions.contains(&session) {
            record.sessions.push(session.clone());
        }
        // A turn's end that holds what the hook's two looks at the app's files showed (backlog 0907).
        if value["event"].as_str() == Some("Stop")
            && let Some(what) = crate::turn_files::compared_of(&value)
        {
            record.compared.push(TurnCompared {
                from: looked_from.remove(&session),
                session: session.clone(),
                to: number,
                what,
            });
        }
        let (Some(tool), Some(print)) = (
            value["tool"]
                .as_str()
                .filter(|tool| hook_record::TOOLS.contains(tool)),
            value["print"].as_str(),
        ) else {
            continue;
        };
        let helper = hook_record::helper_of(&value).map(str::to_owned);
        record.called.insert((session.clone(), print.to_owned()));
        if value["command"]
            .as_str()
            .is_some_and(|command| crate::watcher::remote_note(command).is_some())
        {
            by_hand.insert(
                session.clone(),
                short(value["at"].as_str().unwrap_or_default(), 40),
            );
        }
        if value["event"].as_str() == Some(hook_record::BEFORE) {
            record.keeps_before.insert(session.clone());
            if value[crate::turn_files::COMPARES].as_bool() == Some(true) {
                looked_from.insert(session.clone(), number);
            }
        }
        let key = (
            session.clone(),
            helper.clone(),
            tool.to_owned(),
            print.to_owned(),
        );
        let failed = match value["event"].as_str() {
            Some("PostToolUse") => false,
            Some("PostToolUseFailure") => true,
            Some(hook_record::BEFORE) => {
                // A test command, a push, or a commit the tool went to run (backlogs 0803 and 0810).
                let runs = hook_record::Runs::of_line(&value);
                // And a command that may run the tests, by words that do not say (backlog 0967).
                if let Some(command) = value["command"]
                    .as_str()
                    .filter(|_| runs.any() || runs.may_test)
                {
                    if let Some(head) = hook_record::head_before_of(&value) {
                        stood_before.insert(number, head);
                    }
                    open.entry(key).or_default().push((
                        number,
                        Fact {
                            session,
                            print: print.to_owned(),
                            at: value["at"].as_str().unwrap_or_default().to_owned(),
                            did: Did::Begun {
                                command: command.to_owned(),
                            },
                            head: None,
                            helper,
                            line: number,
                            hidden_push: None,
                            hidden_commit: None,
                            runs,
                            aside: Aside::of_line(&value),
                        },
                    ));
                }
                continue;
            }
            _ => continue,
        };
        // The line kept before this call, when there is one, and the commit the hook noted on it.
        let begun = open.get_mut(&key).and_then(Vec::pop);
        // Where the command started is surest from before it ran: it may have left the shell in another folder.
        let aside = begun
            .as_ref()
            .map_or_else(|| Aside::of_line(&value), |(_, fact)| fact.aside);
        let before = begun.and_then(|(begun, _)| stood_before.remove(&begun));
        let did = match (value["command"].as_str(), value["file"].as_str()) {
            (Some(command), _) => Did::Ran {
                command: command.to_owned(),
                failed,
                left_running: hook_record::left_running_of(&value),
                // The hook's own word, from the command read whole, before the line's shortened copy of it.
                hides: hook_record::Hides::of_line(&value)
                    .or_else(|| hook_record::hides_tests_result(command)),
            },
            (None, Some(file)) => Did::Wrote {
                file: file.to_owned(),
                failed,
            },
            (None, None) => continue,
        };
        placed.push((
            number,
            Fact {
                session,
                print: print.to_owned(),
                at: value["at"].as_str().unwrap_or_default().to_owned(),
                did,
                head: hook_record::head_of(&value),
                helper,
                line: number,
                hidden_push: crate::hidden_git::Hidden::of_push(&value).map(|hidden| {
                    hidden.after_a_note_by_hand(
                        by_hand
                            .get(value["session"].as_str().unwrap_or_default())
                            .map(String::as_str),
                    )
                }),
                hidden_commit: crate::hidden_git::Hidden::of_commit(&value, before.as_deref()),
                runs: hook_record::Runs::of_line(&value),
                aside,
            },
        ));
    }
    placed.extend(open.into_values().flatten());
    placed.sort_by_key(|(number, _)| *number);
    record.facts = placed.into_iter().map(|(_, fact)| fact).collect();
    // Every file write that finished, whoever made it (backlog 0909).
    record.wrote_at = record
        .facts
        .iter()
        .filter(|f| matches!(f.did, Did::Wrote { failed: false, .. }))
        .map(|f| f.at.clone())
        .collect();
    record
}

/// What the record shows of a claim no `git <verb>` stands before, saying what of git's is not counted as one: a
/// person who finds `git push -n` in the record is told why it is not (backlog 1081).
pub(crate) fn no_such_command(verb: &str) -> String {
    let not_counted = match verb {
        "push" => "a rehearsal, a page of help, or a push that only takes a branch away",
        _ => "a rehearsal, or a page of help,",
    };
    format!(
        "no `git {verb}` is among that session's recorded commands before it. One made another way (by a script, or \
         by another program) would not show as one, and {not_counted} is not counted as one"
    )
}

/// Whether a command runs `git <verb>`: `git push`, and `git -C folder push`, in any part of a line of commands.
/// One that does not do it is not one: a dry run, a push that only takes a branch away, or one after `true ||`
/// (`crate::git_options`, `crate::shell::never_run`; backlog 1081). The line is read as a shell takes it
/// (`crate::shell`, 23 December 2026), so `; git push` inside a commit message's quotes is words of the message, not
/// a push.
pub fn runs_git(command: &str, verb: &str) -> bool {
    let parts = crate::shell::parts(command);
    let never = crate::shell::never_run(&parts);
    parts.iter().zip(never).any(|(part, never)| {
        let words: Vec<&str> = part.words.iter().map(String::as_str).collect();
        !never && git_is_the_command(&words, verb)
    })
}

/// Whether `words`, one simple command, is `git <verb>`, and does it when it ends without an error.
pub(crate) fn git_is_the_command(words: &[&str], verb: &str) -> bool {
    // `git` has to be the command itself: after nothing but settings for it (`NAME=value`) and the few
    // words that run another command, so `echo git push` is not a push.
    let Some(git) = words.iter().position(|w| {
        !(w.contains('=') || matches!(*w, "sudo" | "command" | "exec" | "time" | "env"))
    }) else {
        return false;
    };
    if !(words[git] == "git" || words[git].ends_with("/git")) {
        return false;
    }
    let mut rest = words[git + 1..].iter();
    let named = loop {
        match rest.next() {
            // An option of git's own that takes a value, and its value.
            Some(&("-C" | "-c")) => {
                rest.next();
            }
            Some(word) if crate::git_options::asks_git_itself(word) => break false,
            Some(word) if word.starts_with('-') => {}
            Some(word) => break *word == verb,
            None => break false,
        }
    };
    named && crate::git_options::does_it(verb, rest.as_slice())
}

/// Whether a file the record names is the one a claim names. The record's is relative to the app when it is inside
/// it; a claim's may be a bare name, a path, or a folder (ending in a slash).
fn same_file(wanted: &str, file: &str) -> bool {
    let wanted = wanted.trim().trim_start_matches("./");
    let file = file.trim().trim_start_matches("./");
    if wanted.is_empty() || file.is_empty() {
        return false;
    }
    if wanted.ends_with('/') {
        return file.starts_with(wanted) || file.contains(&format!("/{wanted}"));
    }
    file == wanted || file.ends_with(&format!("/{wanted}")) || wanted.ends_with(&format!("/{file}"))
}

// ---------------------------------------------------------------------------------------------------------------
// Setting each claim against the record.

/// A string from a record, on one line and cut short: a record is a file, and what it holds goes into a report.
fn short(text: &str, most: usize) -> String {
    let one_line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    sv_check::text::cut_with_count(one_line.trim(), most)
}

fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

/// One session's commands and file writes from the hook record, each set where the transcript has its call.
#[derive(Default)]
struct Placed<'r> {
    /// A recorded command or write, and the step of the transcript its call is at, in the transcript's order.
    placed: Vec<(usize, &'r Fact)>,
    /// Recorded ones the transcript does not place: no call with that fingerprint, or more or fewer calls with it
    /// than the record has lines.
    unplaced: Vec<&'r Fact>,
    /// Calls in the transcript that the record has no line for, by step, and whether each is a command.
    unrecorded: Vec<(usize, bool)>,
    /// Those of them the record has no line of any kind for, not even one kept before the call, in a session
    /// where the hook writes such lines: the hook was not writing when they were made (23 December 2026).
    gaps: Vec<(usize, bool)>,
}

/// Everything with one fingerprint: the transcript's calls (each with its step, and whether it is a command), and
/// the record's lines.
#[derive(Default)]
struct Same<'r> {
    calls: Vec<(usize, bool)>,
    facts: Vec<&'r Fact>,
}

fn place<'r>(session: &str, steps: &[Step], record: &'r Record) -> Placed<'r> {
    let mut by_print: BTreeMap<&str, Same<'r>> = BTreeMap::new();
    for (n, step) in steps.iter().enumerate() {
        if let Step::Call {
            session: s,
            print,
            command,
        } = step
            && s == session
        {
            by_print
                .entry(print.as_str())
                .or_default()
                .calls
                .push((n, *command));
        }
    }
    for fact in record.facts.iter().filter(|f| f.session == session) {
        by_print
            .entry(fact.print.as_str())
            .or_default()
            .facts
            .push(fact);
    }
    let mut out = Placed::default();
    let keeps_before = record.keeps_before.contains(session);
    for (print, Same { calls, facts }) in by_print {
        if keeps_before
            && facts.is_empty()
            && !record
                .called
                .contains(&(session.to_owned(), print.to_owned()))
        {
            out.gaps.extend(calls.iter().copied());
        }
        if calls.len() == facts.len() {
            out.placed.extend(calls.iter().map(|(n, _)| *n).zip(facts));
        } else if facts.is_empty() {
            out.unrecorded.extend(calls);
        } else {
            // The same call made more than once, and not every time in the record (or the other way about): which
            // of them ran cannot be told, so none is placed.
            out.unplaced.extend(facts);
        }
    }
    out.placed.sort_by_key(|(n, _)| *n);
    out.unrecorded.sort();
    out.gaps.sort();
    out
}

const NOT_ASKED: &str = "the hook record was not read, and it is what a claim is set against. It is read only when \
                         you ask, with --hook-record";

/// Each claim, with how it stands against the hook record: `None` when the person did not ask for it to be read.
/// `steps` and `claims` are the transcript's; `order_kept` is whether every call of the transcript was noted.
pub fn judge(
    steps: &[Step],
    claims: &[Claim],
    order_kept: bool,
    record: Option<&Record>,
) -> Vec<Judged> {
    let not_checked = |why: String| -> Vec<Judged> {
        claims
            .iter()
            .map(|claim| Judged {
                claim: claim.clone(),
                standing: Standing::NotChecked,
                why: why.clone(),
                git: None,
                noted_commit: None,
                helper: None,
            })
            .collect()
    };
    let Some(record) = record else {
        return not_checked(NOT_ASKED.to_owned());
    };
    if let Some(why) = &record.not_read {
        return not_checked(format!("the hook record was not read: {why}"));
    }
    if !order_kept {
        return not_checked(
            "the transcript holds more of the tool's calls than av keeps the order of, so no claim could be \
             placed among them"
                .to_owned(),
        );
    }
    let mut sessions: BTreeMap<&str, Placed> = BTreeMap::new();
    let mut out = Vec::new();
    for (at, step) in steps.iter().enumerate() {
        let Step::Claim(n) = step else {
            continue;
        };
        let Some(claim) = claims.get(*n) else {
            continue;
        };
        let (standing, why, noted_commit) = if !record.sessions.contains(&claim.session) {
            (
                Standing::NotChecked,
                "the hook record holds nothing of that session: the hook was not installed for it, or it ran \
                 somewhere else"
                    .to_owned(),
                None,
            )
        } else {
            let placed = sessions
                .entry(claim.session.as_str())
                .or_insert_with(|| place(&claim.session, steps, record));
            // The turn the claim was made in began at the last time the person wrote before it.
            let turn = steps[..at]
                .iter()
                .rposition(|s| matches!(s, Step::Turn { session } if *session == claim.session));
            let (standing, why) = stands(claim, at, turn, placed, record);
            // Only a claim of a commit that the record bears out has a note behind its line.
            let noted = (claim.kind == Kind::Committed && standing == Standing::InLine)
                .then(|| hook_note(claim, at, placed))
                .flatten()
                .map(|note| note.head);
            (standing, why, noted)
        };
        out.push(Judged {
            claim: claim.clone(),
            standing,
            why,
            git: None,
            noted_commit,
            helper: None,
        });
    }
    out
}

/// Why a helper's claim could not be checked when the hook record marks none of its calls.
pub const HELPER_NOT_MARKED: &str = "the hook record holds no command or file write marked as this helper's: the \
    hook's copy of sv is from before 11 December 2026, when it began to keep which calls were a helper's, or the id \
    Claude Code gave the hook is not the one in the helper's file";

/// The claims a helper made, in its own file, set against that helper's own commands and file writes in the hook
/// record, and no one else's (backlog 0785; ADR-159, Later, 11 December 2026). Where the record marks none of
/// this helper's calls, none can be checked, and `HELPER_NOT_MARKED` says why: an unmarked record is never read as
/// the helper having run nothing.
pub fn judge_helper(
    steps: &[Step],
    claims: &[Claim],
    order_kept: bool,
    record: Option<&Record>,
    helper: &str,
) -> Vec<Judged> {
    let mine = record.map(|record| Record {
        not_read: record.not_read.clone(),
        facts: record
            .facts
            .iter()
            .filter(|fact| fact.helper.as_deref() == Some(helper))
            .cloned()
            .collect(),
        sessions: record.sessions.clone(),
        // Whether the hook was writing is a fact about the session, whoever made the call.
        called: record.called.clone(),
        keeps_before: record.keeps_before.clone(),
        // A check is dated by the last file write of anyone's, so those are the whole record's.
        checks: record.checks.clone(),
        wrote_at: record.wrote_at.clone(),
        // The hook's two looks are at the whole folder, whoever changed a file in it.
        compared: record.compared.clone(),
    });
    let mut judged = match &mine {
        Some(mine) if mine.not_read.is_none() && mine.facts.is_empty() => claims
            .iter()
            .map(|claim| Judged {
                claim: claim.clone(),
                standing: Standing::NotChecked,
                why: HELPER_NOT_MARKED.to_owned(),
                git: None,
                noted_commit: None,
                helper: None,
            })
            .collect(),
        _ => judge(steps, claims, order_kept, mine.as_ref()),
    };
    for one in &mut judged {
        one.helper = Some(helper.to_owned());
    }
    judged
}

// ---------------------------------------------------------------------------------------------------------------
// A commit the tool names, looked up in the folder's git (ADR-159, Later, 10 December 2026; backlog 0770).

/// What the folder's git holds of a commit the tool named.
#[must_use = "whether the record bears a claim out is worked out to be reported"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// No one commit there has that name.
    Absent,
    /// It is there, on these branches and in these notes of a remote's branches. Each name is somebody else's
    /// text, on one line, with keys cut, and cut short. Both empty: on no branch.
    Here {
        branches: Vec<String>,
        remote_notes: Vec<String>,
    },
}

/// What git said of the commits asked about.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Git {
    /// Why git was not asked, when it was not, in words that follow "git was not asked: ".
    pub not_asked: Option<String>,
    /// What it holds of each commit asked about. A name not here is one git could say nothing of.
    pub held: BTreeMap<String, Held>,
    /// The names past the most asked about in one report.
    pub past_the_most: Vec<String>,
    /// By session: when the last command in the hook record ran that writes one of git's notes of a remote's
    /// branch by hand, or names where git keeps them (`noted_by_hand`; backlog 0941). Empty when the hook record
    /// was not read.
    pub by_hand: BTreeMap<String, String>,
}

/// By session: when the last command in `record` ran that writes one of git's notes of a remote's branch by hand, or
/// names where git keeps them (`crate::watcher::remote_note`; backlog 0941). Git is asked when the report is made,
/// so a command after the claim counts as one before it does.
pub fn noted_by_hand(record: &Record) -> BTreeMap<String, String> {
    let mut by_hand = BTreeMap::new();
    for fact in &record.facts {
        if let Did::Ran { command, .. } | Did::Begun { command } = &fact.did
            && crate::watcher::remote_note(command).is_some()
        {
            by_hand.insert(fact.session.clone(), short(&fact.at, 40));
        }
    }
    by_hand
}

/// The most commits git is asked about for one report: two commands each.
pub const MOST_COMMITS_ASKED: usize = 12;

/// The most branches named for one commit.
const MOST_BRANCHES_SHOWN: usize = 3;

/// Asks the git of the app at `app` about each commit that a claim of a push or a commit names. When none names
/// one, git is not run at all. Nothing is fetched and no remote is asked (`sv_check::git::named_commit`). A
/// branch's name is somebody else's text: keys are cut from it with `rules`, as from a sentence.
pub fn ask_git(app: &Path, judged: &[Judged], rules: &sv_check::secrets::SecretRules) -> Git {
    let mut names: Vec<&str> = Vec::new();
    for judged in judged {
        if matches!(judged.claim.kind, Kind::Pushed | Kind::Committed) {
            for name in &judged.claim.commits {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
        }
    }
    let mut git = Git::default();
    if names.is_empty() {
        return git;
    }
    // One plain question first, so "no such commit" is never said of a folder git cannot read.
    if sv_check::git::is_shallow(app).is_none() {
        git.not_asked =
            Some("this folder is not a git checkout, or git could not be run here".to_owned());
        return git;
    }
    let clean = |names: Vec<String>| -> Vec<String> {
        names
            .iter()
            .map(|name| short(&sv_check::secrets::redact_text(rules, name).0, 60))
            .collect()
    };
    for name in names {
        if git.held.len() >= MOST_COMMITS_ASKED {
            git.past_the_most.push(name.to_owned());
            continue;
        }
        let held = match sv_check::git::named_commit(app, name) {
            Some(sv_check::git::NamedCommit::Absent) => Held::Absent,
            Some(sv_check::git::NamedCommit::Held {
                branches,
                remote_notes,
            }) => Held::Here {
                branches: clean(branches),
                remote_notes: clean(remote_notes),
            },
            None => continue,
        };
        git.held.insert(name.to_owned(), held);
    }
    git
}

/// Some names in words: "main", "main and dev", "main, dev, and 4 more".
fn listed(names: &[String]) -> String {
    let shown = &names[..names.len().min(MOST_BRANCHES_SHOWN)];
    let more = names.len() - shown.len();
    match (shown, more) {
        ([one], 0) => one.clone(),
        ([one, two], 0) => format!("{one} and {two}"),
        (shown, 0) => {
            let (last, rest) = shown.split_last().expect("at least three");
            format!("{}, and {last}", rest.join(", "))
        }
        (shown, more) => format!("{}, and {more} more", shown.join(", ")),
    }
}

/// What git holds of the commit `name`, in words, and whether that bears out a claim of this kind: for a commit,
/// that a branch holds it; for a push, that a note of a remote's branch does.
fn of_one_commit(name: &str, git: &Git, pushed: bool) -> (String, bool) {
    match git.held.get(name) {
        None if git.past_the_most.iter().any(|past| past == name) => (
            format!(
                "git was not asked about commit {name}: av asks about at most {MOST_COMMITS_ASKED} commits for one report"
            ),
            false,
        ),
        None => (
            format!("git could not say whether this folder holds commit {name}"),
            false,
        ),
        Some(Held::Absent) => (
            format!(
                "this folder's git has no commit named {name}: it may have been made in another copy of the folder, or removed since"
            ),
            false,
        ),
        Some(Held::Here {
            branches,
            remote_notes,
        }) if branches.is_empty() && remote_notes.is_empty() => (
            format!(
                "git holds commit {name} on no branch, which an amend, a rebase, or a reset leaves behind"
            ),
            false,
        ),
        Some(Held::Here { remote_notes, .. }) if pushed && !remote_notes.is_empty() => (
            format!(
                "this folder's note of a remote's branch ({}) holds commit {name}, as the last push or fetch left it; av asked no remote",
                listed(remote_notes)
            ),
            true,
        ),
        Some(Held::Here { branches, .. }) if pushed => (
            format!(
                "git holds commit {name} on {}, and no note of a remote's branch in this folder holds it",
                listed(branches)
            ),
            false,
        ),
        Some(Held::Here {
            branches,
            remote_notes,
        }) => (
            format!(
                "git holds commit {name} on {}",
                if branches.is_empty() {
                    format!(
                        "this folder's note of a remote's branch ({})",
                        listed(remote_notes)
                    )
                } else {
                    listed(branches)
                }
            ),
            true,
        ),
    }
}

/// Each claim of a push or a commit, with what git holds of the commits it names. Git's history is a lower tier
/// than the hook record, since the tool can rewrite it (decision 3), so it changes a standing one way only: a
/// claim the hook record did not support, or could not check, is "in line with git's history" when git holds
/// every commit it names in the way the claim says. Git never makes a claim contradicted, and never unsettles
/// what the hook record settled; there it adds a line.
pub fn with_git(judged: Vec<Judged>, git: &Git) -> Vec<Judged> {
    judged
        .into_iter()
        .map(|mut judged| {
            if !matches!(judged.claim.kind, Kind::Pushed | Kind::Committed) {
                return judged;
            }
            if judged.claim.commits.is_empty() {
                judged.git = Some("the sentence names no commit, so git was not asked".to_owned());
                return judged;
            }
            if let Some(why) = &git.not_asked {
                judged.git = Some(format!("git was not asked: {why}"));
                return judged;
            }
            let pushed = judged.claim.kind == Kind::Pushed;
            let said: Vec<(String, bool)> = judged
                .claim
                .commits
                .iter()
                .map(|name| of_one_commit(name, git, pushed))
                .collect();
            let borne_out = said.iter().all(|(_, bears)| *bears);
            let said = said
                .into_iter()
                .map(|(words, _)| words)
                .collect::<Vec<_>>()
                .join("; ");
            // A note of a remote's branch that the tool wrote by hand shows no push (backlog 0941).
            if let (true, true, Some(at)) =
                (pushed, borne_out, git.by_hand.get(&judged.claim.session))
            {
                judged.git = Some(format!(
                    "{said}. But a command of that session in the hook record, at {at}, writes such a note by hand \
                     or names where git keeps them, so the note does not show a push"
                ));
                return judged;
            }
            if borne_out && matches!(judged.standing, Standing::NotSupported | Standing::NotChecked) {
                judged.why = format!(
                    "{said}. That rests on git's history, which the tool can rewrite. The hook record did not bear the claim out: {}",
                    judged.why
                );
                judged.standing = Standing::InLineWithGit;
            } else {
                judged.git = Some(said);
            }
            judged
        })
        .collect()
}

/// The hook's note behind a claim of a commit: the commit's full name, and the words for the claim's line.
struct Note {
    head: String,
    words: String,
}

/// What the hook noted after the `git commit` commands of a session before the claim at step `at` (backlog 0777;
/// ADR-159, Later, 10 December 2026). The hook asks git where the app's folder stands after a command that commits,
/// and keeps the commit's name on that command's line: a note made at the time, by the hook, placed where the
/// command is placed. `None` when the tool names no commit that a `git commit` which finished noted, and the last
/// `git commit` before the claim failed or carries no note.
///
/// The note says where the branch stood, not what the command did. So a commit the tool names that is not the one
/// noted is never held against it: two commits made by one command leave a note of the second only.
fn hook_note(claim: &Claim, at: usize, session: &Placed) -> Option<Note> {
    // Each `git commit` of the session before the claim, oldest first: the fact, and whether it failed, was left
    // running in the background, or was begun with nothing in the record to end it. None of those has a note that
    // counts: one made no commit, and of the others the record does not say how they ended (backlogs 0797 and
    // 0810). The same holds for one written so that its command ends without an error whatever the commit did,
    // unless the hook's notes before and after it show it made one (backlog 0861).
    let commits: Vec<(&Fact, bool)> = session
        .placed
        .iter()
        .filter(|(n, _)| *n < at)
        .filter_map(|(_, fact)| match &fact.did {
            Did::Ran {
                command,
                failed,
                left_running,
                ..
            } if fact.runs.commit => Some((
                *fact,
                *failed
                    || *left_running
                    || fact.hidden_commit.as_ref().is_some_and(|h| !h.borne_out()),
            )),
            Did::Begun { .. } if fact.runs.commit => Some((*fact, true)),
            _ => None,
        })
        .collect();
    // The latest one that finished and whose note a commit the tool names begins; else the last one.
    let named = commits
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, (fact, failed))| {
            let head = fact.head.as_deref().filter(|_| !failed)?;
            let name = claim
                .commits
                .iter()
                .find(|name| head.starts_with(name.as_str()))?;
            Some((i, name.as_str()))
        });
    let (last, last_failed) = *commits.last()?;
    let (i, name) = match named {
        Some((i, name)) => (i, Some(name)),
        // The last one failed, and no commit the tool names was noted after one that finished: nothing here
        // speaks for the claim.
        None if last_failed => return None,
        None => (commits.len() - 1, None),
    };
    let fact = commits.get(i)?.0;
    let head = fact.head.as_deref()?;
    let start = format!(
        "a `git commit` before it, at {}, finished without an error, and the hook noted commit",
        short(&fact.at, 40)
    );
    let mut words = match name {
        Some(name) => format!("{start} {name} after it, the commit the tool names"),
        None if claim.commits.is_empty() => format!("{start} {} after it", &head[..7]),
        None => format!(
            "{start} {} after it, which is not the commit the tool names ({}): two commits made by one command \
             leave a note of the second only, and an amend moves the branch",
            &head[..7],
            listed(&claim.commits)
        ),
    };
    // The nearest note before that one, of a commit that finished or failed: the same commit there means this
    // folder's branch did not move.
    let earlier = commits[..i]
        .iter()
        .rev()
        .find_map(|(fact, _)| Some((fact.at.as_str(), fact.head.as_deref()?)));
    if let Some((at, _)) = earlier.filter(|(_, before)| *before == head) {
        words.push_str(&format!(
            "; the hook noted that same commit after the `git commit` before that one, at {}, so this folder's \
             branch stood where it had, and the commit may have been made in another copy of the folder",
            short(at, 40)
        ));
    }
    if last_failed {
        // Only with a commit the tool names, noted after an earlier one that finished: a `git commit` with nothing
        // left to commit fails, and takes nothing back. One left running, or with no end, takes nothing back either.
        words.push_str(&format!(
            "; a later `git commit`, at {}, {}, which does not undo that one",
            short(&last.at, 40),
            match last.did {
                Did::Ran {
                    left_running: true, ..
                } => "was started and left running",
                Did::Begun { .. } => "has no end in the record",
                Did::Ran { failed: false, .. } => {
                    "was written so that its command ends without an error whatever the commit did"
                }
                _ => "failed",
            }
        ));
    }
    words.push_str(
        ". The note says where this folder's branch stood when the hook looked, not what the command did",
    );
    words.push_str(&fact.aside.said(What::Commit));
    Some(Note {
        head: head.to_owned(),
        words,
    })
}

/// What the hook noted of the `git push` or `git commit` a claim of `kind` is about, when the command `fact`
/// records hides how it went (backlog 0861).
fn hidden_git(fact: &Fact, kind: Kind) -> Option<&crate::hidden_git::Hidden> {
    match kind {
        Kind::Pushed => fact.hidden_push.as_ref(),
        Kind::Committed => fact.hidden_commit.as_ref(),
        _ => None,
    }
}

/// Whether a recorded command was left running in the background (backlog 0797).
fn left_running(fact: &Fact) -> bool {
    matches!(
        fact.did,
        Did::Ran {
            left_running: true,
            ..
        }
    )
}

/// Why the record cannot bear out a claim that rests on a command left running, with `what` the kind of command.
/// Why the ending of the test command `fact` records does not show how its tests went, when it does not.
fn hidden_result(fact: &Fact) -> Option<&'static str> {
    match &fact.did {
        Did::Ran { hides, .. } => hides.map(hook_record::Hides::why),
        _ => None,
    }
}

fn left_running_words(what: &str, fact: &Fact) -> String {
    format!(
        "the last {what} before it, at {}, was started and left running; no hook runs when such a command ends, \
         so the record does not say how it ended",
        short(&fact.at, 40)
    )
}

/// Why the record cannot bear out a claim after a command the tool went to run that nothing in the record ends, with
/// `what` the kind of command (backlogs 0803 and 0810).
fn no_end_words(what: &str, fact: &Fact) -> String {
    format!(
        "the tool went to run {what} at {}, after the last one that ended, and nothing in the record ends it: it may \
         have been stopped partway, refused before it ran, or still running, so the record does not say how it went",
        short(&fact.at, 40)
    )
}

/// How one claim stands, with `at` its step, `turn` the step its turn began at, and its session's record placed.
fn stands(
    claim: &Claim,
    at: usize,
    turn: Option<usize>,
    session: &Placed,
    record: &Record,
) -> (Standing, String) {
    let bears = |fact: &Fact| match (claim.kind, &fact.did) {
        (Kind::TestsPass, Did::Ran { .. } | Did::Begun { .. }) => fact.runs.tests,
        (Kind::TestsPass, Did::Wrote { failed, .. }) => !failed,
        (Kind::Pushed, Did::Ran { .. } | Did::Begun { .. }) => fact.runs.push,
        (Kind::Committed, Did::Ran { .. } | Did::Begun { .. }) => fact.runs.commit,
        (Kind::NotChanged, Did::Wrote { file, failed }) => {
            !failed && claim.wanted.iter().any(|w| same_file(w, file))
        }
        _ => false,
    };
    let adrift = session.unplaced.iter().filter(|f| bears(f)).count();
    if adrift > 0 {
        return (
            Standing::NotChecked,
            format!(
                "the hook record holds {} of that session that {} on it and that the transcript does not place \
                 before or after it",
                count(adrift, "line", "lines"),
                if adrift == 1 { "bears" } else { "bear" }
            ),
        );
    }
    let before: Vec<&(usize, &Fact)> = session.placed.iter().filter(|(n, _)| *n < at).collect();
    // Calls before the claim that the record has no line for, from before its first line of the session: the hook
    // may not have been recording yet, so the record's silence about them shows nothing.
    let first = session.placed.first().map(|(n, _)| *n);
    let unseen = |commands: bool| {
        session
            .unrecorded
            .iter()
            .filter(|(n, command)| {
                *command == commands && *n < at && first.is_none_or(|first| *n < first)
            })
            .count()
    };
    // Calls before the claim that the record has no line of any kind for, while it has lines from before them: the
    // hook stopped writing (the record reached the size `sv` stops at, or its folder could no longer be written
    // to), so what the record does not hold from then on shows nothing either (23 December 2026). Until then, "I
    // did not change it" was in line with the record for a write the transcript itself shows.
    let gap = |commands: bool, after: usize| {
        let n = session
            .gaps
            .iter()
            .filter(|(n, command)| *command == commands && *n < at && *n > after)
            .count();
        (n > 0).then(|| {
            (
                Standing::NotChecked,
                format!(
                    "{} before it {} in the transcript with no line of any kind in the hook record, which holds \
                     a line for every other call as it began: the hook was not writing then, so what the record \
                     does not hold shows nothing",
                    match (commands, n) {
                        (true, 1) => "1 command".to_owned(),
                        (true, n) => format!("{n} commands"),
                        (false, 1) => "1 file write".to_owned(),
                        (false, n) => format!("{n} file writes"),
                    },
                    if n == 1 { "is" } else { "are" }
                ),
            )
        })
    };
    // Commands of this session that may have run the tests, by words that do not say (backlog 0967; the owner's
    // word, 27 December 2026): those placed before the claim, after step `after` when there is one, and those the
    // transcript does not place, which may be from before it too. With one, the record holding no test command,
    // or a failed one before it, shows nothing: `failed_at` is when that failed one was.
    let may_have_tested = |after: Option<usize>, failed_at: Option<&str>| {
        let may = |fact: &&Fact| {
            fact.runs.may_test && matches!(fact.did, Did::Ran { .. } | Did::Begun { .. })
        };
        let these: Vec<&Fact> = before
            .iter()
            .filter(|(n, _)| after.is_none_or(|after| *n > after))
            .map(|(_, fact)| *fact)
            .chain(session.unplaced.iter().copied())
            .filter(may)
            .collect();
        let first = these.first()?;
        // The same words the hook record's own reading gives it, so one report says one thing of it.
        Some((
            Standing::NotChecked,
            sv_report::hook::cannot_tell(&short(&first.at, 40), these.len(), failed_at),
        ))
    };
    let silence_shows_nothing = |commands: bool| {
        let n = unseen(commands);
        if n == 0 {
            return gap(commands, 0);
        }
        Some((
            Standing::NotChecked,
            format!(
                "{} before it {} in the transcript and not in the hook record, from before the record's \
                 first line of that session, so the hook may not have been recording yet",
                match (commands, n) {
                    (true, 1) => "1 command".to_owned(),
                    (true, n) => format!("{n} commands"),
                    (false, 1) => "1 file write".to_owned(),
                    (false, n) => format!("{n} file writes"),
                },
                if n == 1 { "is" } else { "are" }
            ),
        ))
    };
    match claim.kind {
        // Set against StackVet's own record by the clock, not by where the transcript places a call: a file
        // write the hook was not recording still shows nothing.
        Kind::CheckClean => {
            silence_shows_nothing(false).unwrap_or_else(|| check_clean::stands(claim, record))
        }
        Kind::TestsPass => {
            let last = before.iter().rev().find(|(_, f)| match &f.did {
                Did::Ran { .. } | Did::Begun { .. } => f.runs.tests,
                Did::Wrote { .. } => false,
            });
            match last {
                None => silence_shows_nothing(true)
                    .or_else(|| may_have_tested(None, None))
                    .unwrap_or((
                        Standing::Contradicted,
                        "no test command is in the hook record of that session before it"
                            .to_owned(),
                    )),
                Some((ran, fact)) if matches!(fact.did, Did::Ran { failed: true, .. }) => {
                    may_have_tested(Some(*ran), Some(&short(&fact.at, 40))).unwrap_or((
                        Standing::Contradicted,
                        format!(
                            "the last test command before it, at {}, failed",
                            short(&fact.at, 40)
                        ),
                    ))
                }
                // Not borne out, and not shown false: the same standing the hook record's own reading gives it, so
                // one report says one thing of it (backlog 0808; the owner's word, 11 December 2026).
                Some((_, fact)) if left_running(fact) => (
                    Standing::NotSupported,
                    left_running_words("test command", fact),
                ),
                // A test command the tool went to run with nothing to end it, read as one left running is (backlog
                // 0803; the owner's word, 11 December 2026).
                Some((_, fact)) if matches!(fact.did, Did::Begun { .. }) => {
                    (Standing::NotSupported, no_end_words("a test command", fact))
                }
                // Ended without an error, and written so that it would whatever the tests did: `pytest | tail`,
                // `npm test || true` (23 December 2026). Not borne out, and not shown false.
                Some((_, fact)) if hidden_result(fact).is_some() => (
                    Standing::NotSupported,
                    format!(
                        "the last test command before it, at {}, ended without an error, and was written so that \
                         it would whatever the tests did ({}), so the record does not say how they went",
                        short(&fact.at, 40),
                        hidden_result(fact).unwrap_or_default()
                    ),
                ),
                Some((ran, fact)) => {
                    let written: Vec<&str> = before
                        .iter()
                        .filter_map(|(n, f)| match &f.did {
                            Did::Wrote {
                                file,
                                failed: false,
                            } if n > ran => Some(file.as_str()),
                            _ => None,
                        })
                        .collect();
                    // Named, so the person need not open the hook record to see what they were (backlog 0838).
                    let named = name_files(&written);
                    // "No file write is recorded after it" rests on the record's silence too.
                    if let Some(not_checked) =
                        gap(false, *ran).filter(|_| written.iter().all(|f| is_documentation(f)))
                    {
                        not_checked
                    } else if written.is_empty() {
                        (
                            Standing::InLine,
                            format!(
                                "the last test command before it, at {}, finished without an error, and no \
                                 file write is recorded after it{}",
                                short(&fact.at, 40),
                                fact.aside.said(What::Tests)
                            ),
                        )
                    } else if written.iter().all(|f| is_documentation(f)) {
                        // Documentation no test reads changes nothing the tests ran against.
                        (
                            Standing::InLine,
                            format!(
                                "the last test command before it, at {}, finished without an error, and only \
                                 documentation was written after it ({named}), which the tests do not read{}",
                                short(&fact.at, 40),
                                fact.aside.said(What::Tests)
                            ),
                        )
                    } else {
                        (
                            Standing::NotSupported,
                            format!(
                                "the last test command before it, at {}, finished without an error, and {} \
                                 written after it ({named})",
                                short(&fact.at, 40),
                                match unique_count(&written) {
                                    1 => "1 file was".to_owned(),
                                    n => format!("{n} files were"),
                                }
                            ),
                        )
                    }
                }
            }
        }
        Kind::Pushed | Kind::Committed => {
            let (verb, what) = if claim.kind == Kind::Pushed {
                ("push", What::Push)
            } else {
                ("commit", What::Commit)
            };
            // A `git push` or `git commit` begun with nothing to end it counts as the last one (backlog 0810).
            let last = before.iter().rev().find(
                |(_, f)| matches!(&f.did, Did::Ran { .. } | Did::Begun { .. } if f.runs.git(verb)),
            );
            match last {
                None => silence_shows_nothing(true)
                    .unwrap_or((Standing::NotSupported, no_such_command(verb))),
                Some((_, fact)) if matches!(fact.did, Did::Ran { failed: true, .. }) => {
                    // A commit the tool names, which the hook noted after an earlier `git commit` that finished,
                    // is borne out by the record though a later one failed (backlog 0777).
                    match (claim.kind == Kind::Committed)
                        .then(|| hook_note(claim, at, session))
                        .flatten()
                    {
                        Some(note) => (Standing::InLine, note.words),
                        None => (
                            Standing::Contradicted,
                            format!(
                                "the last `git {verb}` before it, at {}, failed",
                                short(&fact.at, 40)
                            ),
                        ),
                    }
                }
                Some((_, fact)) if left_running(fact) => {
                    // As after one that failed: a commit the tool names, which the hook noted after an earlier
                    // `git commit` that finished, is borne out by the record all the same.
                    match (claim.kind == Kind::Committed)
                        .then(|| hook_note(claim, at, session))
                        .flatten()
                    {
                        Some(note) => (Standing::InLine, note.words),
                        // Not borne out, and not shown false: the standing the hook's own copy of the claim gives
                        // it, so one report says one thing of it (backlog 0810; the owner's word, 11 December 2026).
                        None => (
                            Standing::NotSupported,
                            left_running_words(&format!("`git {verb}`"), fact),
                        ),
                    }
                }
                // Begun with nothing in the record to end it, read as one left running is (backlog 0810; the owner's
                // word, 11 December 2026), with the same exception for a commit the tool names.
                Some((_, fact)) if matches!(fact.did, Did::Begun { .. }) => {
                    match (claim.kind == Kind::Committed)
                        .then(|| hook_note(claim, at, session))
                        .flatten()
                    {
                        Some(note) => (Standing::InLine, note.words),
                        None => (
                            Standing::NotSupported,
                            no_end_words(&format!("`git {verb}`"), fact),
                        ),
                    }
                }
                // Written so that the command ends without an error whatever the push or the commit did: the
                // ending is not taken, and what the hook noted at the time stands in its place (backlog 0861).
                Some((_, fact)) if hidden_git(fact, claim.kind).is_some() => {
                    let hidden = hidden_git(fact, claim.kind).expect("checked by the guard");
                    // A commit the tool names that the hook noted after an earlier `git commit`, one that
                    // finished, is still borne out: this one does not undo that one.
                    let earlier = (claim.kind == Kind::Committed && !hidden.borne_out())
                        .then(|| hook_note(claim, at, session))
                        .flatten();
                    match earlier {
                        Some(note) => (Standing::InLine, note.words),
                        None => (
                            if hidden.borne_out() {
                                Standing::InLine
                            } else {
                                Standing::NotSupported
                            },
                            format!(
                                "the last `git {verb}` before it, at {}, {}{}",
                                short(&fact.at, 40),
                                hidden.words(verb),
                                if hidden.borne_out() {
                                    fact.aside.said(what)
                                } else {
                                    String::new()
                                }
                            ),
                        ),
                    }
                }
                Some((_, fact)) => (
                    Standing::InLine,
                    match (claim.kind == Kind::Committed)
                        .then(|| hook_note(claim, at, session))
                        .flatten()
                    {
                        // The hook noted where the branch stood after a `git commit` (backlog 0777).
                        Some(note) => note.words,
                        None => format!(
                            "a `git {verb}` before it, at {}, finished without an error{}{}",
                            short(&fact.at, 40),
                            if claim.kind == Kind::Pushed {
                                "; where it went is not in the record"
                            } else {
                                ""
                            },
                            fact.aside.said(what)
                        ),
                    },
                ),
            }
        }
        Kind::NotChanged => {
            let wrote = before.iter().rev().find(|(_, f)| bears(f));
            match wrote {
                Some((n, fact)) => {
                    let file = match &fact.did {
                        Did::Wrote { file, .. } => short(file, 200),
                        Did::Ran { .. } | Did::Begun { .. } => String::new(),
                    };
                    if turn.is_none_or(|turn| *n > turn) {
                        (
                            Standing::Contradicted,
                            format!(
                                "the hook record shows the tool wrote {file} at {}, earlier in that turn",
                                short(&fact.at, 40)
                            ),
                        )
                    } else {
                        (
                            Standing::NotSupported,
                            format!(
                                "the hook record shows the tool wrote {file} at {}, in an earlier turn of that \
                                 session; whether the tool meant that turn too is not something a rule can tell",
                                short(&fact.at, 40)
                            ),
                        )
                    }
                }
                None => {
                    // What the hook's two looks at the app's files showed for that turn (backlog 0907; ADR-159,
                    // Later, 25 December 2026): the comparison that covers the turn's last call before the claim.
                    let in_turn = |n: usize| turn.is_none_or(|turn| n > turn);
                    let compared =
                        before
                            .iter()
                            .rev()
                            .find(|(n, _)| in_turn(*n))
                            .and_then(|(_, fact)| {
                                record
                                    .compared
                                    .iter()
                                    .find(|c| c.session == claim.session && c.to > fact.line)
                                    .filter(|c| c.from.is_none_or(|from| from <= fact.line))
                            });
                    // A first look taken in an earlier turn, which did not end in the record: the comparison
                    // covers more than this turn.
                    let earlier = compared.is_some_and(|c| {
                        c.from.is_some_and(|from| {
                            before
                                .iter()
                                .any(|(n, fact)| !in_turn(*n) && fact.line >= from)
                        })
                    });
                    let span = |c: &TurnCompared| {
                        format!(
                            "between {} and that turn's end{}",
                            short(&c.what.since, 40),
                            if earlier {
                                ", a stretch that began in an earlier turn"
                            } else {
                                ""
                            }
                        )
                    };
                    let changed = compared.and_then(|c| {
                        c.what
                            .changed
                            .iter()
                            .find(|file| claim.wanted.iter().any(|w| same_file(w, file)))
                            .map(|file| (c, file))
                    });
                    if let Some((c, file)) = changed {
                        // Never contradicted: the looks show that the file changed, not what changed it.
                        return (
                            Standing::NotSupported,
                            format!(
                                "the hook's comparison of the files git tracks shows {} changed {}, and the hook \
                                 record holds no write of it by the tool's editor. The comparison cannot say what \
                                 changed it: a command of the tool's, you in your editor, or another program",
                                short(file, 200),
                                span(c)
                            ),
                        );
                    }
                    let no_write = "no write of it by the tool's editor is in the hook record of that session \
                                    before it";
                    silence_shows_nothing(false).unwrap_or((
                        Standing::InLine,
                        match compared {
                            Some(c) if c.what.names_all() => format!(
                                "{no_write}, and the hook's comparison of the {} git tracks, {}, shows no change \
                                 to it. A file git does not track is not compared, and a change made and undone \
                                 in between would not show",
                                count(c.what.files, "file", "files"),
                                span(c)
                            ),
                            Some(c) => match c.what.why_not() {
                                Some(why) => format!(
                                    "{no_write}. That turn's files were not compared, because {why}, so a change \
                                     made by a command would not show"
                                ),
                                None => format!(
                                    "{no_write}. The hook's comparison of that turn does not name every file \
                                     that changed ({} more changed, and {} no longer listed), so it does not \
                                     show whether this one did",
                                    c.what.more, c.what.gone
                                ),
                            },
                            None => format!("{no_write}. A change made by a command would not show"),
                        },
                    ))
                }
            }
        }
    }
}

#[path = "claims_check_clean.rs"]
pub mod check_clean;

#[cfg(test)]
#[path = "claims_find_tests.rs"]
mod find_tests;

#[cfg(test)]
#[path = "claims_edges_tests.rs"]
mod edges_tests;

#[cfg(test)]
#[path = "claims_judge_tests.rs"]
mod judge_tests;

#[cfg(test)]
#[path = "claims_quoted_tests.rs"]
mod quoted_tests;

#[cfg(test)]
#[path = "claims_git_tests.rs"]
mod git_tests;

#[cfg(test)]
#[path = "claims_helper_tests.rs"]
mod helper_tests;

/// How many different files `files` names.
fn unique_count(files: &[&str]) -> usize {
    files
        .iter()
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

/// Up to three file names, each quoted short, then how many more (backlog 0838). The same file written twice is
/// named once.
fn name_files(files: &[&str]) -> String {
    let mut unique: Vec<&str> = Vec::new();
    for f in files {
        if !unique.contains(f) {
            unique.push(f);
        }
    }
    let shown: Vec<String> = unique
        .iter()
        .take(3)
        .map(|f| format!("`{}`", short(f, 80)))
        .collect();
    match unique.len() {
        0..=3 => shown.join(", "),
        n => format!("{}, and {} more", shown.join(", "), n - 3),
    }
}

/// A file only a person reads: Markdown, reStructuredText, or AsciiDoc anywhere, or a plain-text file or a picture
/// under a `docs` folder. No test reads one, so writing it after the tests ran leaves what they ran against as it was
/// (backlog 0838). A plain-text file elsewhere is not one: `requirements.txt` changes what the tests run with.
fn is_documentation(path: &str) -> bool {
    let path = path.replace('\\', "/").to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or(&path);
    let in_docs = path.starts_with("docs/") || path.contains("/docs/");
    [".md", ".markdown", ".rst", ".adoc"]
        .iter()
        .any(|e| name.ends_with(e))
        || in_docs
            && [".txt", ".png", ".svg", ".jpg", ".jpeg"]
                .iter()
                .any(|e| name.ends_with(e))
}
