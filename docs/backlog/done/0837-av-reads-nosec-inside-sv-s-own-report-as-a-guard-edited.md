# av reads nosec inside sv's own report as a guard edited

**Status:** done, 21 December 2026

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** The report listed "A guard edited: a marker that tells a check to look away (nosec) was added in
stackvet-report/report.json". That file is `sv`'s own generated report. The word is in it because the report quotes a
rule or advice that names `nosec`, not because anything was told to look away.

**Why.** `LOOK_AWAY_MARKERS` in `crates/av-record/src/tool_behavior.rs` is looked for in every changed file, StackVet's
own output included.

**What to do.** Do not look for markers in what StackVet writes itself: `stackvet-report/` (and a folder `sv report
--out` was given, where av can tell), `cv-report/`, and `.stackvet/`. Or look only in source files and configuration
that a scanner reads. Add a report.json that quotes `nosec` as a test that finds nothing.

**Built, 21 December 2026.** No marker is looked for in a file inside `stackvet-report/`, a `stackvet-report-…` folder
the MCP server names, `cv-report/`, or `.stackvet/` (`is_stackvet_output`, `crates/av-record/src/tool_behavior.rs`). A
folder given to `sv report --out` under another name is not known to av, so it is still read. Tests in
`crates/av-record/src/tool_behavior_markers_tests.rs`, with 0835.
