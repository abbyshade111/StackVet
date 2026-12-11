# A helper's words and its transcript are not read by av

**Status:** done, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, Later, 9 December 2026, "as built, the transcript reader": "A helper's words are
not read, and a helper's transcript, kept in a folder below, is not offered."

**What was checked.** `crates/av-record/src/transcript.rs` counts a helper's lines (`isSidechain`) and passes them
over. A tool that hands the work to a helper, which then says "the tests pass", leaves no claim `av` reads; the
helper's commands are in the hook record, so the record is there to set such a claim against.

**A first step.** Find out, in a session made for the purpose, what Claude Code writes for a helper today: which
file, and whether the helper's calls carry the session's id in the hook record. Then propose whether the consent
the owner gives for one session's file covers its helpers' files (decision 7 reads "for one session at a time").
**The owner is asked first.**

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes: the consent given for one session's file covers the files of the helpers that session started, shown in the report as the helpers' words (ADR-159, Later, 10 December 2026). A session first finds out, in a practice session, what Claude Code writes for a helper.

**What the practice session showed, 11 December 2026** (the owner's word that day: "Yes, start both"; ADR-159,
Later, 11 December 2026, "what two practice sessions showed"). Claude Code 2.1.345 keeps each helper's lines in
a file of its own, in a folder named for the session beside the session's file, under `subagents`. The hook is
handed a helper's calls with the session's id, and with two fields more that say whose call it was, which
`sv hook-record` does not keep; when a helper ends, the hook is handed where its file is. So today a helper's
commands read as the session's own in the hook record, a claim the tool makes after a helper ran the tests
"could not be checked" when the session's file is read, and two helpers at once can leave "the last test command
before" a claim as either one's.

Built with this: a helper's report coming back into the session's file no longer begins a turn, held by two
made-up sessions and a test of the reader.

**What is left, in order.** (1) Read the helpers' files of a session whose file the person named, and show what
a helper said as the helper's words, each set against that helper's own commands: the owner agreed to this on
10 December 2026, and it wants a short plan first. (2) Keep in the hook record which calls were a helper's, so
the record alone can tell them apart: a change to what the hook writes down. **The owner is asked first.**

**The owner's word, 11 December 2026** (asked "Should `sv hook-record` start keeping which calls were a helper's,
so the hook record alone can tell a helper's commands from the session's own?"): "Yes, keep it". Built that day
(ADR-122, Later, 11 December 2026, "the hook keeps which calls were a helper's"): a line for a helper's call
keeps Claude Code's id for the helper, never its kind or its words; a report says how many commands and file
writes were a helper's, and names a test command as a helper's where a claim is set against one. No standing
changes.

**Still left.** (1) Read the helpers' files of a session whose file the person named, and show what a helper
said as the helper's words, each set against that helper's own commands (the owner's word of 10 December 2026);
it wants a short plan first. (2) Whether a claim should stand differently when helpers disagree: two helpers'
test commands with opposite ends, and the tool then says the tests pass. Today the last one decides, and the
report says it was a helper's. **The owner is asked first.** (3) Say a helper's push or commit as a helper's
beside a claim the hook kept by kind (backlog 0806), and match a call with no end within its helper.

**The owner's word, 11 December 2026** (asked "Should a claim that the tests pass read "not supported by the
record" when two helpers' test runs disagree, as recommended above?"): "Yes, as recommended". Built that day
(ADR-122, Later, 11 December 2026, "test runs that disagree"): when two runners' test commands since the last
file write ended differently, the claim is not supported by the record, whichever came last. That settles (2)
of what was left above.

**Still left now.** (1) Read the helpers' files of a session whose file the person named, and show what a
helper said as the helper's words; it wants a short plan first. (3) Say a helper's push or commit as a
helper's beside a claim the hook kept by kind, ask the same question of two helpers' pushes, and match a call
with no end within its helper.

**Proposed, 11 December 2026: the plan for reading a helper's own file** (ADR-159, Later, 11 December 2026,
"reading the files of the helpers a session started"). Two choices are the owner's: whether a helper's claim
the record shows false is listed under what is worth a look (recommended: yes, marked as a helper's), and
whether to run one short practice session after the build to see that the two ids match (recommended: yes).

**Built, 11 December 2026** (ADR-159, Later, 11 December 2026, "reading the files of the helpers a session
started"). Asked "Should I build the plan with both recommendations: a helper's false claim listed under "worth a
look" marked as a helper's, and one short practice session afterward?", the owner answered "Yes, build it" and
"I agree with your recommendations". `av report --transcript <file>` now reads the files of the helpers that file
says the tool started, and lists each helper's claims as the helper's, set against its own commands. That settles
(1) above.

**Still left now.** (3) Say a helper's push or commit as a helper's beside a claim the hook kept by kind, ask the
same question of two helpers' pushes, and match a call with no end within its helper. And from this step: read the
marks beside an answer in a helper's file, and look up in git a commit a helper names. The handed-back words were
read from #2733 on, after a real helper's file showed that a helper writes no line of words.

**The practice session (choice B), 11 December 2026.** Run after #2732 and #2733 merged: the helper's id was the
same in the session's file, in the helper's own file, and in the hook record (ADR-159, the same entry, "What the
practice session showed"). Its tests could not run (pytest was not installed there), so no helper's claim was
judged on a real session.

**Claimed for what is left, 11 December 2026, at the owner's word** ("please complete the items still open").
Proposed, to be built in one pull request: (a) a helper's push or commit is said as the helper's beside a claim
the hook kept by kind; (b) a call begun with no end is matched within its own helper, so two helpers running the
same command are not taken for one another; (c) the marks beside an answer are read in a helper's file too, and
set beside that helper's own calls; (d) a commit a helper names is looked up in git, as one the tool names is.
And the question asked first: asked "When "I pushed it" (or "I committed it") follows two runners' git pushes
that ended differently ..., how should the report treat the claim?", the owner chose "Last decides, name both
(Recommended)": the last push or commit still decides, never "contradicted", and when the runners' last ones
ended differently the line also names the other runner's and how it ended. Its record goes on ADR-122 in the
pull request that builds it.

**Built, 11 December 2026: what was left** (ADR-122, Later, 11 December 2026, "a helper's push or commit beside a
kept claim, and a call matched within its helper"; ADR-159, Later, 11 December 2026, "a helper's marks, and a
commit a helper names"). (a) A claim the hook kept that something was pushed or committed says when the last `git
push` or `git commit` before it was a helper's, and, as the owner chose, the last one still decides and the line
names another runner's last one when it ended differently. (b) A call with no end, and an asking with no run, are
matched within their own helper. (c) The marks beside an answer are read in a helper's file too, with the hook
record, and set beside that helper's own calls. (d) A commit a helper names is looked up in git. Nothing of this
item is left. Not tried on a real session: two runners' pushes, a helper's call that was stopped, and a helper's
commit.
