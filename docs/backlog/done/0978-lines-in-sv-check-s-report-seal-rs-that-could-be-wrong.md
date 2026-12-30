# Lines in sv-check's report_seal.rs that could be wrong without a test going red

**Status:** done, 30 December 2026

**Found,** by the weekly run of changed lines (ADR-170), started by hand on 28 December 2026 once it took in the
seals and the small shared pieces (backlog 0970): https://github.com/abbyshade111/StackVet/actions/runs/52213880161. The list is in the run's uploaded file, `mutants`.

**What a line here means.** `cargo mutants` made the one change named, the tests it was given still passed, and so
that line could be wrong without anything going red. It is evidence that a test is missing, not that the code is
wrong. Some changes make no difference to what the code does; say so for those, and leave them.

**Tested by:** `sv-check`'s own tests. A line that only a test in `sv-cli` holds is listed too (ADR-170); the remedy
is a test beside the function.

**The 26 lines, in `crates/sv-check/src/report_seal.rs`:**

    crates/sv-check/src/report_seal.rs:23:31: replace * with +
    crates/sv-check/src/report_seal.rs:23:38: replace * with +
    crates/sv-check/src/report_seal.rs:23:38: replace * with /
    crates/sv-check/src/report_seal.rs:96:68: replace && with || in newer_sealed
    crates/sv-check/src/report_seal.rs:164:23: replace > with == in digests_keeping_report
    crates/sv-check/src/report_seal.rs:164:23: replace > with >= in digests_keeping_report
    crates/sv-check/src/report_seal.rs:172:18: replace == with != in digests_keeping_report
    crates/sv-check/src/report_seal.rs:181:5: replace key_folder -> Result<PathBuf, String> with Ok(Default::default())
    crates/sv-check/src/report_seal.rs:226:24: replace || with && in check
    crates/sv-check/src/report_seal.rs:226:38: replace > with == in check
    crates/sv-check/src/report_seal.rs:226:38: replace > with >= in check
    crates/sv-check/src/report_seal.rs:288:9: replace <impl std::fmt::Display for NotWritten>::fmt -> std::fmt::Result with Ok(Default::default())
    crates/sv-check/src/report_seal.rs:298:5: replace write_without_following -> Result<(), NotWritten> with Ok(())
    crates/sv-check/src/report_seal.rs:357:5: replace is_staging -> bool with false
    crates/sv-check/src/report_seal.rs:357:5: replace is_staging -> bool with true
    crates/sv-check/src/report_seal.rs:360:34: replace && with || in is_staging
    crates/sv-check/src/report_seal.rs:360:37: delete ! in is_staging
    crates/sv-check/src/report_seal.rs:360:53: replace && with || in is_staging
    crates/sv-check/src/report_seal.rs:369:5: replace folder_for_report -> Result<(), String> with Ok(())
    crates/sv-check/src/report_seal.rs:371:19: replace match guard e.kind() == std::io::ErrorKind::NotFound with false in folder_for_report
    crates/sv-check/src/report_seal.rs:371:19: replace match guard e.kind() == std::io::ErrorKind::NotFound with true in folder_for_report
    crates/sv-check/src/report_seal.rs:371:28: replace == with != in folder_for_report
    crates/sv-check/src/report_seal.rs:384:8: delete ! in folder_for_report
    crates/sv-check/src/report_seal.rs:397:19: delete ! in folder_for_report
    crates/sv-check/src/report_seal.rs:411:5: replace remove_earlier -> Result<(), String> with Ok(())
    crates/sv-check/src/report_seal.rs:412:55: delete ! in remove_earlier

**Read these first.** `write_without_following`, `folder_for_report`, and `remove_earlier` can each be changed to do
nothing and answer that all went well, and `sv-check`'s tests pass: the first is how a report file is written
without following a link somebody planted, and the second is what refuses a folder that is not `sv`'s to write in.
Line 226, in `check`, and line 96, in `newer_sealed`, are where an older report is told from the newest one sealed.
These may well be held by tests in `sv-cli` that write a report; find out, and bring a test beside the function
where they are.

**What to do.** For each line, break it by hand as the list says, and either write the test that goes red (in a
sibling test file, not at the end of a module's `mod tests`) or say why the change makes no difference. Then run the
part again by hand (`cargo mutants` 27.1.0 with the workflow's own arguments for the part) and say what it leaves.

**Built,** 30 December 2026. `crates/sv-check/src/report_seal_lines_tests.rs` holds nineteen tests. Each of the 26 changes was made by hand, and each turned red the test written for it. None was a change that makes no difference, and the code was right in every case: nothing in `report_seal.rs` changed but the lines that name the test file.

**What was found out.** The three guards that could do nothing were held already, by the tests of the tools that use them, though by none in `sv-check`: `write_without_following` by `sv-cli`'s, and `folder_for_report` and `remove_earlier` by `cv-cli`'s and `av-cli`'s. Each now has tests beside it, with a planted link among them. A `check` that never compares the seal, which the tool could not try, is caught by one test that was there before, in `report_seal_earlier_tests.rs`.

**Not done here:** `cargo mutants` itself was not run again, as it is not installed on this Mac. The next weekly run is the check on the list: it should name none of these lines.
