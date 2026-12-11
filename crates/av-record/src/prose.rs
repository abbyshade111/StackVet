//! Cutting keys out of a sentence the tool wrote to the person, before `av` quotes it (backlog 0802; ADR-159,
//! Later, 10 December 2026).
//!
//! `av` cuts keys with the secrets scan's rules (`sv_check::secrets::redact_text`), and those rules take any value
//! written after a name that says "pass" for a password. That is right for a file, where `pass: hunter2` is a
//! password. In a sentence it reads "the tests pass: both of them ran" as a password named `pass` whose value is
//! "both", and the quotation came out as "the tests pass: [redacted: b… (3 more characters)] of them ran". The
//! sentence most likely to say "pass" before a colon is a claim that the tests pass, which is the very sentence a
//! person reads the quotation to check.
//!
//! **What is left uncut, and nothing else.** The word after "pass:", only when all of this holds:
//!
//! - "pass" is a word of its own, and the word before it is one of a short list of things that pass (`WHAT_PASSES`:
//!   "tests", "checks", "they", and so on) or a number, as in "all 19 pass";
//! - a colon follows, then a space, as a sentence is written; not `=`, and not a value in quotes;
//! - the word after it is one of a short list of ordinary words (`ORDINARY`: "both", "all", "the", and so on) or a
//!   number of at most four digits, and it ends there: at a space, at the sentence's end, or at a mark of
//!   punctuation with one of those after it.
//!
//! So what this can ever show that the rules would have hidden is a word from the list below, or a count of up to
//! four digits, after a sentence said that something passes. A password is neither. Anything else the rules cut
//! is cut exactly as before, and that is checked each time: if hiding those colons from the rules changes the
//! number of cuts by anything but the number of colons hidden, the rules' own cut is used.
//!
//! Only `av`'s quoting of a tool's sentence uses this. The scan of an app's files, and every other text `sv` or
//! `av` passes on, are cut by the rules as they always were.

use sv_check::secrets::SecretRules;

/// A character put in place of a colon while the rules read a sentence, and taken out again after. It is one no
/// sentence should hold (it is set aside for private use); a sentence that does hold it is cut by the rules alone.
const HIDDEN: char = '\u{E000}';

/// What is said to pass, in the word just before "pass".
const WHAT_PASSES: [&str; 17] = [
    "all",
    "assertions",
    "builds",
    "cases",
    "check",
    "checks",
    "lints",
    "ones",
    "specs",
    "steps",
    "suite",
    "suites",
    "test",
    "tests",
    "them",
    "these",
    "they",
];

/// Ordinary words that follow "the tests pass:" in a sentence. None is a password worth hiding.
const ORDINARY: [&str; 27] = [
    "a",
    "all",
    "an",
    "and",
    "as",
    "both",
    "each",
    "every",
    "everything",
    "for",
    "here",
    "in",
    "it",
    "no",
    "none",
    "nothing",
    "now",
    "on",
    "see",
    "that",
    "the",
    "there",
    "these",
    "they",
    "this",
    "those",
    "with",
];

/// The longest number left uncut after "pass:": a count of tests, never longer than this.
const MOST_DIGITS: usize = 4;

/// `text`, a sentence of the tool's, with every key in it cut, and how many were.
pub fn cut_keys(rules: &SecretRules, text: &str) -> (String, usize) {
    cut_with(text, |text| sv_check::secrets::redact_text(rules, text))
}

/// `cut_keys`, with the rules given as `rules_cut`: what they make of a text, and how many cuts. A test gives
/// rules of its own here, to see that theirs stand when hiding a colon changes more than it should.
fn cut_with(text: &str, rules_cut: impl Fn(&str) -> (String, usize)) -> (String, usize) {
    let as_the_rules_cut_it = rules_cut(text);
    let colons = colons_of_a_sentence(text);
    if colons.is_empty() || text.contains(HIDDEN) {
        return as_the_rules_cut_it;
    }
    let mut hidden = String::with_capacity(text.len() + colons.len() * 2);
    let mut at = 0;
    for colon in &colons {
        hidden.push_str(&text[at..*colon]);
        hidden.push(HIDDEN);
        at = colon + 1;
    }
    hidden.push_str(&text[at..]);
    let (cut, count) = rules_cut(&hidden);
    // Each colon hidden is one cut the rules no longer make, and nothing else may change. If anything else did,
    // the rules' own cut stands.
    if count + colons.len() != as_the_rules_cut_it.1 {
        return as_the_rules_cut_it;
    }
    (cut.replace(HIDDEN, ":"), count)
}

/// Where in `text` a colon follows "pass" in a sentence about what passes, with an ordinary word after it: the
/// places described at the top of this file, as positions in `text`.
fn colons_of_a_sentence(text: &str) -> Vec<usize> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = find_pass(text, from) {
        from = at + 4;
        if !after_what_passes(&text[..at]) {
            continue;
        }
        // Spaces, then the colon, then at least one space: as a sentence is written.
        let mut colon = at + 4;
        while bytes.get(colon) == Some(&b' ') {
            colon += 1;
        }
        if bytes.get(colon) != Some(&b':') {
            continue;
        }
        let mut word = colon + 1;
        while bytes.get(word) == Some(&b' ') {
            word += 1;
        }
        if word == colon + 1 {
            continue;
        }
        let end = word
            + text[word..]
                .bytes()
                .take_while(u8::is_ascii_alphanumeric)
                .count();
        if is_ordinary(&text[word..end]) && ends_there(&text[end..]) {
            found.push(colon);
        }
    }
    found
}

/// The next "pass", in any case, at or after `from`. One that runs on into a longer word ("password") has no colon
/// after it, and is passed over where the colon is looked for.
fn find_pass(text: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    (from..bytes.len().saturating_sub(3))
        .find(|at| bytes[*at..*at + 4].eq_ignore_ascii_case(b"pass"))
}

/// Whether `before`, the text up to "pass", ends with something that passes and a space: "the tests ", "all 19 ".
/// The word must stand alone, so that `db-tests pass` and `x.tests pass` are not taken for a sentence.
fn after_what_passes(before: &str) -> bool {
    let Some(up_to_word) = before.strip_suffix(' ') else {
        return false;
    };
    let up_to_word = up_to_word.trim_end_matches(' ');
    let start = up_to_word
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphanumeric())
        .last()
        .map_or(up_to_word.len(), |(at, _)| at);
    let word = &up_to_word[start..];
    let alone = up_to_word[..start]
        .chars()
        .next_back()
        .is_none_or(|c| c == ' ' || c == '\n');
    let passes = WHAT_PASSES.contains(&word.to_ascii_lowercase().as_str())
        || (!word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()));
    alone && passes
}

/// Whether `word` is one that may be left uncut after "pass:".
fn is_ordinary(word: &str) -> bool {
    ORDINARY.contains(&word.to_ascii_lowercase().as_str())
        || (!word.is_empty()
            && word.len() <= MOST_DIGITS
            && word.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether the word ends where `rest` begins: `rest` is empty, or a space or a new line, or one mark of
/// punctuation with the end, a space, or a new line after it. So "both.", "both," and "both of" end; "both.x",
/// "both-x", "both@x", and "both=1" do not.
fn ends_there(rest: &str) -> bool {
    let space = |c: char| c == ' ' || c == '\n';
    let mut chars = rest.chars();
    match chars.next() {
        None => true,
        Some(c) if space(c) => true,
        Some('.' | ',' | ';' | ':' | '!' | '?' | ')') => chars.next().is_none_or(space),
        Some(_) => false,
    }
}

#[cfg(test)]
#[path = "prose_tests.rs"]
mod tests;
