# sv report reads a test command that has no end from the line's one-line copy

**Status:** done, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. Not reproduced by running.

ADR-122 (26 December 2026, the second) says every reader goes by what the hook says a command runs, `Runs::of_line`,
and not by the line's copy of it. The `BEFORE` branch of `read` in `crates/av-record/src/hook_record.rs` still calls
`runs_tests` on `value["command"]`; `av`'s own reader in `claims.rs` uses `Runs::of_line`. So for a command of several
lines whose last line runs the tests (`cd app`, `npm ci`, `pytest -q`), begun and stopped partway after an earlier run
that passed, `sv report` may miss the second run and read "the tests pass" as borne out by the first. That errs toward
credit, which backlog 0803 forbids. Use `Runs::of_line(&value).tests` there, with a test of a `BEFORE` line.

**Beside it, the careful side:** a line with no word for a hidden result is read by its copy whether it is an old line or
one where the hook read the whole command and found nothing hidden (`Hides::of_line(..).or_else(..)`, and
`Hides::of_git`). So `pytest -q || exit 2`, a new line, and `echo done` may read as hiding a result the hook found shown.

**Done note.** The first half is mended. The second, a hidden result read from the line's copy when the hook wrote no
word for one, is left as it is on purpose: ADR-122, Later, 29 December 2026, says why.
