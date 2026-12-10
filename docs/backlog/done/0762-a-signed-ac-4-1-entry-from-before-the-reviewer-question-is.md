# A signed AC.4.1 entry from before the reviewer question is never asked about again, though the report says sv review asks

**Status:** done, 10 December 2026

Found by the tenth weekly review of the decision records (0761, 30 November 2026), reading ADR-133 against `main`.
Read in the code, not run.

ADR-133 says an AC.4.1 entry with no answer to "who reviewed it" (every entry made before the question existed) "is
treated as the person who asked, and `sv review` asks again". The first half is so. But `ask_reviewer`
(`crates/sv-cli/src/review.rs`) returns without asking when the entry is already recorded with the owner's signature.
So an owner who signed an AC.4.1 entry before the question existed is never asked, AC.4.1 stays not verified, and the
report's gap says "who reviewed it is not recorded (`sv review` asks)" (`crates/sv-cli/src/assemble.rs`), which for
them it does not. The review wrote the fact on ADR-133 and changed no code.

**To do.**
- Decide which is meant: ask once more for a signed entry that has no reviewer (the record's first sentence), or keep
  the code and change the gap's words to say how to answer (the record's second sentence). The first asks the owner
  to sign again, since the seal covers the field once it is there.
- Hold it with a test that starts from a signed entry with no reviewer; every case in
  `crates/sv-cli/src/review/separate_review_tests.rs` starts from an unsealed one. Break it and watch it go red.
- A dated entry on ADR-133 with the choice.

**Done, 10 December 2026.** The owner chose to ask once more. `ask_reviewer` passes over a signed AC.4.1 entry only
when it holds an answer; one signed before the question existed is asked about, the answer written, and the entry
listed to record again, with a line saying why. ADR-133, Later, 10 December 2026. Held by
`an_entry_recorded_before_the_question_is_asked_once_more_and_recorded_again` in
`crates/sv-cli/src/review/separate_review_tests.rs`, which starts from a signed entry with no reviewer (sealed in the
test with the signing key the first run made): with the old early return put back, it fails at the question, and the
other 91 review tests pass.
