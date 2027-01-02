# A line left in for finding a fault printed part of the app's test mail to the terminal

**Status:** done, 2027-01-02

**Found** while building backlog 0923, by reading `crates/sv-run/src/docker/probes.rs`. The function that fetches a whole answer from a container beside the app (the test mail server, the test sign-in provider, and the test model) had an `eprintln!` in it that began "DBG". It printed the first 200 characters of each answer and its last 120, backwards. It was put in to trace a fault and went in with the fix on 31 December 2026 (`f1173495b`).

What it showed: pieces of the mail the app sent to `sv`'s own test accounts, and of the questions it asked the test sign-in provider and the test model, on the terminal of whoever ran `sv report --run`. None of it went into a report. The last release, 0.4.0 of 11 December, does not have the line; an `sv` built from `main` from 31 December until now does.

**Built.** The line is gone. A crate with no program in it now refuses `eprintln!`, `println!`, and the like outside tests, as all of them already refused `dbg!`, so a line like it does not build. Only `sv`, `cv`, and `av` themselves speak to a person. Two places keep theirs, each named and with its reason: the guard for a failing test's scratch folder, and the damaged-file tests' count, both read by whoever runs the tests. `lints_tests.rs` holds that every library says it.
