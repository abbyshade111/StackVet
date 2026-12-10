# The claim reader has not been tried on a real session with file edits

**Status:** claimed by Claude Code session (AgentVet, transcript), 10 December 2026

Left by backlog 0768, part 3 (ADR-159, Later, 9 December 2026, "as built, the claims found in a transcript",
"Tried, and not tried"). The reader places each recorded command and file write before or after a claim by a
fingerprint: the hook keeps one of what each call was given, and the reader takes the same one from the transcript.
That has matched on a real session only for commands, in one trial, on Claude Code 2.1.337 in the desktop app.

**Not tried, and to try,** in a session made for the purpose, never a real session of the owner's:

1. **File edits.** A session in which the tool edits and writes files, then says a file was not changed. Do the
   fingerprints of Edit and Write in the transcript match the hook record's? If Claude Code hands the hook something
   other than what the transcript holds for an edit, every such claim is "could not be checked", which is honest and
   useless.
   **Part status:** claimed by Claude Code session (AgentVet, transcript), 10 December 2026
2. **A command the person interrupts, and one the person refuses.** The build takes a call with no line in the
   record, after the record's first line, for one that did not finish. See what each really leaves in the two files.
   **Part status:** claimed by Claude Code session (AgentVet, transcript), 10 December 2026
3. **A long command.** The hook cuts a command short at 300 characters for what it keeps; the fingerprint is of the
   whole. Confirm on a real one.
   **Part status:** claimed by Claude Code session (AgentVet, transcript), 10 December 2026
4. **Another version of Claude Code, and the command-line tool.** The transcript's format is internal and changes.
   **Part status:** open

Say what was tried and what was found, apart, as backlog 0718 did, and file what is wrong as items of their own.
