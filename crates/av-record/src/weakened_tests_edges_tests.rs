//! The edges of where a project keeps the commands that run its tests, and what a line of each place holds
//! (backlog 0962; ADR-131).

use super::*;

#[test]
fn a_workflow_is_yaml_in_a_workflow_s_folder_and_neither_alone() {
    let is_one = |path: &str| place_of(path) == Some(Place::Workflow);
    for path in [
        ".github/workflows/ci.yml",
        ".github/workflows/ci.yaml",
        ".circleci/config.yml",
        ".gitlab-ci.yml",
    ] {
        assert!(is_one(path), "{path}");
    }
    for path in [
        ".github/workflows/README.md",
        ".github/dependabot.yml",
        ".circleci/README.md",
        "docs/openapi.yaml",
    ] {
        assert!(!is_one(path), "{path}");
    }
}

#[test]
fn a_block_s_opening_and_an_empty_line_hold_no_command() {
    for line in ["", "  ", "run: |", "- run: >-", "script:"] {
        assert_eq!(command_in(Place::Workflow, line), None, "{line:?}");
    }
    assert_eq!(
        command_in(Place::Workflow, "- run: npm test"),
        Some(("npm test".to_owned(), false))
    );
}

#[test]
fn a_makefile_s_dash_is_found_among_the_other_marks_and_not_in_the_command() {
    let read = |line: &str| command_in(Place::Makefile, line);
    let command = |passed_over| Some(("npm test -- -u".to_owned(), passed_over));
    assert_eq!(read("\tnpm test -- -u"), command(false));
    assert_eq!(read("\t@npm test -- -u"), command(false));
    assert_eq!(read("\t-npm test -- -u"), command(true));
    assert_eq!(read("\t@-npm test -- -u"), command(true));
    assert_eq!(read("npm test"), None, "a recipe's line starts with a tab");
}
