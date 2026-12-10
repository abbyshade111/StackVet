# Comments and a guide page behind the code in four places, found by the tenth weekly review

**Status:** done, 10 December 2026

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

**Done, 10 December 2026.** Three of the four mended; the fourth, in `rust.yml`, is 0748's, as said above.
- `crates/sv-frameworks/src/data.rs`: the top comment and the one above `real_place` name `share/stackvet` first and
  `share/securevibe` after it, for an install from before the rename, as `places` looks.
- `docs/DESIGN.md`, "Adding an entry", and the top of `tools/design_entry.py`: a new entry takes the next number free
  here and on every pushed branch (`tools/record_numbers.py`), and the "Decision records" check refuses a number two
  pull requests share (ADR-060, Later, 19 October 2026); the script's usage line says the same.
- `crates/sv-check/src/ai/logged.rs`: the kept line is labelled V16.3.4. Read before changing it: the line is kept so
  a person can check the one credit that rests on it, `FAILURE_LOGGED`'s V16.3.4 ("logs unexpected errors"), as the
  other kept lines name the requirement they are evidence for (C12.4.2, V16.3.1). V16.5.1 and V16.5.2 are the check
  that makes the failure, and V16.5.3 ("fails gracefully") was never this line's. The sample line in
  `crates/sv-cli/src/seen_tests.rs` that copied the old label says the same. The test in
  `crates/sv-check/src/ai/tests.rs` that held the old label now holds the new one, and more: the label names
  `FAILURE_LOGGED`'s requirement, V16.3.4, and no V16.5 id; with the old label put back it fails.
No check's behavior changed. `sv-frameworks`, `sv-check`, and `sv-cli` pass on a Mac, but for the py7zr test (Python's
`py7zr` is not on that Mac) and the two interrupt tests, which there cannot mount a folder outside the home folder into
Colima; CI runs all three.
