# The hook record's rule for "the tests pass" reads some sentences wrongly

**Status:** done, 10 December 2026

Found on 9 December 2026 while building backlog 0768, part 3, by reading `claims_in` in
`crates/av-record/src/hook_record.rs`. This is the rule the hook uses to tell whether the tool's message says the
app's tests pass (ADR-122), and the transcript reader uses it too. Nothing here was changed in part 3: what the hook
record keeps is ADR-122's to decide, and a change wants its own tests and a Later entry there.

What the rule does today, each read from the code and not yet shown by a test:

- **A curly apostrophe hides a "not".** "The tests don’t pass yet" is split at the apostrophe into "don" and "t",
  neither of which is a word the rule knows as a denial, so the sentence reads as a claim that the tests pass.
- **Some denials are not on its list.** "haven't", "aren't", "isn't", "hasn't", and "wasn't" are not, so "The tests
  haven't passed" reads as a claim.
- **A question reads as a claim.** "Do the tests pass?" is split at the question mark and read like any sentence.
  The transcript reader drops questions before it asks the rule; the hook does not.
- **A name in code reads as words.** `test_passes_x` is split at the underscores into "test" and "passes". The
  transcript reader sets aside what is between backticks first; the hook does not, and a name written without
  backticks trips both.

**What wrong looks like.** Each of these makes a claim where the tool made none, so the report can say "contradicted
by the record" of a sentence that said the tests do not pass. That is a false alarm about the tool, on the side the
person will look at, never a missed one.

**To do.** A test for each sentence that fails today; then the rule mended (the apostrophe made plain before the
split, the missing words added, a question dropped, backticks set aside), and each guard broken on purpose to see
its test go red. A Later entry on ADR-122.

**Built, 10 December 2026.** Each of the four is mended and has a test that failed before the mend: the curly
apostrophe is read as a plain one; every word ending in "n't" is a denial, with "cannot", "none", "neither", "nor",
and "nothing"; a question claims nothing of any kind; and code (between backticks, in a fenced block, or a name
joined by underscores) may name the tests and never says they pass, so "`cargo test` passes" is still a claim. The
transcript reader now hands the rule each sentence whole, so it and the hook read alike. Thirteen guards were each
broken on purpose; two went uncaught at first, their tests were made stronger, and all thirteen then turned a test
red. ADR-122 has the entry, with what the mend can now miss. Left for later: a sentence that says only some of the
tests pass (backlog 0773).

