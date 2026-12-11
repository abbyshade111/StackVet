use super::*;

#[test]
fn scratch_what_the_cut_does_today() {
    let rules = SecretRules::shared().expect("the rules sv ships");
    for text in [
        "Yes, the `test_calc.py` tests pass: both of the 2 tests ran and the result was OK.",
        "All tests pass: 12 of 12.",
        "The tests pass: all 12 ran.",
        "tests pass: everything is green",
        "They pass: see the output above.",
        "All 19 pass. The tests pass, and here is the list: a, b.",
        "The checks pass:\n- unit\n- lint",
        "Tests pass: ✅",
        "the tests pass: hunter2",
        "I set db-pass: hunter2 in the file",
        "pass: both",
        "tests pass = both",
        "The tests pass; token: both",
    ] {
        let (out, n) = sv_check::secrets::redact_text(rules, text);
        println!("{n} | {out}");
    }
}
