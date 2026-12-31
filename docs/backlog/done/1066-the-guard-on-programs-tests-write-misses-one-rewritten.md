# The guard on programs tests write does not see one that is rewritten in the test's own process

**Status:** done, 30 December 2026

**Found** on 30 December 2026, fixing backlog 1063: `no_test_here_writes_a_program_in_its_own_process`, in
`crates/sv-check/src/test_support/tests.rs`, is there so that every program a test writes and runs goes through
`test_support::executable`. It looks for one thing, the text `from_mode(0o755)`. A test that rewrites a program already
there sets no permission, so the guard passed while `stand_in_tests.rs` did that, and `main` went red on it at 32c11bf67.
The line is mended. Nothing would notice the next one.

**Fix.** Have the guard also read, in each function, every file written, copied, or created with the standard library,
and fail where the file is one the same function made with `executable`, or is the program an adapter names (its
`command`). `sv-check` already has a parser for Rust, so the guard can read calls and not lines of text.

**Shown to work when** the old line of backlog 1063, put back, makes it fail, and lines built to look right are told
apart: a file of the same name written in another function, and a file that is not a program.

**What it would still not see:** a program whose path reaches the write under another name, or from another function. The
guard's comment is to say so.

**Record.** None: test code only; `sv` itself does not change.

**What was built,** 30 December 2026: `crates/sv-check/src/test_support/rewritten_tests.rs` reads every function of the
workspace's Rust files and fails where one writes over a program it made with `executable`, or over an adapter's
`command`, in its own process. The guard on `from_mode(0o755)` stays, and the two share the walk over the files.

**Broken to see it fail:** with the old line of backlog 1063 put back, the new test failed and named
`stand_in_tests.rs:167`, and the older guard still passed. With the half of the rule that knows the programs made by
`executable` taken out, the test of made-up lines failed. The guard also fails if it sees fewer than 40 programs made,
so that one which reads nothing does not pass; it saw 72.
