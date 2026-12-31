# A stand-in test rewrites its tool in its own process, and can read it as not installed

**Status:** done, 30 December 2026

**Found** on 30 December 2026: the Rust workflow failed on `main` at 32c11bf67 (run 52847992001, `suite (check)`), a
merge that only claimed a backlog item. The test was
`adapters::stand_in_tests::a_tool_that_asks_for_a_settings_file_is_given_an_empty_one_of_svs_own`, at
`crates/sv-check/src/adapters/stand_in_tests.rs:171`: "Tool is not installed on this computer", of a tool the test had
just written.

**What is wrong.** The test makes its tool through the file's `script` helper, then changes its text with
`std::fs::write(&tool.run.command, text)`, in the test's own process. While that file is open for writing, a program
another test starts at that moment holds it open too, and running it then fails with "text file busy", which `presence`
reads as not installed. `test_support::executable` was written for this and has a child write the file (backlog 0501
moved the other tests to it). That this is what happened here is read from the message and the code, not reproduced.

**Why the guard missed it.** The test in `crates/sv-check/src/test_support/tests.rs` that keeps programs written through
the helper looks for `from_mode(0o755)`. This line changes a file that can already be run, so it sets no permission.

**Fix.** Write the changed tool through `crate::test_support::executable`. What the test expects does not change.

**The rest of `crates/` was searched** the same day for a program written or copied in a test's own process and then
run. This is the only one. Scripts given to `python3` or `sh` to read are not run as programs, so they cannot meet it.

**Record.** None: test code only; `sv` itself does not change.

**What was built,** 30 December 2026: the one line now writes the changed tool through `crate::test_support::executable`,
as the file's `script` helper does. Nothing the test expects was changed.

**What was run,** 30 December 2026:

- The test passed 29 times beside other `sv-check` tests that start programs, on the owner's Mac. The old line passed 29
  times there too, so those runs do not show the fix works. A small program that rewrote a script in its own process and
  ran it, from eight threads at once, never met the race on that Mac in about 20,500 tries.
- The same comparison on Linux, in a container, met it: "text file busy" 42 times in 19,624 when the script was rewritten
  in the program's own process, and never in 11,350 when a child wrote it. That is the cause this item names, shown for
  the way of writing and not for this test itself, which was not run many times on Linux.
- All of `sv-check`'s unit tests passed together once on the Mac with the change: 2,895, with 1 ignored.
- The pull request's own checks (#3159) passed on Linux, where `main` had failed.
