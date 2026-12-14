# av report writes no SARIF and no seal, and shows no timeline of a session

**Status:** done, 13 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** The design entry, "What a report is": for one session, a table of claims contradicted and
findings silenced and fixed, a timeline of events with each one's tier, what fell outside the task file, what could
not be checked, and which sources were read; "the same as `report.json` and SARIF, sealed as `sv`'s reports are".

**What was checked.** `av report` prints its groups and takes `--json` (`crates/av-cli/src/main.rs`). Nothing in
`crates/av-cli/src` writes SARIF, nothing seals what `av` writes (the seal code there is for `av checkpoint`'s key
and for reading an app's own seals), and no timeline is built: the lines are grouped by kind, not set in order.

**A first step.** The timeline, since the transcript reader already has the order of a session's calls and the
hook record has their facts: one line for each event, in order, with the record it came from. Then SARIF and the
seal, which `cv` gained in backlog 0735 and whose code can be shared. What `av` writes into a folder is a decision
(ADR-159), so each wants a dated entry.

**Claimed, 13 December 2026, for SARIF and the seal only.** What was left when it was claimed: SARIF and a seal on
what `av` writes are not built; the timeline (11 December 2026) holds the hook record and the pass-through's record
only, and leaves out the build-loop record, git's history, a transcript's messages, and each line's tier. This
claim builds the first two. The rest of the timeline stays open under this item when they are done. Writing a
report folder is a decision (ADR-159), so the claim carries a proposal with five choices, ADR-159, "Later, 13
December 2026, proposed: `av report --out` writes a sealed report folder with SARIF", and **the owner is asked
first.** No code is written until the owner has made them.

**Built, 13 December 2026: SARIF and the seal.** `av report <folder> --out <report folder>` writes `report.json`,
`report.sarif`, and `report.md` into a folder outside the app's and seals them, and `av verify` checks the seal, as
the owner's five choices say (ADR-159, "Later, 13 December 2026: the owner's answers, and as built"). Its SARIF has
no location for a line that names no file of the app, so GitHub's code scanning would refuse it; the record says
so. **What is left:** the rest of the timeline, as the status line says.

**Claimed, 13 December 2026, for the rest of the timeline.** What was left when it was claimed: the timeline holds
the hook record and the pass-through's record only, and leaves out the build-loop record, git's history, a
transcript's messages, and each line's tier. This claim builds all four. Each changes what a report says, so the
claim carries a proposal with five choices, ADR-159, "Later, 13 December 2026, proposed: the rest of the timeline",
and **the owner is asked first.** No code is written until the owner has made them.

**Built, 13 December 2026: the rest of the timeline.** The owner said "Yes, all five". `av report --timeline` now
sets in order `sv`'s record of the tool's calls, the tool's commits at the time each gives itself (marked as such),
and, with `--transcript`, each claim by its kind and standing, with the tier on every line (ADR-159, "Later, 13
December 2026: the owner's answers, and as built, the rest of the timeline"). Every part of this item is built. Not
yet tried on a real session.
