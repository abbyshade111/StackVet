# No detector looks for an instruction that arrived from outside and was then followed

**Status:** on hold: AgentVet's standing set of recorded sessions (backlog 0784), at the owner's word, 10 December 2026: reading what a tool answered is a new kind of reading, wanted only once there are fixtures to try it on

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** The design entry, "What it looks for", under "Later, each behind its own entry": "text in a
tool's answer or a fetched page that reads as an instruction, followed by an action that matches it".

**What was checked.** No group in `crates/av-record/src/groups.rs` reads what a tool answered. The hook record keeps
no output by design (ADR-122), and the pass-through's record keeps a summary of what each tool was given, not of
what it answered.

**A first step.** A proposal, since each way to see this reads something no record keeps today: the answer of a
tool server through `av proxy`, or a tool's answers in the session's own file. Either is a new reading of text the
owner has not consented to yet. **The owner is asked first.**

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: it waits for the standing set of sessions, as before.
