//! A line number from a byte offset, written once (backlog 0458): nine copies in two conventions, 1-based and 0-based,
//! made it one wrong neighbor away from a finding one line off.

/// The line of `text` that byte `at` falls on, counting the first line as 1, as a finding names it. `at` is a byte
/// offset at a character boundary, no greater than `text.len()`. A caller that wants the lines before `at` instead (a
/// fragment's offset in its page) writes `line_of(..) - 1` where it uses it, so the convention shows there.
pub fn line_of(text: &str, at: usize) -> usize {
    let bytes = text.as_bytes();
    let before = bytes.get(..at).unwrap_or(bytes);
    before.iter().filter(|b| **b == b'\n').count() + 1
}

/// Up to `most` bytes of `text` that stand just before byte `at`, for a reader that looks a little way back. Cut where
/// a letter begins: a letter outside English takes two to four bytes, and a cut at a fixed distance that falls inside
/// one is a crash (`text[a..b]`), or, with `get`, no text at all and so a look back that sees nothing and says nothing
/// (backlog 0883).
pub fn just_before(text: &str, at: usize, most: usize) -> &str {
    let at = text.floor_char_boundary(at);
    let from = text.ceil_char_boundary(at.saturating_sub(most));
    text.get(from..at).unwrap_or_default()
}

/// Up to `most` bytes of `text` from byte `at` on, cut where a letter begins, as [`just_before`] is.
pub fn just_after(text: &str, at: usize, most: usize) -> &str {
    let at = text.ceil_char_boundary(at);
    let to = text.floor_char_boundary(at.saturating_add(most));
    text.get(at..to).unwrap_or_default()
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
