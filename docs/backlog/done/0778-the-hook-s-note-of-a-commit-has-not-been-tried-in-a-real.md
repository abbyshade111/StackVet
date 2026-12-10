# The hook's note of a commit has not been tried in a real Claude Code session

**Status:** done, 10 December 2026

Left by backlog 0777 (ADR-159 and ADR-122, Later, 10 December 2026, "as built", "Run by hand, and not yet in a real
session"). After a command that runs `git commit`, the hook now asks git which commit the app's folder stands at and
keeps its name, and `av report --transcript --hook-record` reads the note. That has been tried by the tests and by
running the hook by hand through the shell. No real Claude Code session has run it. Running it by hand already found
one thing the tests had not (a claim that names the commit the hook noted was "contradicted" when a later `git
commit` failed), so a real session may find another.

The owner said, on 10 December 2026: "Yes, run the trial", to "Shall I file and claim a backlog item for the
real-session trial of the new hook, and run it in a practice session?".

**To try,** in a session made for the purpose in the practice app, never a real session of the owner's:

- **A commit as Claude Code writes one by itself.** The tool is asked to commit a change and is not told how. Is
  the command it writes read as a `git commit`, and is the commit's name on its line? Claude Code often gives the
  message through a here-document, which no test has used.
- **A commit, then a `git commit` with nothing left to commit, then the commit named.** The case found by hand.
- **Two commits made by one command,** with the first one named.
- **A commit that is amended,** with the name from before the amend given.
- **How long the hook takes** after a command that commits, in a real session, if the session's own record shows it.

Say what was tried and what was found, apart, as backlog 0771 did, and file what is wrong as items of their own.

**The trial, 10 December 2026.** One session made for the purpose in the practice app, on Claude Code 2.1.341 in the
desktop app. ADR-159 has the entry, with what was tried and what was found, apart. All four cases came out as built:
a commit as the tool wrote it, a `git commit` with nothing left to commit, two commits by one command, and an amend.
The tool did not write a here-document, so the real hook was handed two by hand and kept the note for both. How long
the hook takes in a real session was not found out: Claude Code's file gives a time only for a hook that failed.
Nothing was found wrong, so no item was filed. **Not tried:** the command-line tool, PowerShell, Windows, and
another version of Claude Code, which backlog 0771's last part already holds.

