# The name of whoever confirms a security note is not kept

**Status:** claimed by the Claude Code session on the owner's Mac that built 1006, 28 December 2026

**Found** 28 December 2026, while building backlog 1006.

**What happens.** When a person confirms a section of `security-notes.md` that the AI coding tool wrote, `sv review` asks for their name and says "Recorded as
confirmed by Sam Lee". Only the seal is written. The name is in neither the file nor what the seal covers (`notes_confirmed_fields` in
`crates/sv-check/src/seal.rs`), so the report says "confirmed by a person", and the OSCAL export names the party "A person the report does not name". An
assessor cannot tell whose word it is, and the person was told it was recorded.

**What to do.** Write the name on the seal's line, under the seal, as backlog 1006 does with the day, and give it in the report and the export. A seal made
without one goes on holding.
