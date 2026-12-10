# The hook does not note where the branch stands after a command that commits

**Status:** done, 10 December 2026

Filed at the owner's word on 10 December 2026 ("Yes, build 0770 as recommended please", whose fourth point was to
file this as an item of its own), when backlog 0770 was built (ADR-159, Later, 10 December 2026, "as built, a commit
the tool names is looked up in git").

**What is so today.** When an AI coding tool writes "I committed the fix", `av report --transcript` looks in two
places: the hook record, for a `git commit` among the session's commands, and, when the tool names a commit, the
folder's git, for that commit by its name. The second rests on git's history, which the tool can rewrite, and it
works only when the tool names the commit in the sentence that makes the claim. Git cannot say when a commit was
made: both of its times follow a date set by hand. So `av` cannot list the commits a session made, and a commit the
tool does not name is not looked up at all.

**The idea.** After a command that the hook's own rule reads as one that commits, `sv hook-record` notes where the
branch stands: the commit's name, and nothing else. That note is made by the hook, outside the tool's own account
of what it did, so it is a tier above git's history (ADR-159, decision 3). With it, `av` could say which commit a
`git commit` made, and set a commit the tool names against it.

**To settle before building. This is a decision, so its record comes first, as proposed, and the owner decides.**

- It changes what the hook record keeps (ADR-122), which today is kinds and fingerprints, never the tool's words. A
  commit's name is neither a word of the tool's nor a secret, but it is new.
- It has `sv hook-record` run `git`, which it does not do today. The hook runs after every command the tool runs,
  so it must stay quick, must go through the one place `sv` runs git (ADR-032), and must say nothing and fail
  quietly when the folder is not a git checkout.
- The hook is handed a command after it ran. The branch may have moved for another reason in between (another
  program, the person), so the note says where the branch stood, not that this command put it there.
- A command that commits and then does something else in one call (`git commit && git push`, as the one real
  session did) leaves one note, taken at the end.

**Records.** A Later entry on ADR-122 and on ADR-159, written first as proposed.

**Proposed, 10 December 2026,** at the owner's word ("Yes, claim 0777"). ADR-122 has the proposal as a Later entry of
that day, marked proposed, with what was tried first and four questions for the owner; ADR-159 has what `av` would
then say. In short: after a command the claim reader's rule reads as a `git commit`, that command's line in the
hook record gains the full name of the commit the app's folder stands at, asked of git through the place `sv`
already asks it, and nothing else. Nothing is built until the owner answers.

**Built, 10 December 2026,** at the owner's word ("Yes, build 0777"). ADR-122 has what the hook now keeps, and
ADR-159 what `av` says with it, each as a Later entry of that day marked "as built". In short: after a command the
claim reader's rule reads as a `git commit`, `sv hook-record` asks git which commit the app's folder stands at and
keeps that name on the command's line; `av report --transcript --hook-record` names the commit the hook noted in a
claim's line, says whether it is the one the tool names, and never holds a different name against the tool. One
standing changes: a claim that names the commit the hook noted is no longer "contradicted" because a later `git
commit`, with nothing left to commit, failed. Only `git commit` is noted, as the owner chose; the other commands
that make a commit, and `git push`, are not.

**Not done here:** no real Claude Code session has yet run the new hook and been read by `av`. The hook was run by
hand as Claude Code runs it, and by the tests.
