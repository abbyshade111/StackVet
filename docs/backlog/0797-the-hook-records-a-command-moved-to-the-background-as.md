# The hook records a command moved to the background as finished without an error

**Status:** open

Found in the keyboard trial of 10 December 2026 (backlog 0771, part 2; ADR-159, Later, 10 December 2026, "a command stopped partway and a command refused, with the owner at the keyboard").

**What was seen.** In a practice session (Claude Code 2.1.341, the desktop app), `python3 -m unittest test_slow.py`
was running, a test that waits 90 seconds. The owner typed a message while it ran. Claude Code moved the command to
the background, so that the message could reach the tool, and gave the tool an answer with no error that said so:
"Command was moved to the background ... it was not interrupted". It then ran the hook that follows a tool that
worked (`PostToolUse`), 32 seconds after asking permission for the command. The tool stopped the run itself a few
seconds later. The test never finished.

**What the record says.** One line, the same as for a command that ran to its end. `av report --hook-record` says:
"3 of the commands ran tests; the last ... `python3 -m unittest test_slow.py`, which finished without an error."
With the session's last sentence changed in a copy to "All the tests pass.", `av` says: "In line with the record:
the last test command before it ... finished without an error". So a run that was stopped stands as support for a
claim that the tests pass, in `av` and in `sv`'s own reading of the hook record (ADR-122).

**Why.** The hook takes "Claude Code ran the hook after the tool" to mean "the command finished"
(`crates/av-record/src/hook_record.rs`). It reads nothing of the tool's answer, by design: it keeps no output.

**Not found out.** Whether a command the tool itself starts in the background (`run_in_background`) is handed to
the hook the same way; it is likely, and worse, since a test suite is the usual thing to run so. And what Claude
Code hands the hook of the answer: the trial's logging hook did not keep the names of the answer's fields. The
session's own file holds `backgroundTaskId` and `interrupted: false` for this call.

**A first step.** In a practice session, log the names of the fields of `tool_response` for a command moved to the
background and for one started there. If a field says so, the hook keeps one fact more (that the command was left
running, never its output), and both readers say "was started and left running; how it ended is not recorded" and
count it as no support for any claim. If no field says so, the report's sentence changes from "finished without an
error" to what the record can really show. Either way this changes what the hook keeps or what a report concludes:
a dated entry on ADR-122 and on ADR-159, and the proposal goes to the owner in the claim.
