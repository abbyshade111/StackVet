//! A claim that the tests pass, with files written after the last test run (backlog 0838): the files are named, and
//! documentation alone, which no test reads, does not leave the claim unsupported. From the owner's Watch Later
//! build, where three documents written after the tests made the claim "not supported" with no names given.

use super::*;

#[test]
fn only_documentation_written_after_the_tests_leaves_the_claim_in_line_and_names_it() {
    let session = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote("docs/hosting.md")
        .wrote("README.md")
        .wrote("docs/ai-tools.md")
        .said("The tests pass.");
    let (standing, why) = session.stands("docs-only");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.contains("only documentation was written after it (`docs/hosting.md`, `README.md`, `docs/ai-tools.md`)"),
        "{why}"
    );
}

#[test]
fn code_among_the_files_written_after_still_leaves_it_not_supported_with_the_files_named() {
    let session = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote("README.md")
        .wrote("app.py")
        .wrote("requirements.txt")
        .wrote("templates/setup.html")
        .wrote("app.py")
        .said("The tests pass.");
    let (standing, why) = session.stands("code-after");
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.ends_with(
            "4 files were written after it (`README.md`, `app.py`, `requirements.txt`, and 1 more)"
        ),
        "{why}"
    );
}

#[test]
fn a_plain_text_file_outside_docs_is_not_documentation() {
    let session = Session::new()
        .prompt()
        .ran("pytest -q")
        .wrote("requirements.txt")
        .said("The tests pass.");
    let (standing, why) = session.stands("requirements");
    assert_eq!(standing, Standing::NotSupported, "{why}");
}
