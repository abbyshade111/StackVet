# A command that writes a remote's note by hand is not listed as worth a look

**Status:** claimed by cloud session funny-thompson, 2026-12-26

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
