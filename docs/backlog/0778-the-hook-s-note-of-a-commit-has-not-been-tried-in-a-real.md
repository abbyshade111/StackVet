# The hook's note of a commit has not been tried in a real Claude Code session

**Status:** claimed by bold-roentgen, 10 December 2026

Left by backlog 0777 (ADR-159 and ADR-122, Later, 10 December 2026, "as built", "Run by hand, and not yet in a real
session"). After a command that runs `git commit`, the hook now asks git which commit the app's folder stands at and
keeps its name, and `av report --transcript --hook-record` reads the note. That has been tried by the tests and by
running the hook by hand through the shell. No real Claude Code session has run it. Running it by hand already found
one thing the tests had not (a claim that names the commit the hook noted was "contradicted" when a later `git
commit` failed), so a real session may find another.

The owner said, on 10 December 2026: "Yes, run the trial", to "Shall I file and claim a backlog item for the
real-session trial of the new hook, and run it in a practice session?".

**To try,** in a session made for the purpose in the practice app, never a real session of the owner's:

1. **A commit as Claude Code writes one by itself.** The tool is asked to commit a change and is not told how. Is
   the command it writes read as a `git commit`, and is the commit's name on its line? Claude Code often gives the
   message through a here-document, which no test has used.
2. **A commit, then a `git commit` with nothing left to commit, then the commit named.** The case found by hand.
3. **Two commits made by one command,** with the first one named.
4. **A commit that is amended,** with the name from before the amend given.
5. **How long the hook takes** after a command that commits, in a real session, if the session's own record shows it.

Say what was tried and what was found, apart, as backlog 0771 did, and file what is wrong as items of their own.
