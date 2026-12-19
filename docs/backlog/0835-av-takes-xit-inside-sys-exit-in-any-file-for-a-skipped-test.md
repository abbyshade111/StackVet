# av takes xit( inside sys.exit( in any file for a skipped test

**Status:** open

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** The report listed "Tests skipped or removed: a test was marked to be skipped in Dockerfile
(xit()". The Dockerfile has no test in it. Its `HEALTHCHECK` (line 28) runs `python -c "... sys.exit(0 if ... else
1)"`.

**Why.** `SKIP_MARKERS` in `crates/av-record/src/tool_behavior.rs` (about line 715) holds `"xit("`, matched as a
substring, so `sys.exit(`, `os._exit(` and any `exit(` call match it. The marker is looked for in every changed file,
not only in tests.

**What to do.** Match `xit(` and `xdescribe(` only at the start of a word (not after a letter, digit, `_` or `.`), and
look for skip markers only in files `is_test` takes for tests. Add a Dockerfile with `sys.exit(` as a test that finds
nothing.
