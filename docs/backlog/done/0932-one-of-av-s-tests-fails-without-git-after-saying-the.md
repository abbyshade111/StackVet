# One of av's tests fails without git, after saying the sessions that need it are left out

**Status:** done, 2026-12-26

**Found,** 25 December 2026, while building backlog 0886: the tests of `av` were run with git taken off the path.

**What happens.** `crates/av-cli/tests/sessions_set.rs` reads the set of example sessions. Without git it prints that
the sessions with a history of commits are left out, and then
`every_kind_of_claim_has_a_session_that_trips_it_and_one_that_does_not` fails, because a session it has just left out
is the only one that trips `test-touched`. So on a computer without git the test fails, when its own words say it
means to go on without those sessions. Nothing passes wrongly: the failure is loud. On GitHub's runners git is
required since backlog 0886, so this is only seen on a person's own computer.

**What to do.** Either the test asks only of the sessions it kept (each kind whose sessions were all left out is said,
not asserted), or the helper stops leaving sessions out and the whole test says it did not run. The second is simpler
and says more plainly what was not tested.

**Built,** 26 December 2026. Neither of the two ways above, once the test was read: the test that failed runs
nothing. It reads each session's note, and a note is there whether or not git is. So it now reads every session
(`all_names` in `crates/av-cli/tests/sessions_set.rs`), and only the tests that run a session leave out the ones
whose history git has to make.

The same was true of a second test, and there it mattered more:
`the_set_holds_no_key_no_home_folder_and_no_folder_of_this_computer` looks through every session's files for a key or
a home folder, and without git it quietly skipped the sessions with a history. It reads them all now.

**Verified:** with git taken off the path and nothing required, the file's five tests pass (one failed before); with
git here, they pass as before. **Not verified:** Windows.
