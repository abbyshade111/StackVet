# The hook notes the commit only after git commit, not after a merge, a cherry-pick, or a push

**Status:** on hold: the owner's word: on 10 December 2026 the owner chose to note `git commit` alone for now

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-122 and ADR-159, Later, 10 December 2026 (backlog 0777): only `git commit` is noted, "as
the owner chose"; the other commands that make a commit, and `git push`, are not.

**What was checked.** `hook_record::commits` asks `claims::runs_git(command, "commit")` and nothing else. A commit
made by `git merge`, `git cherry-pick`, `git revert`, `git rebase`, `git am`, or `git pull` leaves no note, and
after a `git push` nothing is kept of where the folder's note of the remote stood.

**A first step.** For each command, try in a throwaway repository what it leaves and whether one read-only
question to git says it, as backlog 0777 did for `git commit`. A push is the harder one: whether it arrived is the
remote's to say, and `sv` asks no remote anything.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: `git commit` alone stays noted.
