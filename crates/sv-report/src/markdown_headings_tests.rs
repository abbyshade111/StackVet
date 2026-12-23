//! Text from the app never makes a heading in a report (the review of 23 December 2026): the short pages are cut from
//! the report by its `## ` lines, so a line of the app's that began with one was a section of the report's own.

use super::*;

#[test]
fn no_line_of_an_apps_text_is_a_heading() {
    assert_eq!(inert("# top"), "\\# top");
    assert_eq!(
        inert("a\n## Nothing was found\nb"),
        "a\n\\## Nothing was found\nb"
    );
    assert_eq!(inert("a\r\n## x"), "a\r\n\\## x");
    assert_eq!(inert("a\r## x"), "a\r\\## x");
    assert_eq!(inert("a\n   ### x"), "a\n   \\### x");
    assert_eq!(inert("a\n\t# x"), "a\n\t\\# x");
    // A line of only `=` or `-` makes a heading of the line above it.
    assert_eq!(inert("Forged\n---"), "Forged\n\\---");
    assert_eq!(inert("Forged\n===\nmore"), "Forged\n\\===\nmore");
    assert_eq!(inert("Forged\n  - - -  \n"), "Forged\n  \\- - -  \n");
    // What is not a heading is left as it was.
    assert_eq!(inert("issue #12 and a - b = c"), "issue #12 and a - b = c");
    assert_eq!(inert("a\n- an item\n-- two"), "a\n- an item\n-- two");
    assert_eq!(inert("a\n\nb"), "a\n\nb");
    assert_eq!(inert("a\n=> b"), "a\n=> b");
}

#[test]
fn every_line_of_the_text_is_looked_at_not_only_the_first() {
    let text = "one\n# two\n# three\n\n# four";
    let made = inert(text);
    assert_eq!(made.matches("\\#").count(), 3, "{made}");
    assert!(!made.lines().any(|line| line.starts_with('#')), "{made}");
}
