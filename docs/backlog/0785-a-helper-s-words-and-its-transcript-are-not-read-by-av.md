# A helper's words and its transcript are not read by av

**Status:** claimed by bold-roentgen, 11 December 2026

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
