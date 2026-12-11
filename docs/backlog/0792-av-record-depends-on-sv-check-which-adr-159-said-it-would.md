# av-record depends on sv-check, which ADR-159 said it would not

**Status:** partly done: moving the listed parts of sv-check into a crate below it, so the dependency can go: the owner's to say; the list of what AgentVet uses is held by a test (11 December 2026)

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

**Claimed for the smaller of the two first steps, 11 December 2026:** name the parts of `sv-check` that AgentVet's
two crates use, and hold that list with a test, so AgentVet cannot come to rest on one of `sv`'s checks without
the test failing and the list being changed on purpose. Nothing is moved between crates in this step, and
whether to move them at all stays the owner's to say.

