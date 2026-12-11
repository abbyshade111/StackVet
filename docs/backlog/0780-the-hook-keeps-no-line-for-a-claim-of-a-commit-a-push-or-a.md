# The hook keeps no line for a claim of a commit, a push, or a file left alone

**Status:** claimed by bold-roentgen, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, Later, 10 December 2026, "the hook's note of a commit, tried in a real Claude Code
session", "Seen in passing": Claude Code handed the hook each of the tool's five messages, whole, and the hook kept
no line for them.

**What was checked.** `hook_record::claims_in` knows two sorts of claim: that the tests pass, and the claims about
security in `sv_report::hook::CLAIM_KINDS`. The transcript reader knows four (`claims::Kind`): tests pass, pushed,
committed, and a named file not changed. So three of the four are read only from the session's own file, which is
the tool's word for what it said and the lowest of the records; the tool could rewrite that file and the claim
would be gone, with nothing in the hook record to show it was ever made.

**A first step.** Have the hook keep the kind for those three as it does for the tests, never the words, and have
the report say when the hook record holds a claim the transcript does not. **This changes what the hook keeps
(ADR-122), so ask the owner before building,** with the proposal in the claim.

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes: the hook keeps the kind of claim for a commit, a push, and a file left alone, as it does for the tests, never the words (ADR-122, Later, 10 December 2026). A session may build it, with the as-built entry on ADR-122.
