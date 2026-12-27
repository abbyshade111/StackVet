# Nothing checks that no two design questions or by-hand checks share a title

**Status:** done, 2026-12-27

**Found,** 26 December 2026, by a reader surveying for backlog 0935.

**What is not checked.** A design question's finding and a by-hand check's finding are told apart, for a review
verdict, by their titles, which come from `data/design-questions.json` (65 questions) and `data/human-checks.json`
(72 checks). No two share a title today. Nothing fails if someone adds one that does, and then one `sv review`
verdict would set both findings aside (ADR-168 says why that matters).

**What to do.** A test that reads both files through `sv_frameworks::data` and fails, naming the pair, when two
entries of one file share a title.

**What must not change.** The titles themselves: a verdict already given is matched by them.

**Done, 27 December 2026.** `crates/sv-frameworks/tests/titles_apart.rs` reads both lists as `sv` reads its data
and fails, naming the pair, when two entries of one list share a title, with letter case and spacing set aside. A
second test plants a duplicate and holds that it is caught. No title changed. Titles are compared within each
list, as asked; a design question and a by-hand check with one title are not looked for.
