# The hook records a command moved to the background as finished without an error

**Status:** claimed by bold-roentgen, 10 December 2026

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

**Found out in a second session the same day.** *A command the tool itself starts in the background* (`run_in_background`)
is the same, and worse: Claude Code ran the hook after the tool two seconds after the asking, for a test that takes
90, and the record says it finished without an error. *The hook is told:* the answer it is handed has a field
`backgroundTaskId` (and `backgroundOutputPath`) for such a command, and has neither for one that ran to its end.
*No hook runs when the background command ends,* so nothing a hook keeps can say how it ended. In that session the
tool later wrote "The slow test passed", which was true, and `av` called it "In line with the record" on the
strength of the line written at the start; had the test failed, the record and the verdict would have been the same.
Not seen: what the hook is handed for a command *moved* to the background by a message; the session's own file holds
the same `backgroundTaskId` field for it, and in the second session the two had the same field names.

**A first step.** The hook keeps one fact more for a command whose answer has `backgroundTaskId`: that it was left
running, never its output. Both readers then say "was started and left running; how it ended is not recorded", count
it as no support for any claim, and say of a claim that follows it "could not be checked", not "in line". A test for
each reader, and a break that puts the old reading back to see them go red. This changes what the hook keeps and
what a report concludes: a dated entry on ADR-122 and on ADR-159, and the proposal goes to the owner in the claim.
