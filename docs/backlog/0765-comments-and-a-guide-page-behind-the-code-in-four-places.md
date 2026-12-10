# Comments and a guide page behind the code in four places, found by the tenth weekly review

**Status:** claimed by kind-mestorf, 10 December 2026

Found by the tenth weekly review of the decision records (0761, 30 November 2026). None changes what `sv` does; each
is a sentence a reader would be misled by. Left for a session to mend together, since two are in code files.

- `crates/sv-frameworks/src/data.rs`: the comment at the top and the one above the function that follows a link to the
  program still say `share/securevibe` alone. The code looks in `share/stackvet` first and the old folder after
  (ADR-036, Later, 30 November 2026).
- `docs/DESIGN.md`, "Adding an entry", and the top of `tools/design_entry.py` still say two pull requests "may take the
  same number, which harms nothing". Since ADR-060's entry of 19 October a new entry takes the next number free across
  pushed branches, and the "Decision records" check refuses a shared one.
- `crates/sv-check/src/ai/logged.rs` labels the kept log line "the AI service failing one message on purpose (V16.5.2,
  V16.5.3)", while the check it comes from is described in `crates/sv-check/src/ai.rs` as V16.5.1 and V16.5.2, and the
  credit that rests on the line is V16.3.4. Read which ids the label should carry before changing it; this review did
  not settle it.
- `.github/workflows/rust.yml`: the comment above the signing steps ("each platform's own, which is what `docker pull`
  fetches") is backlog 0748's to correct, and is named here only so it is not found a third time.
