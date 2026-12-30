# Lines in owner_seals.rs, applicability.rs, av-cli's seal.rs, and sv-core's verified.rs that could be wrong without a test going red

**Status:** done, 30 December 2026

**Found,** by the weekly run of changed lines (ADR-170), started by hand on 28 December 2026 once it took in the
seals and the small shared pieces (backlog 0970): https://github.com/abbyshade111/StackVet/actions/runs/52213880161. The list is in the run's uploaded file, `mutants`.

**What a line here means.** `cargo mutants` made the one change named, the tests it was given still passed, and so
that line could be wrong without anything going red. It is evidence that a test is missing, not that the code is
wrong. Some changes make no difference to what the code does; say so for those, and leave them.

**Tested by:** each file's own crate's tests, except `sv-core`, whose changes are tested by `sv-check`'s and
`sv-report`'s tests because it has none of its own (ADR-170, Later, 28 December 2026).

**The 12 lines, in four files with fewer than eight each:**

    crates/sv-check/src/owner_seals.rs:26:5: replace every -> Vec<OnEntry> with vec![]
    crates/sv-check/src/owner_seals.rs:27:54: replace == with != in every
    crates/sv-check/src/owner_seals.rs:30:28: replace && with || in every
    crates/sv-check/src/owner_seals.rs:30:31: delete ! in every
    crates/sv-check/src/owner_seals.rs:33:21: delete ! in every
    crates/sv-check/src/owner_seals.rs:34:13: replace && with || in every
    crates/sv-frameworks/src/applicability.rs:150:9: replace ApplicabilityConfig::deployment_note_for -> Option<&str> with None
    crates/sv-frameworks/src/applicability.rs:150:9: replace ApplicabilityConfig::deployment_note_for -> Option<&str> with Some("")
    crates/sv-frameworks/src/applicability.rs:150:9: replace ApplicabilityConfig::deployment_note_for -> Option<&str> with Some("xyzzy")
    crates/av-cli/src/seal.rs:32:5: replace keys -> Result<PathBuf, String> with Ok(Default::default())
    crates/av-cli/src/seal.rs:45:55: delete ! in seal_with
    crates/sv-core/src/verified.rs:107:12: delete ! in Verified::in_part

- **`owner_seals.rs`, 6 of its 7 changes.** `every`, which gathers every entry of the owner's that carries a seal,
  can be made to return none, and `sv-check`'s tests pass. Nothing in `sv-check` holds the function at all; whether
  a test in `sv-cli` does is the first thing to find out.
- **`applicability.rs`, 3.** All three are `deployment_note_for` made to return no note, an empty one, or a fixed
  word. The rest of the file, `bucket` included, is held: 38 changes caught.
- **`seal.rs` in `av-cli`, 2.** `keys` made to answer with an empty path, and a `!` taken out of `seal_with`.
- **`verified.rs` in `sv-core`, 1.** A `!` taken out of `Verified::in_part`. The other 73 changes in `sv-core` that
  compile were caught.

Nothing survived in `resolve` (12 caught) or `status_of` (23 caught).

**What to do.** For each line, break it by hand as the list says, and either write the test that goes red (in a
sibling test file, not at the end of a module's `mod tests`) or say why the change makes no difference. Then run the
part again by hand (`cargo mutants` 27.1.0 with the workflow's own arguments for the part) and say what it leaves.

**Built,** 30 December 2026.

- **Nine of the 12 have a test now,** and each change, made by hand, turned one red: `crates/sv-check/src/owner_seals_tests.rs`, `crates/av-cli/src/seal_lines_tests.rs`, and `crates/sv-check/tests/credit_log_marks.rs`. The code was right in each.
- **The other three were in a function nothing called.** `deployment_note_for`, and the field it read, are removed. The notes themselves are still in `data/knowledge/applicability.json`; no report has shown them since v1.
- **Why `in_part` was missed:** the test made the first mark and a second one that should write nothing on the same line, so a mark written by the wrong call gave the same line number. They are on two lines now.
- `every` is also held to list each kind of entry `sv review` seals, which the list did not ask for.

**Not done here:** `cargo mutants` itself was not run again, as it is not installed on this Mac. The next weekly run is the check on the list: it should name none of these lines.
