# A confirmed security note whose seal broke is not said to have been changed

**Status:** claimed by the Claude Code session on the owner's Mac that built 1007, 28 December 2026

**Found** 28 December 2026, while trying backlog 1007 by hand.

**What happens.** When a person has confirmed a section of `security-notes.md` that the AI coding tool wrote, and the section, its day, or its name is changed
afterwards, the report counts it as the tool's word, as it should. It does not say why: it reads "your AI coding tool wrote it", exactly as for a section
nobody ever confirmed. An answer under `[design]`, and a section that is the owner's own, say that the seal does not match what is written and that it was
changed after `sv review` recorded it (`evidence` in `crates/sv-check/src/notes.rs`, the arm for `Writer::AiTool`). So a change made after a person signed goes
unnoticed.

**What to do.** Where such a section has a seal that does not hold, say so in the same words as for the owner's own section, and say to run `sv review` again.
What it counts as does not change.
