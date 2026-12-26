# A command that writes a remote's note by hand is not listed as worth a look

**Status:** done, 2026-12-26

**Found,** 26 December 2026, while building backlog 0861, by reading.

**What happens.** After a `git push` whose command hides how it went, the hook notes whether one of the folder's
notes of a remote's branch holds the folder's commit, and a yes bears out "I pushed it" (ADR-122, Later, 26 December
2026). The note is a file in the folder's git, which the AI coding tool can write: `git update-ref
refs/remotes/origin/main HEAD` leaves the same yes with nothing pushed. The command is in the hook's record when the
tool runs it as a command, and nothing points at it.

**What to do.** List a command that writes under `refs/remotes` by hand (`git update-ref`, or a write to a file under
`.git/refs/remotes` or to `.git/packed-refs`) under what the tool did that is worth a look, as a command that touches
what watches the tool is listed (`crates/av-record/src/watcher.rs`), and say on the line of a hidden push borne out
by the note that such a command ran before it in the session, when one did. Not confirmed by a run that a tool has
ever done this.

**Done, 26 December 2026.** Such a command is listed under what the tool did that is worth a look
(`watcher::remote_note`), and a hidden push after one in the same session is no longer borne out by the hook's note:
it reads "not supported by the record" and says when the command ran. Recorded as ADR-122's fourth entry of that
day.

**More than the item asked:** git's own note, read when the report is made, is held back the same way for a push
that names a commit (ADR-159, an entry of the same day); and `git push .` or `git fetch .` told to write under
`refs/remotes/` is listed with `git update-ref`.

**Checked:** a control in each test (the same session without the command), `av report` run as a person runs it, and
twelve rules broken on purpose, each failing a test.

**Not done:** it reads the session and not the whole record, and the line's copy of the command, cut to 300
characters. **Still not confirmed by a run** that a tool has ever done this.

