# Some tests return quietly when Docker or git is absent

**Status:** done, 2026-12-25

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 10). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it wants each of about
thirty tests read before it is changed.

**What happens.** CI sets `SV_REQUIRE_BACKEND=1` so a test that needs Docker fails without it. Some tests return early
instead (`killed_run.rs` is one), and about 25 of `av`'s return when git is absent. A test that returns early is
counted as passed.

**What to do.** One helper each for Docker and git that fails where CI requires the tool and otherwise prints that the
test did not run; use it in every such test.

**Built,** 25 December 2026 (ADR-051, Later, 25 December 2026).

- **Two helpers** in `crates/sv-check/src/test_support.rs`, which every crate with such a test already uses:
  `git_may_be_absent` and `backend_may_be_absent`. A test calls one where it has found the tool missing and is about
  to return, or to check only what `sv` says without it. Where the tool must be here the call fails the test, saying
  so; anywhere else it returns, and the test says in its own words that it did not run, as before.
- **Where each must be here.** A container backend: where `SV_REQUIRE_BACKEND=1`, which the Linux suite sets. Git: on
  GitHub's runners (`GITHUB_ACTIONS=true`; all of them have git), where a backend is required, and wherever
  `SV_REQUIRE_GIT=1` says so. No workflow changes.
- **Every such test calls one:** 79 calls in 50 files. 90 tests need git (83 in `sv-check`, `av-record`, and `av-cli`, and
  7 in `sv-cli`), and 41 in `sv-run` and `sv-cli` need a backend, besides five that already failed by themselves.
- **What this changes on GitHub.** Until now one test, in `sv-run`, failed when Docker was gone. The Linux suite runs
  in four parts, each on a machine of its own, and that test is in one of them: a broken Docker on any of the other
  three stayed green. Now each part fails. And git missing, on any runner, Windows too, failed nothing in those 90.
- **A guard,** `every_test_that_finds_a_tool_missing_says_so_through_the_helper`
  (`crates/sv-check/src/test_support/absent_tests.rs`), reads every Rust file of every crate and fails when one says
  it found no git or no backend more often than it calls the helper, or asks the question and never calls it.
- **Broken on purpose, and what caught it.** With git taken off the path and `SV_REQUIRE_GIT=1`: 96 tests failed in
  `sv-check`, `av-record`, and `av-cli`, 83 with the helper's message and 13 that already failed in their own setup,
  and 7 of the 8 in `sv-cli`'s four files that use git, each with the helper's message. With git off the
  path and nothing required, `av`'s two crates passed but for one test (below). With `SV_REQUIRE_BACKEND=1` in a
  container with no Docker: 33 failed in `sv-run` (32 by the helper, one the test that was there) and 14 of the 16
  tests in the seven files of `sv-cli` that start an app (9 by the helper, 5 by their own check).
- **Not verified:** a runner with Docker, which the pull request's own run shows; and Windows, which runs after the
  merge.
- **Found and filed, not built:** backlog 0932, one of `av`'s tests fails without git after saying the sessions that
  need it are left out.
