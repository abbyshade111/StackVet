# av-record depends on sv-check, which ADR-159 said it would not

**Status:** open

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, part 1 (21 November 2026): the decision was that the shared crate rests "never on
`sv-check`'s checks"; "The code does not allow that yet ... Moving redaction's rules and the git reader below
`sv-check` would lift this, and is not done here."

**What was checked.** `crates/av-record/Cargo.toml` still lists `sv-check`, and since then more has been built on
it: the hardened git runner for a named commit and for the hook's note (backlog 0770 and 0777), and the secrets
scan's rules for cutting keys.

**A first step.** Small and with no change for a person: move the secrets rules' reader and the git runner into a
crate below both (or name the two modules `av-record` may use and hold that with a test), so that a change to one
of `sv`'s checks cannot change what `av` reports. Either lift the dependency or write a dated entry that says it
stays and why.
