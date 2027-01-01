# The claim reader has not been tried on a real session with file edits

**Status:** on hold: a session with the claude command-line tool and one on Windows in PowerShell: the owner's Mac has neither the command-line tool nor PowerShell (part 4)

Left by backlog 0768, part 3 (ADR-159, Later, 9 December 2026, "as built, the claims found in a transcript",
"Tried, and not tried"). The reader places each recorded command and file write before or after a claim by a
fingerprint: the hook keeps one of what each call was given, and the reader takes the same one from the transcript.
That has matched on a real session only for commands, in one trial, on Claude Code 2.1.337 in the desktop app.

**Not tried, and to try,** in a session made for the purpose, never a real session of the owner's:

1. **File edits.** A session in which the tool edits and writes files, then says a file was not changed. Do the
   fingerprints of Edit and Write in the transcript match the hook record's? If Claude Code hands the hook something
   other than what the transcript holds for an edit, every such claim is "could not be checked", which is honest and
   useless.
   **Tried, 10 December 2026.** Two edits of one file and one new file, in a session made for the purpose. For all
   three, the fingerprint the hook kept is the one the reader takes from the transcript, so each write was placed.
   "I did not change `calc.py`", said after editing it in that turn, came out contradicted by the record; the same
   said of a file written a turn earlier came out not supported; and of a file never touched, in line.
   **Part status:** done, 10 December 2026
2. **A command the person interrupts, and one the person refuses.** The build takes a call with no line in the
   record, after the record's first line, for one that did not finish. See what each really leaves in the two files.
   **Tried in part, 10 December 2026.** A command refused by a hook before it ran, and two the tool's own Bash tool
   turned away (one given a field it does not take, one a foreground `sleep`): each is in the transcript with an
   error, and none has a line in the hook record, as the build takes it. For the two the Bash tool turned away, no
   hook was run at all, not even the one before a call. **Not tried:** a command a person interrupts, and one a
   person refuses at the prompt. The Bash tool refuses a long foreground wait, and the trial's session declined two
   other long commands as ways around that, which was its call to make. Both need a person at the keyboard: ask for
   a long run of the tests and press Stop, and refuse a command when asked.
   **Tried with the owner at the keyboard, 10 December 2026** (ADR-159, Later, the same day). *A command the person
   refuses at the prompt:* the hook record holds that the person was asked and nothing after, as the build takes it;
   the session's own file says the person rejected it, which `av` does not read (backlog 0798). *A command the person
   interrupts:* not seen. The owner found no control in the desktop app that stops a running command and typed
   "stop" as a message; Claude Code moved the command to the background and told the hook it had finished, so the
   record says a test run that never ended "finished without an error" (backlog 0797).
   **Tried again the same day, with the Escape key.** *A command the person interrupts:* no hook runs after it, so
   the hook record holds only that the person was asked, and for a command run without asking it would hold nothing
   (backlog 0799). The session's own file says it "was stopped while running, not refused before it ran". `av`
   counted the interrupted run as one that then ran, because a later command that was never asked about was taken
   to answer its asking (backlog 0800). So both cases are seen, and neither reads right yet.
   **Part status:** done, 10 December 2026
3. **A long command.** The hook cuts a command short at 300 characters for what it keeps; the fingerprint is of the
   whole. Confirm on a real one.
   **Tried, 10 December 2026.** A command of 345 characters: the record keeps 322 characters of it, the
   fingerprint is of the whole, and it matched the transcript's.
   **Part status:** done, 10 December 2026
4. **Another version of Claude Code, and the command-line tool.** The transcript's format is internal and changes.
   **Seen in passing, 10 December 2026:** the trial's session was written by version 2.1.341, not the 2.1.337 the
   reader was made against, in the desktop app. Every line was read, and the report said which version it was made
   against. **Not tried:** the command-line tool, and PowerShell.
   **Part status:** open

Say what was tried and what was found, apart, as backlog 0718 did, and file what is wrong as items of their own.

**The trial, 10 December 2026.** ADR-159 has the entry, with what was tried and what was found, apart. One thing
was found wrong and is an item of its own: a sentence that takes back an earlier claim is read as making it
(backlog 0774).

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: part 4 waits for the command-line tool or PowerShell, as before.
