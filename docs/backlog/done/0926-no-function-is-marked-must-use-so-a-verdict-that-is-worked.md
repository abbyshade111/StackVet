# No function is marked must_use, so a verdict that is worked out and then dropped compiles without a word

**Status:** done, 2026-12-25

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`. Filed at the owner's word. A small item.

**What happens.** Rust warns when a `Result` is ignored, because the type is marked `#[must_use]`. A program's own
types and functions can carry the same mark, and none here does: the word appears nowhere in `crates/`. Many
functions return a verdict as a type of StackVet's own rather than as a `Result`: how a claim stands
(`Standing`, in `crates/av-record/src/claims.rs` and three more files), a group's `Verdict`
(`crates/av-record/src/groups.rs`), a rule's `Outcome` (`crates/cv-rules/src/outcome.rs`), and a requirement's
`Status` (`crates/sv-report/src/lib.rs`). A call that works one of these out and does nothing with it compiles
without a warning. CI fails on any warning, so a mark would make such a call fail the checks.

**Why it matters.** A verdict worked out and dropped is a check that ran and counted for nothing: the kind of
fault that makes a report say less than was found, quietly. None is known today; this is a guard, not a repair.

**What to do.**

1. **Mark the verdict types themselves,** not each function: the mark on a type covers every function that
   returns it. Start with the four kinds named above, and add any other type that stands for "what was found".
   **Part status:** done, 2026-12-25
2. **Fix or explain what the compiler then reports.** Each warning is either a dropped verdict (a fault, with a
   test) or a call made for its side effect, which is written `let _ = ...` with a word on why.
   **Part status:** done, 2026-12-25
3. **Look once at what Clippy's `must_use_candidate` lists,** for functions that only compute and return. Take
   the ones worth it; do not turn the lint on for good, since it names a great many.
   **Part status:** done, 2026-12-25

**Not known:** how many warnings the marks would raise. That is the first thing the build of this item finds out.

**Built,** 25 December 2026.

- **Nineteen types are marked,** each with a sentence the compiler prints. The four kinds named above: `Standing`
  (four of them, in `av-record`), `Verdict` (`crates/av-record/src/groups.rs`), `Outcome`
  (`crates/cv-rules/src/outcome.rs`), and `Status` (`crates/sv-report/src/lib.rs`). And the others that stand for
  what was found: `Held` (`av-record`), `Standing` (`cv-live`), `Status` (`cv-cli`'s outside tools), `Checked`
  (`cv-rules`), the two `Outcome` types and `ConfigReport` and `SuiteOutcome` in `sv-check`, `Finding` and
  `Verified` in `sv-core`, and `RunStatus` and `ThreatStatus` in `sv-report`.
- **What the compiler reported: four places, none a fault.** One in program code
  (`crates/cv-cli/src/tools.rs`, removing a finding just folded into another), and three in `sv-check`'s tests,
  which make a credit or a finding only for the line it writes to a log. Each is now written `let _ = ...` with
  why. So no verdict was being dropped.
- **A test holds the marks:** `every_type_that_stands_for_what_was_found_is_marked_must_use` in
  `crates/sv-frameworks/src/must_use_tests.rs` names each of the nineteen.
- **Clippy's `must_use_candidate`, looked at once:** it names 988 functions. None was taken, and the lint is not on:
  the marks on the types cover the functions that return a verdict.
- **Broken on purpose:** a rule's outcome worked out and dropped in `cv-rules` (the lints failed, naming it), and the
  mark taken off that type (the test failed).
- **Left unmarked, on purpose:** the two types in `crates/sv-check/src/prompts.rs` named `Status` and `Verdict`,
  which are read from a data file and say how a prompt did in trials, not what a check found.
