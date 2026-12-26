# A test run before an and, with a later command piped, is read as piped itself

**Status:** done, 2026-12-26

**Found,** 26 December 2026, while building backlog 0861, by a test of the hook's own line.

**What happens.** For `npm test && git push 2>&1 | tail -3` the hook writes `hides_result: piped`, and a report says
of "the tests pass" that the test run's "output was sent on to another command with `|`". It was not: the `|` is the
push's. If the tests fail, `&&` stops the command there and Claude Code hands it over as failed. So the claim reads
"not supported by the record", with a reason that is not true, where the record does bear it out. The reading errs on
the careful side, which is why it was left alone.

**Why it is not a one-line fix.** `hook_record::hides_tests_result` (`crates/av-record/src/hook_record.rs`) walks past
an `&&` and takes the next `|` as hiding the test run. Backlog 0861 reads a push and a commit to the letter instead
(a `|` past an `&&` is skipped). Doing the same for test runs would make `pytest -q && npm test | tail -3` read as
hiding nothing, because one test run whose ending is the command's own is enough today, and there the second run's
result is hidden. The rule wanted is: every test run in the command must show its own ending, each read to the letter.

**What to do.** Read each test run to the letter, and say the command hides a result when any one of them does, with
that one's reason. Tests beside `crates/av-record/src/hook_record_hidden_result_tests.rs`. A dated entry on ADR-122.

**Done, 26 December 2026.** Each test run is read by itself, as the shell takes what follows it; a command hides a
result when any one of its runs does, with the first such run's reason; and a hidden run is let go when the same run,
word for word, shows its ending elsewhere in the command. Recorded as ADR-122's third entry of that day.

**More than the item asked,** since the same code reads a push and a commit: `|| exit 1` followed by more commands is
no longer read as hidden (the shell is gone), and a `|` after `|| false` is read as hiding the result, for tests and
for a push alike. The second closes a hole in backlog 0861's reading, where `git push || false | tail -3` hid nothing.

**Checked:** a test runs 38 commands in a real `bash` and holds the reader to what the shell did; nine rules broken
on purpose each failed a test. **Found by that test and filed:** backlog 0943. **Not run on Windows:** the
real-shell test is for Linux and macOS.

