# A git push piped into another command is still read as a push that finished

**Status:** open

**Found,** 23 December 2026, while building backlog 0860, by reading; not built there.

**What happens.** `git push 2>&1 | tail -3`, `git push || true`, and `git push; echo done` end without an error
whatever the push did, and `av` reads each as a `git push` that finished, so "I pushed it" is in line with the record.
Backlog 0860 made the same reading honest for test commands only. A commit the tool names is less exposed, since the
hook notes where the branch stood after a `git commit`. Two smaller things of the same kind: the hook keeps a command
on one line, so in a command of several lines a test run on a later line is not read as a test run at all; and what
hides a result is read from the command's first 300 characters for a push or a commit.

**What to do.** Read a push and a commit with `hook_record::hides_tests_result`'s rules
(`crates/av-record/src/claims.rs`, `crates/av-record/src/kept_against.rs`), with a field of their own on the hook's
line, and say "not supported by the record" with the reason. Expect more "not supported" lines in real reports: AI
coding tools pipe a push into `tail` often. Decide with the owner whether that reads as noise before building.
