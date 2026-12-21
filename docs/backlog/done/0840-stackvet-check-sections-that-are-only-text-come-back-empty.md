# stackvet_check sections that are only text come back empty to a tool that reads the structured result

**Status:** done, 21 December 2026

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** `stackvet_check` from the MCP image gave "Findings set aside as false alarms (1)" and "Reviews in
stackvet.toml that were not counted (7)" in its list of sections. Asked for `set-aside`, `not-counted`, or `all`, the
answer had the counts and the list of sections, and no entries. `contradicted`, `threats` and `tests` came back the same
way. The seven reasons were only readable from `report.json`, written with `stackvet_write_report`. So the AI coding
tool could not tell the owner which of their reviews counted, or why the rest did not (see backlog 0831).

**Why, very likely.** These sections are built as text only: in `crates/sv-cli/src/mcp/check_text.rs` they are made
with no structured fields (`Section::new(..., &[])`, about line 403 for `set-aside`), and the part list shows `"fields":
[]` for each. A client that shows a tool the structured result rather than its text, as Claude Code did here, gets
nothing for them. Not confirmed by reading the raw MCP response.

**What to do.** Give each of these sections a structured field (`setAside`, `notCounted`, `contradicted`, `threats`,
`tests`) with its entries, as `findings` and `questions` have. Or, for a section that stays text only, put its text in
the structured result too. Add a test that every section named in the part list carries its entries in the structured
result.

**Built, 21 December 2026.** The five sections that were text alone now carry their entries in the structured result:
`contradicted` (each claim, as `claims` gives it), `threats` (id, element, description, status, and what was found),
`tests` (id and level), `setAside` (the entry and where to report it against the rule), and `notCounted` (each line,
with its reason). The whole answer gives each list, empty or not, and a part leaves out one it holds none of, as for
the other lists (`crates/sv-cli/src/mcp/check_text.rs`; their schema in `crates/sv-cli/src/mcp/catalog.rs`). `tests`
gives the id and level alone: with the requirement's words as well, the whole check of a small app no longer fitted
one answer, and the words are in the text and in `stackvet_spec`. Tests:
`crates/sv-cli/src/mcp/check_sections_structured_tests.rs` (each section's listed entries equal its structured ones,
for a sealed review set aside, an AI tool's proposal not counted, and flask-booking's contradiction, threats, and tests),
and the existing test that joins every page of a long check and holds it to the whole.
