# Nothing records the owner's word for a task file, so it always reads as the tool's own

**Status:** claimed by bold-roentgen, 11 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, part 3 (21 November 2026): "Recording the owner's word for an envelope is not
built." The report says of every task file that, until the owner's word for it is recorded, it may be the tool's
own.

**What was checked.** `crates/av-record/src/envelope.rs` has that sentence and no way to lift it. `av checkpoint`
already signs with the owner's key (`crates/av-cli/src/checkpoint.rs`), and `sv review` records the owner's word for
an answer in `stackvet.toml` (ADR-022, ADR-026).

**A first step.** `av checkpoint`, or a command beside it, signs the task file's fingerprint as it signs a record's
end, and the report then says "your word, recorded on such a date" for a file that still matches, and that it
changed since when it does not. A proposal in the claim: it is a new use of the owner's key.

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes: `av checkpoint`, or a command beside it, may sign a task file's fingerprint with the owner's key (ADR-159, Later, 10 December 2026).
