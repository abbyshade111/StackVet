# The design prompts name headings the notes reader does not count

**Status:** done, 21 December 2026

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The design prompts tell the AI coding tool to write under headings such as "Every way to sign in"
and "How long someone stays signed in" (design-sign-in), "Business limits" (design-limits), and "What the app logs"
(design-logging) in `security-notes.md` (`data/design-prompts.json`). `stackvet_check` then counts nothing under them,
because the notes reader finds a section by a heading that starts with its `V` id, or by a section's `heading` field
(`crates/sv-check/src/notes.rs`), and no section in `data/security-notes.json` has one. A tool that follows the prompts
word for word gets no credit for its answers.

**What to do.** Either the prompts name the `## V…` headings the reader counts, or the sections the prompts name get
the `heading` field, so the reader maps them to their requirements. A test that every heading a design prompt names is
one the notes reader counts keeps them together.

**Built, 21 December 2026.** The notes reader finds a section by its title alone too, as the whole heading (`##` or
`###`, in any case, a trailing colon or full stop ignored), after its id and its own `heading`
(`Catalog::section_of`, `crates/sv-check/src/notes.rs`). The prompts already name the sections by their titles, so
neither the prompts nor `data/security-notes.json` changed. A heading that is no section's title still counts for
nothing and is still named as the owner's own (backlog 0542). Tests: `crates/sv-check/tests/design_prompt_headings.rs`
reads every heading a design prompt names for security-notes.md (six today) and holds each to one section; the
notes test that said a title alone finds nothing now says the opposite, with a heading that is no title in its place.
