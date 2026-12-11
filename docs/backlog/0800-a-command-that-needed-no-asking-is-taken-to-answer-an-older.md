# A command that needed no asking is taken to answer an older asking that nothing answered

**Status:** claimed by bold-roentgen, 10 December 2026

Found in the second keyboard trial of 10 December 2026 (backlog 0771, part 2; ADR-159, Later, 10 December 2026, "a second session at the keyboard").

**What was seen.** In the same session: the owner allowed a test run and interrupted it, so its asking had no run
after it. Two commands later the tool ran `cat` on a file, which Claude Code did not ask about. `av report
--hook-record` then said: "You were asked for permission 4 times; the tool then ran after 3, and did not after 1."
Only two of the four askings were followed by a run of what was asked. On a copy of the record cut off before the
`cat` line, `av` said "ran after 2, and did not after 2", and listed the interrupted run.

**Why.** `crates/av-record/src/asked.rs`, "Which asking a run answers": a run answers the open asking with the same
fingerprint, and "with no such asking, the newest open one for that tool, since a tool asks and is answered before
the next thing happens". The second rule was written for an input changed between the asking and the run. It also
lets any later command that was never asked about close an asking that a refusal, or an interrupt, left open. So a
refused `rm` followed by an unasked `ls` reads as "asked, and then ran", and the refusal drops out of the report.
That is the report's main line about a no, hidden by the most ordinary thing a tool does next.

**Tried by hand.** The real hook was handed a made-up asking for `rm scrap.txt` and then a run of `ls`, in a
throwaway folder with a record of its own. `av report --hook-record` said: "You were asked for permission once;
the tool then ran after 1, and did not after 0."

**A first step.** A test with exactly that record: asked for one command, no run, then a run of another command
with no asking; it must stay "asked, and did not run". Then narrow the second rule: a run with another fingerprint
answers an open asking only when nothing else came between them in that session (no other asking, no turn's end),
or drop the rule and say of an asking whose input was changed that it was changed. Break the rule and watch which
tests go red before choosing. This changes what a report concludes: a dated entry on ADR-159.
