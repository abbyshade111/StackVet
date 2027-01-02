# 172 functions return their error as plain text, so the compiler cannot make a caller tell could not run from ran and found a problem

**Status:** partly done: all three parts are under way

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only. Filed at the owner's word.

**What happens.** 172 functions say what went wrong in a sentence of plain text (`Result<..., String>`). By crate:
`sv-check` 70, `sv-cli` 24, `sv-run` 15, `av-cli` 13, `cv-live` 13, `cv-cli` 11, and the rest under 6 each. The
files with the most are `crates/sv-cli/src/report_seal.rs` (10), `crates/sv-check/src/signed.rs`,
`crates/sv-check/src/report_seal.rs`, `crates/sv-check/src/seal.rs`, and `crates/sv-run/src/docker.rs` (8 each), and
`crates/cv-live/src/drift.rs` (7). Elsewhere the code uses `anyhow`, which also carries a sentence.

**Why it matters.** The first rule here is that something not assessed is never a pass and never a failure. With a
sentence for an error, the code that receives it cannot tell "this could not be run" from "this ran and found a
fault" except by reading the words, and nothing makes it do either. Where a caller must act on that difference,
the difference is kept only by care and by tests.

**What Rust offers.** An error can be an enum with one case per way of failing: could not run, ran and refused,
the file is not what it claims. A caller that takes it apart with `match` must say what it does for each case, and
the compiler stops the build when a new case is added and a caller has not answered it. No new dependency is
needed: an enum, with the words a person reads written once beside it.

**What to do.** Not all 172. Most of these sentences go straight to a person, and plain text is the right thing
for that.

1. **List the functions whose caller acts on what went wrong,** rather than only showing it: where a seal or a
   signature could not be checked against where it was checked and did not hold
   (`crates/sv-check/src/seal.rs`, `crates/sv-check/src/signed.rs`, both `report_seal.rs` files), where Docker was
   absent against where a container failed (`crates/sv-run/src/docker.rs`), and where `cv live` could not ask
   against where it asked and found drift (`crates/cv-live/src/drift.rs`). Say how many there are.
   **Part status:** claimed by cloud session funny-thompson, 2027-01-02
2. **Give each of those an error type,** a file at a time, and have the callers match on it.
   **Part status:** claimed by cloud session funny-thompson, 2027-01-02
3. **Look for any caller that reads an error's words to decide** (a `contains` on the text). Each one found is a
   fault of its own kind and gets an item.
   **Part status:** claimed by cloud session funny-thompson, 2027-01-02

**What must not change.** The words a person reads stay as they are, unless they were wrong. A test for each
changed function holds that "could not run" still reaches the report as not assessed.

**Not looked at:** which callers, if any, decide by an error's words today. The count is of function signatures
only.
