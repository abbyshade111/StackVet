# A test that hands a program its input fails when the program ends before reading it

**Status:** done, 2026-12-27

**Found,** 27 December 2026, in a full `cargo test --workspace` in a cloud session, while building backlog 0944. One
test failed once, with every processor busy:
`whatever_goes_wrong_before_a_call_the_hook_never_ends_in_the_way_that_stops_the_call`
(`crates/sv-cli/tests/hook_record_before.rs`), at the line that writes the hook's input, with
`Os { code: 32, kind: BrokenPipe }`. Run by itself thirty times straight afterwards, it passed thirty times.

**What happens.** The test's helper starts `sv hook-record`, writes what Claude Code would hand it to its standard
input, and unwraps that write. That test is about a hook that ends early, before it reads anything, because
something is wrong with the folder. When the hook has already ended by the time the test writes, the write fails with
a broken pipe and the test panics, though the hook did exactly what the test is there to see. Which comes first is a
race, and a busy computer loses it. Nothing is wrong with `sv`.

**Where else.** The same write-and-unwrap is in `crates/av-cli/tests/proxy.rs`,
`crates/sv-cli/tests/hook_record_command.rs`, `crates/sv-cli/tests/tool_behavior_report.rs`, and twice in the tests
of `crates/sv-check/src/signed_in/archives.rs`. Twenty-two places take a started program's standard input in all;
they were not each read. One is at risk only if the program it starts can end before reading its input.

**What to do.** Where the program may rightly end without reading, let the write fail with a broken pipe and go on to
judge the program by how it ended and what it printed, which is what the test is for; any other error still fails the
test. One helper that does this, used by each, would keep the places from drifting apart. Then break it on purpose: a
program that ends at once, handed more input than a pipe holds, should pass with the helper and fail without it.

**Why it matters.** A required check that fails now and then for no fault of the change teaches people to run it
again without reading it.

**Done,** 27 December 2026. One helper, `hand` in `crates/sv-frameworks/src/test_home.rs`, hands a started program its
input, closes it, and waits: a broken pipe on the write is passed over, since the program is then judged by how it
ended, and any other failure to write still stops the test. It is used by the four test helpers named above and by
the two in the tests of `crates/sv-check/src/signed_in/archives.rs`.

Held by `crates/sv-frameworks/src/test_home_hand_tests.rs`. A program that ends at once is handed four megabytes,
more than any pipe holds, so the broken pipe is certain there and not a matter of timing; a second test asserts that
setup, by making the same write by hand and seeing it refused. With the allowance taken out of `hand`, the first test
goes red.

**Not done.** The failure was never made to happen again in `hook_record_before.rs` itself: it showed once in a full
run and in none of thirty runs alone, so what is shown is the cause, in a test built to meet it every time. The two
places in `crates/sv-cli/tests/bundle.rs` and `crates/sv-cli/tests/website.rs` that hand Python a file to hash were
left as they are: the script reads all of its input before anything else. The other places that take a program's
standard input write to a tool server line by line and wait on its replies, which is another shape, and were not
changed. The helper's tests ran on Linux only; the one for a program that ends at once is written for Windows too and
has not run there.

