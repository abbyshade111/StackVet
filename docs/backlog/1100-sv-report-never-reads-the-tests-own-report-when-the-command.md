# sv report never reads the tests' own report when the command ends well

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found** while building backlog 1097, by reading `crates/sv-cli/src/assemble.rs` and `sv_check::suite::credit`; not tried on an app. ADR-050 left it undone on 7 October 2026 ("reading the test report even when the suite passes, so only cases the report names as passed count"), and no item was filed.

When the app's test command ends with 0, `sv report --run` credits every requirement that a test in the code names, as tested by the app's own tests. It does not open the report the tests wrote, even when there is one. So a test that was skipped, a test file the command never ran, and a command that runs nothing all credit the same as tests that ran.

**To do:** when the command ends with 0 and its report can be read, credit only the tests the report names as passed, as is done when it ends with a failure. When the report names no test that passed, credit nothing and say why (`Unreadable::names_none` and `TestResult::report_empty` tell it since backlog 1097). When there is no report, say beside the credit that `sv` does not know which tests ran.

**Mind:** this takes credit away from reports that have it today, and a test whose name in the report is written another way than in the code would lose it too. Count both on the apps in the evaluation before settling it, and record it on ADR-050. Whether a credit with no report at all should stay is the owner's to say.

**The owner's answer, 1 January 2027,** to whether tests should still count when they leave no report to check against: "Count, with a note".
