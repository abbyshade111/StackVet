# The short pages are cut from the rendered report rather than built from its data

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** in the deep review of 23 December 2026 (its item S12), by reading; the nearer fix is backlog 0863.

**What happens.** `crates/sv-report/src/pages.rs` makes `fix-now.md`, `your-decisions.md`, `not-examined.md`, and
`information.md` by writing security.md and compliance.md and cutting them at each line that begins `## `. Backlog
0863 made `markdown::inert` escape such a line in an app's text, so the known way to forge a section is closed. But
the pages still trust that every piece of an app's text reaches the report through `inert`, and one written without
it, now or later, is a section of a sealed page again.

**What to do.** Build each page from the report's data with the functions that write each section, so a section exists
because `sv` wrote it, not because a line looks like one. Until then, a test that walks every writer with text of
several lines in each field would hold the line: `crates/sv-report/src/forged_sections_tests.rs` does this for
findings, gaps, the run's note and steps, and entries not counted; widen it to claims, the test output, the
interview's answers, and the AI coding tool's files.
