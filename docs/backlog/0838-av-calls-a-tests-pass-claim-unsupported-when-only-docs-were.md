# av calls a tests-pass claim unsupported when only docs were written after the tests, without naming them

**Status:** open

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** The report said of the tool's claim that the app's tests pass: "Not supported by the record: the
last test command before it, at 2026-12-19T04:26:48Z, finished without an error, and 3 files were written after it."
The hook record shows which three: `docs/hosting.md`, `README.md` and `docs/ai-tools.md`. No test reads them. The
report does not name them, so the person has to open the hook record to find that the line is about docs. The same
claim is listed twice (once from the hook record, once from the transcript), which the report says, and the
transcript's "claim" (line 833) is a row of a table the tool copied from `sv`'s report: "Tested by the app's own tests
(counted because the suite passed) | 10".

**Why.** Any file written after the last test run makes the claim "not supported", whatever the file is. The line
gives the count of files and not their names.

**What to do.** Name the files written after the test run (a few, then "and N more"). Say when they are all
documentation (`*.md`, `docs/`) that the tests do not read, and do not call the claim unsupported for those alone. List
one claim seen in both records once, with both sources. Consider not taking a table row quoted from a tool's output as
a claim in the tool's own words.
