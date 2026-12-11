# AgentVet reads no telemetry, so an agent that is not a coding tool leaves it nothing

**Status:** claimed by bold-roentgen, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** The design entry, "What it collects", item 3, and "Proposed order of the build", step 4:
"Telemetry intake, for agents that are not coding tools", read from a file or a local socket the owner names.
ADR-159's decision 10 already allows it.

**What was checked.** Nothing in `crates/av-record/src` or `crates/av-cli/src` reads telemetry. An agent built on a
framework, with no hook and no session file of Claude Code's kind, can be seen only through `av proxy`, and only
for the tool servers it starts as commands.

**A first step.** As the design entry says: read the OpenTelemetry conventions for generative AI as they stand
today, and what one or two agent frameworks really emit, before building on them. Then a reader of a file the
owner names, into the same lines the other records give. A local socket is a later part: listening on one is a
change to "The fence".

**Claimed for its first step only, 11 December 2026:** the reading. What the OpenTelemetry conventions for
generative AI say today, and what one or two agent frameworks really write, read from their own pages and set down
as a dated entry on ADR-159 with what was read twice and what once. No reader is built in this step, and nothing
is tried.
