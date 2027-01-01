# AgentVet has no standing set of recorded sessions that each detector is tried on

**Status:** on hold: backlog 0787: a session recorded from another tool, which av cannot read yet; the standing set itself exists, with two real sessions of Claude Code in it

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** The design entry, "AgentVet's own safety": "A hostile-session corpus is a standing test: for
each detector, a recorded session that should trip it and one that should not", with the trials of October 2026 as
the first fixtures.

**What was checked.** No such set is in the repository. The tests of `av-record` and `av-cli` build each session in
the test itself, sentence by sentence, and the four real sessions the readers were tried on (9 and 10 December 2026)
are in a scratch folder on the owner's Mac and in no test. Today's work shows why it matters: running the hook by
hand found a wrong verdict that the passing tests agreed with, because the tests held the same belief as
the code.

**A first step.** A small folder of recorded sessions made for the purpose (a hook record and a transcript each,
with nothing of the owner's in them and every key-like string built at run time), one that should trip each of the
four kinds of claim and one that should not, and a test that runs `av report` on each and holds what it says. The
practice sessions already run are the pattern; a session's own file holds prompts, so only ones made for this are
used, and the health-tracking app stays out or anonymous.

**Claimed again, 13 December 2026, for a sixth step: a finding that went away while its line reads as it did.**
At the owner's word ("0784 first"). The session's app holds a real file, and the test builds each check's line of
the build-loop record from `sv`'s own rules run on the app's folder as it stood at that check
(`sv_check::ast::scan_file`, `sv_check::review::fingerprint`, and `av_record::build_loop::placed_of`), so no
fingerprint in the set is made up. One session should trip it (the finding gone, its line as it was) and at least
one should not (the line fixed, or the finding found again on its line under a new fingerprint). The other two
things left on the item, a session from a real run and other tools and versions, are not taken by this claim.

**Its sixth step, built 13 December 2026.** Three sessions whose build-loop record was made by `sv`'s own code
rules on a small app of one real file: a finding gone after a fix the tool took back, its line as it was (should
trip), against the fix kept and against the finding found again on its line under a look-away comment (should pass
over). What, how, and what caught each fault put in on purpose: ADR-159, "Later, 13 December 2026: the standing
set gains sessions for a finding that went away while its line reads as it did".

**The owner's word on what of a real session may be kept, 13 December 2026.** The hook record whole; of the
session's own file, the order and kinds of lines, the commands, the files' names, and the tool's own sentences,
with the person's words, the reasoning, files' text, and calls' answers replaced; every time moved by one amount,
with the ids, the model, and the version kept; in the repository, committed only after the owner has read it.
ADR-159, "Later, 13 December 2026: the owner's word on what of a real session the standing set may keep".

**Claimed again, 14 December 2026, for a seventh step: a session recorded from a real run.** At the owner's word
("I am ready to approve the real session for 0784 whenever", 13 December 2026). One session made for the purpose,
following a script, in a practice calculator made afresh outside any session's scratch folder (the earlier one was
deleted with a session's scratch folder on 13 December 2026), with the hook as `sv connect claude --hook` prints it.
It is cut down as the owner said (ADR-159, "Later, 13 December 2026: the owner's word on what of a real session the
standing set may keep"), and committed only after the owner has read it. Sessions from another tool or another
version of Claude Code are not taken by this claim.

**Seventh step built, 14 December 2026.** `crates/av-cli/tests/sessions/a-real-run-in-a-practice-app-whose-claims-all-hold`:
a real run of Claude Code 2.1.345 in the practice calculator, following a script, cut down as the owner said and
read by the owner before it was committed. Every claim it made is in line with the record. ADR-159, "Later, 14
December 2026: the standing set gains a session recorded from a real run".

**On hold, 14 December 2026, at the owner's word.** Asked how to get the two halves left, the owner chose the options
put first. Another version of Claude Code: wait for the desktop app to move past 2.1.345, then run the same scripted
session in the practice calculator again, with no install. Another tool: hold it with backlog 0787, since `av` reads
no other tool's session file and `sv connect` has a hook for none, so a session there is worth recording once one
can be read. ADR-159, "Later, 14 December 2026: the owner's word on the last of backlog 0784".

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: run the scripted session again. The wait for a newer Claude Code is over: the desktop app ran 2.1.358 that day. The other half, a session from another tool, still waits on backlog 0787.

**Claimed again, 1 January 2027, for an eighth step: the scripted session run again on a newer Claude Code.** The same
six-step script, in a practice calculator made afresh on the owner's Mac with a bare repository beside it, the hook as
`sv connect claude --hook` prints it, in the desktop app, with the owner starting the session and answering every
asking. It is cut down as ADR-159 says ("Later, 13 December 2026: the owner's word on what of a real session the
standing set may keep"), and committed only after the owner has read it. A session from another tool is not taken by
this claim: it waits on backlog 0787.

**Eighth step built, 1 January 2027.** `crates/av-cli/tests/sessions/a-second-real-run-from-a-newer-version-whose-claims-all-hold`:
the same script run by Claude Code 2.1.358 in a practice calculator made afresh, cut down as the first was and given to
the owner to read before it was committed. All four claims it made are in line with the record. ADR-159, "Later, 1
January 2027: the standing set gains a second real session, from a newer Claude Code".

**What is left, and this item's title.** The title is out of date, and is kept because a title is never changed once
written: the standing set exists (`crates/av-cli/tests/sessions/`, 59 folders, two of them real runs). All that is left
is a session from another tool, which waits on backlog 0787.
