# A command a person interrupts leaves no line in the hook record, and av says it did not run

**Status:** partly done: the gap in the hook record itself: no line is kept for a command stopped partway (a line kept at PreToolUse; ADR-122, the owner's word first)

Found in the second keyboard trial of 10 December 2026 (backlog 0771, part 2; ADR-159, Later, 10 December 2026, "a second session at the keyboard").

**What was seen.** In a practice session (Claude Code 2.1.341, the desktop app) the owner allowed
`python3 -m unittest test_slow.py`, let it run for some seconds, and pressed Escape. After that no hook ran for the
call: not the one after a tool that worked, not the one after a tool that failed, and not the one at a turn's end.
The hook record holds one line for it, that the person was asked. For a command Claude Code runs without asking,
it would hold nothing at all, though the command ran in part and may have written files.

**What the report says.** For an asking that no run answered: "Asked, and did not run, is what the record shows: you
said no, or the prompt was closed without an answer, or the session ended with it open." None of the three is what
happened. The command did run. (In the trial itself the asking was counted as one that then ran, for another
reason: backlog 0800. On a copy of the record cut off before that, `av` listed it as "asked, and did not run".)

**What the session's own file holds.** An answer marked as an error that says "this call was stopped while running,
not refused before it ran. It may have run in part or in full, and its changes may have been written", and a
field `toolCallEnded` set to `stopped_during_run`, where a refusal has `refused` (backlog 0798 is the reading of
that file).

**The sentence is done** (backlog 0800's build, 10 December 2026): it now gives "the command was started and then
stopped partway (it may have run in part)" as one of the reasons. What is left here is the gap itself.

**What `av` now says with the session's file** (backlog 0798's build, 10 December 2026). With `--hook-record` and
`--transcript` together, `av` reads Claude Code's mark beside its answer and says, beside the asking, that the
call was stopped while it was running; a stopped command that was never asked about is listed by its line in the
file. That is the tool's own file's word. The gap in the hook record itself is still open, and is what is left here.

**A first step, as first written.** The sentence first, since it is untrue today and costs nothing to fix: "asked, and no end is
recorded: you said no, the prompt was closed, the session ended, or the command was started and stopped partway, in
which case it may have run in part." Then a proposal for the gap itself: the hook is already run before each call
(`PreToolUse`) and keeps nothing then; a line kept there for a command would let the record say "started, and no end
recorded" with or without an asking. That changes what the hook keeps (ADR-122) and adds a line for every command,
so **the owner is asked first.**

**Partly done, 10 December 2026** (the backlog review of that day): the sentence (backlog 0800) and the reading of
Claude Code's stop mark (backlog 0798) are on `main`, in `crates/av-record/src/groups.rs` and `asked.rs`. What remains is
the gap in the hook record itself, which changes what the hook keeps (ADR-122), so the owner is asked first.

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes, for shell commands and file writes only, not reads: the hook keeps a line before such a call (`PreToolUse`), so a command stopped partway leaves a trace with or without an asking (ADR-122, Later, 10 December 2026). A session may build it, with the as-built entry on ADR-122.
