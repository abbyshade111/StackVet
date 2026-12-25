# No function is marked must_use, so a verdict that is worked out and then dropped compiles without a word

**Status:** claimed by cloud session funny-thompson, 2026-12-25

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
   **Part status:** open
2. **Fix or explain what the compiler then reports.** Each warning is either a dropped verdict (a fault, with a
   test) or a call made for its side effect, which is written `let _ = ...` with a word on why.
   **Part status:** open
3. **Look once at what Clippy's `must_use_candidate` lists,** for functions that only compute and return. Take
   the ones worth it; do not turn the lint on for good, since it names a great many.
   **Part status:** open

**Not known:** how many warnings the marks would raise. That is the first thing the build of this item finds out.
