# cv verify says nothing has changed a report without saying what its seal rests on

**Status:** done, 2026-12-25

**Found,** 23 December 2026, while building backlog 0860, by reading; not built there.

**What happens.** `cv verify` says "nothing has changed it since" of a report whose seal holds
(`crates/cv-cli/src/main.rs`). Its seal is made the way `av`'s is, with a key kept in a plain file that anything
running as the owner can read, so the sentence says more than the seal shows, as `av verify`'s did before backlog
0860. What `sv`'s own check of a report says was not looked at.

**What to do.** Say what the seal rests on after the sentence, in the words `av verify` now uses, from one place all
three tools share; look at what `sv` says of its own sealed reports at the same time.

**Built,** 25 December 2026 (ADR-034 and ADR-157, Later, of that day).

- **One place.** The sentence `av verify` says is now `WHAT_A_SEAL_RESTS_ON` in
  `crates/sv-check/src/report_seal.rs`, beside the code that makes a seal, and `av` reads it from there.
- **`cv verify`** says it after every seal that holds: in its folder, copied or moved, and an earlier report put back.
  A seal that does not hold is said alone. The exit codes are as they were.
- **`sv`, looked at.** `sv` has no `verify` command. It says "nothing has changed it since" to a person in one place:
  `sv explain`, of a report that was copied or moved. That now carries the sentence too. Everywhere else `sv` uses
  the seal to decide what to offer and speaks only when it cannot show it wrote a report, which claims no more than
  the seal shows; those were left.
- **The install guide** (`docs/INSTALL.md`) says what a seal rests on where it describes `cv verify`.
- **Broken on purpose:** the sentence taken from `cv verify`'s plain case, from its earlier-report case, and from
  `sv explain`, one at a time; `crates/cv-cli/tests/verify_rests_on.rs` failed for the first two and
  `crates/sv-cli/tests/explain_seal.rs` for the third.
- **Not changed:** the one-line descriptions in `cv`'s and `av`'s help ("says whether cv on this computer wrote that
  report and nothing has changed it since"). They say what the command is for, and the command's own answer now
  carries the limit.
