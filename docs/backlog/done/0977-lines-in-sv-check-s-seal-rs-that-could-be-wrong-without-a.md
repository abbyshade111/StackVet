# Lines in sv-check's seal.rs that could be wrong without a test going red

**Status:** done, 30 December 2026

**Found,** by the weekly run of changed lines (ADR-170), started by hand on 28 December 2026 once it took in the
seals and the small shared pieces (backlog 0970): https://github.com/abbyshade111/StackVet/actions/runs/52213880161. The list is in the run's uploaded file, `mutants`.

**What a line here means.** `cargo mutants` made the one change named, the tests it was given still passed, and so
that line could be wrong without anything going red. It is evidence that a test is missing, not that the code is
wrong. Some changes make no difference to what the code does; say so for those, and leave them.

**Tested by:** `sv-check`'s own tests. A line that only a test in `sv-cli` holds is listed too (ADR-170); the remedy
is a test beside the function.

**The 29 lines, in `crates/sv-check/src/seal.rs`:**

    crates/sv-check/src/seal.rs:72:9: replace <impl std::fmt::Debug for Key>::fmt -> std::fmt::Result with Ok(Default::default())
    crates/sv-check/src/seal.rs:135:23: replace match guard e.kind() == std::io::ErrorKind::NotFound with true in Key::load_named
    crates/sv-check/src/seal.rs:216:25: replace match guard why.is_empty() with true in Key::load_or_make_named
    crates/sv-check/src/seal.rs:269:66: replace | with ^ in Key::report_seal_holds
    crates/sv-check/src/seal.rs:339:9: replace <impl std::fmt::Debug for AppKey>::fmt -> std::fmt::Result with Ok(Default::default())
    crates/sv-check/src/seal.rs:518:13: delete field app from struct Checker expression in Checker::trusting
    crates/sv-check/src/seal.rs:583:74: replace | with ^ in Checker::recorded
    crates/sv-check/src/seal.rs:690:23: replace || with && in parse
    crates/sv-check/src/seal.rs:690:46: replace || with && in parse
    crates/sv-check/src/seal.rs:717:21: replace || with && in parse_review
    crates/sv-check/src/seal.rs:762:38: replace || with && in unhex
    crates/sv-check/src/seal.rs:789:5: replace left_out_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:789:5: replace left_out_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:789:5: replace left_out_fields -> Vec<String> with vec![]
    crates/sv-check/src/seal.rs:821:5: replace manifest_confirmation_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:821:5: replace manifest_confirmation_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:821:5: replace manifest_confirmation_fields -> Vec<String> with vec![]
    crates/sv-check/src/seal.rs:849:5: replace checklist_done_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:849:5: replace checklist_done_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:849:5: replace checklist_done_fields -> Vec<String> with vec![]
    crates/sv-check/src/seal.rs:906:5: replace capabilities_review_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:906:5: replace capabilities_review_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:906:5: replace capabilities_review_fields -> Vec<String> with vec![]
    crates/sv-check/src/seal.rs:923:5: replace policy_review_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:923:5: replace policy_review_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:923:5: replace policy_review_fields -> Vec<String> with vec![]
    crates/sv-check/src/seal.rs:939:5: replace account_changes_review_fields -> Vec<String> with vec!["xyzzy".into()]
    crates/sv-check/src/seal.rs:939:5: replace account_changes_review_fields -> Vec<String> with vec![String::new()]
    crates/sv-check/src/seal.rs:939:5: replace account_changes_review_fields -> Vec<String> with vec![]

**Read these two first.** Lines 269 and 583 are where a seal is compared with the one worked out again, byte by
byte: each pair's difference is folded into one number with `|`, and the seal holds when that number is 0. With `^`
in place of `|`, two differences can cancel, so a seal that is wrong in two places by the same amount would be taken
as holding, and no test notices. `report_seal_holds` made to answer yes always was caught. The same change to
`Checker::check` and `Checker::recorded`, and to `check` in `report_seal.rs`, does not compile (the tool has no
value to return for them), so the run says nothing about those either way: an always-yes there was not tried. A test
wants a seal altered in two bytes by the same bits, for both comparisons.

**The rest, by kind:** eighteen are six `..._fields` functions made to return nothing or a fixed word (lines 789 to
939): what is sealed for an entry left out, a confirmed manifest, a finished checklist, and three reviews. If the
fields are not what is sealed, a changed entry keeps its seal. Four are in reading a seal's text (`parse`,
`parse_review`, `unhex`). Two are `Debug` for a key, which matter only if they print it: check that they do not.

**What to do.** For each line, break it by hand as the list says, and either write the test that goes red (in a
sibling test file, not at the end of a module's `mod tests`) or say why the change makes no difference. Then run the
part again by hand (`cargo mutants` 27.1.0 with the workflow's own arguments for the part) and say what it leaves.

**Built,** 30 December 2026. `crates/sv-check/src/seal_lines_tests.rs` holds sixteen tests. Each of the 29 changes was made by hand, and each turned red the test written for it. None of them was a change that makes no difference, and the code was right in every case: nothing in `seal.rs` changed but the line that names the test file. A key printed for debugging shows its id and not the key.

An always-yes in `Checker::check` and in `Checker::recorded`, which the tool could not try, was tried by hand for any entry that has a seal: tests that were there before catch both. The one in `report_seal.rs` is left to 0978.

**Not done here:** `cargo mutants` itself was not run again, as it is not installed on this Mac. The next weekly run is the check on the list: it should name none of these lines.
