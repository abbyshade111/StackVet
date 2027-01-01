# A file named under Governs, added is governed by nothing

**Status:** open

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026.

`tools/adr_check.py::governs` reads a record's first `**Governs:**` paragraph and nothing after it, and
`crates/sv-cli/tests/decision_records.rs` reads the same one. From 25 to 28 December 2026 sessions wrote the files a
later entry brings in on a line of its own, `**Governs, added:**`, in ADR-015, 032, 122, 131, 159, and 171. Neither
check reads that line, so 73 files looked governed and were not on their record's list, four of them not tests
(`crates/sv-check/src/run_shows.rs`, and `turn_files.rs`, `hidden_git.rs`, and `watcher.rs` of `av-record`). The review
moved them all into the lists. Nothing stops the next one.

**To do.** Make a `**Governs, added:**` line whose files are not on the record's list fail
`crates/sv-cli/tests/decision_records.rs`, with a message that says to add them to the first paragraph (that test is not
code-owned; `tools/adr_check.py` is). And consider the wider gap, which three reviews running have met (`home.rs`,
`lasting.rs`, and these): a new source file, not a test, that no record governs could be named in the check's output, as
a note and not a failure. Which of the two, and whether the note, is worth the owner's word.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here, both: a `**Governs, added:**` line whose files are not on the record's list fails the check, and a new source file that no record governs is named as a note, never a failure.
