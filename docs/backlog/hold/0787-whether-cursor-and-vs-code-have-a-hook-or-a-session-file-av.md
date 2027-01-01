# Whether Cursor and VS Code have a hook or a session file av could read was not found out

**Status:** on hold: the owner's word on which of Cursor and VS Code to try a hook in first, if either, and a session in that tool on the owner's computer; what each tool's own pages say is in ADR-159, Later, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, part 12 (22 November 2026): "Cursor and VS Code: whether either has a hook for this
was not found out, because their documentation could not be reached from the session that built this." And the
report says, each time: "For Cursor and VS Code, no page av's makers read describes the file, and av does not read
one."

**What was checked.** `sv connect --hook` is offered for Claude Code alone, and the transcript reader reads Claude
Code's file alone. The owner's answer of 21 November 2026 was "any agent, not only coding tools".

**A first step.** Read each tool's own documentation for a hook that is handed the command it ran or the file it
wrote, and for where it keeps a session's messages, from a session that can reach those pages (the Claude Code
sandbox cuts downloads short). Write down what each page says with its address and date, as backlog 0768's first
part did, before anything is built on it. A hook for another tool changes what `sv connect` prints (ADR-101,
ADR-122).

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: it waits until the owner uses one of the two regularly, and that one is tried first.
