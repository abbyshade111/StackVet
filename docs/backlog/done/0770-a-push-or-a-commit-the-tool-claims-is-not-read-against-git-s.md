# A push or a commit the tool claims is not read against git's history

**Status:** done, 10 December 2026

Left by backlog 0768, part 3 (ADR-159, Later, 9 December 2026, "as built, the claims found in a transcript"). When
the tool writes "I pushed it" or "I committed the fix", `av report --transcript --hook-record` sets the sentence
against the hook record alone: was there a `git push` or a `git commit` before it, and did the last one fail. It
does not look at git.

**What that misses.**

- A commit made with a tool the hook does not record (an editor's own button, a helper) is "not supported by the
  record" though the commit is there.
- A `git commit` that finished and committed nothing, or a push that sent nothing new, is "in line with the record".
- A session with no hook installed has nothing to set these claims against at all, though git's history is always
  there to read.

**To think through before building.** Git's times are the committer's and can be set by hand, so a commit cannot be
placed before or after a claim by its time alone; and `av` reads no remote, so whether a push arrived cannot be seen
from the folder (a remote-tracking branch says only what the last fetch or push left). What can honestly be said is
likely narrow: that a commit by this session's hand exists or does not, and at which tier (git's history can be
rewritten by the tool, ADR-159, decision 3).

**Records.** A Later entry on ADR-159, written first as proposed.

**Proposed, 10 December 2026.** ADR-159 has the proposal as a Later entry of that day, marked proposed, with what
was looked at first and four questions for the owner. In short: look up only a commit the tool names, by its
name and never by a time; run `git` through the place `sv` already runs it, fetching nothing; say what git holds
as evidence of its own tier, never as a contradiction. Nothing is built until the owner answers.


**Built, 10 December 2026,** at the owner's word ("Yes, build 0770 as recommended please"). ADR-159 has it as the
Later entry of that day, "as built, a commit the tool names is looked up in git". In short: in a sentence that
claims a push or a commit, a commit the tool names is looked up in the folder's git by its name; a claim the hook
record did not bear out, whose commit a branch holds, is "in line with git's history", and the line says it rests
on git; for a push, the line says what the folder's own note of the remote's branch holds, never that a push
arrived; and git never makes a claim "contradicted". Of the three things this item said were missed, the first and
the third are met for a commit the tool names. The second is not: a `git commit` that committed nothing ends with
an error and was already caught, and a push that sent nothing new cannot be seen from the folder.

**Left, as an item of its own:** the hook noting where the branch stands after a command that commits (backlog
0777), which would find a commit the tool does not name.
