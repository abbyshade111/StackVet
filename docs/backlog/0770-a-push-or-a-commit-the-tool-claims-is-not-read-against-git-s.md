# A push or a commit the tool claims is not read against git's history

**Status:** claimed by Claude Code session (AgentVet, transcript), 10 December 2026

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

