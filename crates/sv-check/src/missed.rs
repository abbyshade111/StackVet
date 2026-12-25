//! The files a check meant to read and could not (backlog 0876).
//!
//! A check that goes through the app's files skips one it cannot read. Skipped without a word, the check's silence,
//! or its pass, covers a file it never saw. `Missed` is how a check reads a listed file: the text comes back, or
//! the file is kept here with why, and the check says so when it is done, in place of a pass.
//!
//! A file that was read and is not text (an image, a font) is not kept: it held nothing for the check to read, and
//! every web app has one. That is the line `sv`'s exit code draws too.
//!
//! Not every check needs this. A check that reads only code files, and only ever finds, is covered by the code
//! rules' own list of files not opened, which the report shows as a gap; `missed_census_tests.rs` holds the list of
//! those, each with its reason, and fails when a new direct read is added without one.

use crate::config::ConfigReport;
use sv_scan::files::{Entry, Unread};

/// How many missed files a line names before it says how many more there are.
const NAMED: usize = 3;

/// The files one check could not read, each with why.
#[derive(Debug, Default)]
pub(crate) struct Missed(Vec<(String, &'static str)>);

impl Missed {
    /// The file's text. `None` when it is not text, and `None` with the file kept when it could not be read.
    pub(crate) fn text(&mut self, entry: &Entry) -> Option<String> {
        match entry.read_text() {
            Ok(text) => Some(text),
            Err(Unread::NotText | Unread::NoWrittenText(_)) => None,
            Err(why) => {
                self.0.push((entry.relative.clone(), why.explain()));
                None
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The files, as a sentence names them: each with why, the first few, then how many more.
    pub(crate) fn named(&self) -> String {
        let mut named: Vec<String> = self
            .0
            .iter()
            .take(NAMED)
            .map(|(file, why)| format!("`{file}` ({why})"))
            .collect();
        match self.0.len().saturating_sub(NAMED) {
            0 => {}
            1 => named.push("1 more file".to_owned()),
            n => named.push(format!("{n} more files")),
        }
        match named.as_slice() {
            [] => String::new(),
            [one] => one.clone(),
            [first, second] => format!("{first} and {second}"),
            [most @ .., last] => format!("{}, and {last}", most.join(", ")),
        }
    }

    /// A not-assessed line for the check `id` when a file was missed, ending with what that leaves unknown.
    /// Returns whether one was added, so the check can hold back what it would have concluded.
    pub(crate) fn say(&self, report: &mut ConfigReport, id: &str, so: &str) -> bool {
        if self.is_empty() {
            return false;
        }
        report.not_assessed.push((
            id.to_owned(),
            format!("`sv` could not read {}, so {so}.", self.named()),
        ));
        true
    }
}

#[cfg(test)]
#[path = "missed_tests.rs"]
mod tests;
