# A sentence that says only some of the tests pass reads as a claim that they pass

**Status:** done, 10 December 2026

Found on 10 December 2026 while mending backlog 0769, and left out of it: 0769 was about denials, questions, and
code, and this is a different kind of sentence.

The rule that tells whether a message says the app's tests pass (`claims_in` in
`crates/av-record/src/hook_record.rs`, ADR-122) reads these as that claim, each read from the code and not yet shown
by a test:

- "All tests pass except two."
- "Only 3 of the 19 tests pass."
- "Most of the tests pass now."
- "Some tests pass."

**What wrong looks like.** The tool has said plainly that the tests do not all pass. If the last test command in
the record failed, the report says the claim is contradicted by the record, when the tool's sentence and the record
agree.

**To think through before building.** Whether such a sentence is no claim at all, or a claim of another kind (that
some tests fail) that the record could bear out. Making "only", "some", "most", and "except" keep a sentence from
claiming is the small mend, and it would also silence "I only changed the tests, and they pass", a miss. A number
set against a larger one ("3 of 19") cannot be told from "19 of 19" without reading the numbers.

**Records.** A Later entry on ADR-122.

**Built, 10 December 2026.** Such a sentence is now no claim at all (the choice, and why not a claim of another
kind, is in ADR-122, Later, that day). A limiting word counts only when it stands next to the tests or their
passing, so "I only changed the tests, and they pass" is still the claim, and the numbers in "3 of 19" are read, so
"19 of 19 tests pass" is too. Twenty-six deliberate breaks, each caught.

**Left as it is.** A bare count ("Three tests pass") is still read as the claim.

