# Nothing checks that no two design questions or by-hand checks share a title

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 26 December 2026, by a reader surveying for backlog 0935.

**What is not checked.** A design question's finding and a by-hand check's finding are told apart, for a review
verdict, by their titles, which come from `data/design-questions.json` (65 questions) and `data/human-checks.json`
(72 checks). No two share a title today. Nothing fails if someone adds one that does, and then one `sv review`
verdict would set both findings aside (ADR-168 says why that matters).

**What to do.** A test that reads both files through `sv_frameworks::data` and fails, naming the pair, when two
entries of one file share a title.

**What must not change.** The titles themselves: a verdict already given is matched by them.
