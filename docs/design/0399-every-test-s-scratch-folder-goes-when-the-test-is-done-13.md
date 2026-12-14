# Every test's scratch folder goes when the test is done (13 December 2026)


The tests made their scratch folders in the system's temporary folder, and most never removed them. "The tests'
scratch folders, one per run and per call (5 October 2026)" gave a dozen helpers a guard; the other tests went on
writing `std::env::temp_dir().join(...)` and leaving the folder, and `sv_check::test_support::scratch` said in its own
comment that nothing removed what it made. On the owner's Mac, where Claude Code's sandbox points `TMPDIR` at one
folder for every session, that folder held 114,236 of them on 13 December 2026, 10.8 GB from four days of runs, each
test's name back hundreds of times with a new process number (backlog 0813).

- **One guard, in the crate every other is built on**: `sv_frameworks::scratch::Scratch`. It reads as a `Path`
  wherever one is wanted and removes its folder when it is dropped, so a test that passes leaves nothing, whichever
  way it returns. `Scratch::new` makes the folder, `Scratch::unmade` only claims the place, and
  `Scratch::new_canonical` names it by its real place, for a test that compares it with a place `sv` gives.
  `test_support::scratch` hands one back, and the dozen guards of October, and a dozen more written since, now hold
  it instead of removing the folder themselves.
- **A failing test keeps its folder, on purpose.** Dropped while its thread is panicking, the guard leaves the folder
  and prints where it is on the test's error output, which the harness shows beside the failure.
- **Every guard's folder carries a number of its own.** Helpers several tests called with one name shared a folder
  harmlessly while nothing removed it; with a guard, the first test done took the folder from under the others (the
  first full run met it in `rules_from` and the `git` helpers). Counted up on every call, the number keeps two guards
  off one place.
- **A folder that outlives the function that made it** (the review-key folder a `static` holds for the whole test
  process; a helper that hands back paths inside its folder rather than the guard) is made by
  `scratch::removed_at_exit`, which removes it when the process ends, through the C library's `atexit`.
- **What is left alone**: `sv`'s and `cv`'s own private folders, which already removed themselves; folders a test
  makes inside its guarded folder; and the files outside tools leave in the temporary folder (Semgrep's
  `semgrep-mcp`, the `lark` parser's cache), which are not the tests' to remove.

How it is held. `crates/sv-frameworks/src/scratch_tests.rs` checks each of the four properties above, and
`crates/sv-frameworks/tests/scratch_everywhere.rs` fails when any Rust file names `temp_dir()` outside a short list
of known uses, so a new test that makes its own folder is caught by name. With removal taken out of `Drop`, five
tests failed: the guard's own three on removal, and the two older scratch tests in `sv-scan`'s `scan.rs` and
`sv-check`'s `clean_coverage.rs`. With the number taken out, the `atexit` call taken out, or the failing test's folder
removed, the one test written for that property failed each time. With a test added that called `temp_dir()`
itself, `scratch_everywhere` named its file.

Measured on the owner's Mac, 13 December 2026: a full `cargo test --workspace` run with `TMPDIR` pointed at an empty
folder of its own, 5,663 tests passing and 4 failing (the four backlog 0811 lists, which fail the same on `main` there),
left four entries. Two are the folders of the two failing container tests, kept to be read; the other two are
Semgrep's `semgrep-mcp` and the `lark` parser's cache. No test that passed left anything. The 10.8 GB already on the owner's
Mac is the owner's to remove or keep; nothing here deletes it.
