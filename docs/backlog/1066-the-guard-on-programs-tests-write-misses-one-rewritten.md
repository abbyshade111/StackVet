# The guard on programs tests write does not see one that is rewritten in the test's own process

**Status:** claimed by stand-in race session, 30 December 2026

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
