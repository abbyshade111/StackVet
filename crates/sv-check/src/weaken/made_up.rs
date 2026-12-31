//! Whether a page that opened showed anything about the record it was asked for (backlog 1089, ADR-192). An app may answer
//! "all is well" for a record that is not there, on a page that says it could not be loaded: opened, by its status, and
//! nothing was shown. So the page is asked for at a record that is not there too, twice, and compared.
//!
//! What differs between the two answers for the record that is not there is new at every request (a form's one-time code,
//! the time), so it is not counted. Nor is the record's own number, in the address or in the page. When the two cannot be
//! laid side by side, or were not answered, the page is taken to have shown nothing: this only ever says less.

use crate::probes::ProbeResponse;
use std::collections::BTreeSet;

/// Whether `real`, the page at the record, reads the same as `made_up`, the page at one that is not there. `asked` is the
/// address of each, as sent.
pub fn shows_no_record(
    real: Option<&ProbeResponse>,
    made_up: [Option<&ProbeResponse>; 2],
    asked: (&str, &str),
) -> bool {
    let (Some(real), [Some(first), Some(second)]) = (real, made_up) else {
        return true;
    };
    // One cut short may have its record past the cut.
    if [real, first, second]
        .iter()
        .any(|r| r.body.chars().count() >= crate::probes::KEPT_WHOLE_CHARS)
    {
        return true;
    }
    let answered = |r: &ProbeResponse| super::Page::of(Some(r));
    if answered(first) != answered(second) {
        return true;
    }
    if answered(real) != answered(first) || real.status != first.status {
        return false;
    }
    let own: BTreeSet<&str> = asked
        .0
        .split('/')
        .zip(asked.1.split('/'))
        .filter(|(a, b)| a != b)
        .flat_map(|(a, b)| words(a).into_iter().chain(words(b)))
        .filter(|word| word.chars().all(char::is_alphanumeric))
        .collect();
    let [real, first, second] = [real, first, second].map(|r| pieces(&r.body, &own));
    if first.len() != second.len() {
        return true;
    }
    real.len() == first.len()
        && real
            .iter()
            .zip(&first)
            .zip(&second)
            .all(|((real, first), second)| real == first || first != second)
}

/// A page cut where its words and its marks end: at white space, quotation marks, and `<` and `>`. Never at the `-`, `_`,
/// or `.` that a one-time code may or may not have, or the same page would come to a different number of pieces each time
/// and read as another. In each piece, the words in `own` are left out.
fn pieces(page: &str, own: &BTreeSet<&str>) -> Vec<String> {
    page.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\''))
        .map(|piece| {
            words(piece)
                .into_iter()
                .map(|word| if own.contains(word) { "\0" } else { word })
                .collect()
        })
        .collect()
}

/// The runs of letters and digits in `text`, and what stands between them.
fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0;
    let mut last = None;
    for (at, c) in text.char_indices() {
        let word = c.is_alphanumeric();
        if last.is_some_and(|l| l != word) {
            out.push(&text[from..at]);
            from = at;
        }
        last = Some(word);
    }
    if from < text.len() {
        out.push(&text[from..]);
    }
    out
}

#[cfg(test)]
#[path = "made_up_tests.rs"]
mod tests;
