# A git push piped into another command is still read as a push that finished

**Status:** done, 2026-12-26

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

**The owner's choice, 26 December 2026.** Shown three ways (leave it; the item as written, which would list most
real pushes as not supported; or that plus a second look), the owner answered "Build 0861 option C". Proposed, to
be recorded as a dated entry on ADR-122 in the pull request that builds it:

- A push or a commit whose command hides its result is no longer taken at the command's ending.
- For such a push the hook notes, before and after, where the folder stood and whether this folder's note of a
  remote's branch holds that commit: a local read of git, as the hook already makes for a commit, and no network
  connection.
- A hidden push whose commit a remote's note holds afterwards is in line with the record, and the line says that
  is what was seen. Any other hidden push is not supported by the record, with the reason. Never contradicted.

**Done, 26 December 2026,** as option C, recorded as ADR-122's entry of that day (with shorter ones on ADR-032 and
ADR-159).

- The hook writes `hides_push` and `hides_commit`, read from the whole command, so what hides a push or a commit is
  no longer read from the line's first 300 characters (the second of the two smaller things above).
- After a push that hides its result, the hook notes the commit the folder stands at and whether one of the folder's
  notes of a remote's branch holds it. **Differs from the proposal above in one thing:** the note is made after the
  command only, not before as well. "I pushed it" is as true when the commit was already on the remote, and a note
  before would be more runs of git before every such command.
- Both readers (`crates/av-record/src/claims.rs` and `crates/av-record/src/kept_against.rs`, through
  `crates/av-record/src/hidden_git.rs`) no longer take the command's ending: a hidden push or commit the note bears
  out is in line with the record and says what was seen; any other is not supported, with the reason; none is
  contradicted.
- A push or a commit is read to the letter past an `&&`. A test run is not yet: backlog 0940.

**Checked:** each of nine guards broken on purpose failed a test (the list is in the ADR entry). The tests make a
real repository with a second one beside it as its remote.

**Not done, each an item of its own:** a command that writes a remote's note by hand is not pointed at (0941); a
push, a commit, or a test run on a later line of a command of several lines is still not read as one (0942, the first
of the two smaller things above). **Not tried:** a real session of Claude Code, and PowerShell's own operators.

