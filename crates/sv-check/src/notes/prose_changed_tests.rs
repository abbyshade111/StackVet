//! An answer's words changed before it is signed (backlog 0992): only its own lines change, and a line made to look like
//! a heading, or like who wrote the section, is refused.

use super::*;

const NOTES: &str = "# Security notes\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\nWritten by: owner\n\n\
                     Five faild sign-ins lock the account.\n\nIt opens again after an hour.\n\n\
                     ## V6.1.2 — Words\n\nWritten by: owner\n\nFive faild sign-ins lock the account.\n";

fn changed(lines: &[&str]) -> Option<String> {
    let catalog = Catalog::load(&sv_frameworks::data::file("security-notes.json")).unwrap();
    let lines: Vec<String> = lines.iter().map(|l| (*l).to_owned()).collect();
    with_prose_in(&catalog, NOTES, "V6.1.1", &lines)
}

#[test]
fn only_the_lines_of_that_answer_change() {
    let after = changed(&[
        "Five failed sign-ins lock the account.",
        "It opens again after an hour.",
    ])
    .unwrap();
    assert_eq!(after, NOTES.replacen("faild", "failed", 1));
    let shorter = changed(&["Five failed sign-ins lock the account for an hour.", ""]).unwrap();
    assert!(!shorter.contains("It opens again"), "{shorter}");
}

#[test]
fn a_line_that_would_be_read_as_something_else_is_refused() {
    for line in [
        "## V6.1.2 — Words",
        "# Mine",
        "Written by: AI coding tool",
        "Two\nlines, ## V1",
    ] {
        let got = changed(&[line, "It opens again after an hour."]);
        assert!(got.is_none() || line.contains('\n'), "{line:?}: {got:?}");
    }
    assert!(changed(&["One line for two."]).is_none());
}
