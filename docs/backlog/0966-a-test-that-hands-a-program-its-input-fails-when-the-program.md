# A test that hands a program its input fails when the program ends before reading it

**Status:** claimed by cloud session funny-thompson, 2026-12-27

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
