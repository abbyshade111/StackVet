//! Backlog 0876: a CLAUDE.md that is there and cannot be read is said, and is not taken as no CLAUDE.md. Until
//! 25 December 2026 nothing was said of it, and a project with a CLAUDE.local.md beside it was told it had no
//! CLAUDE.md.

use super::*;
use crate::test_support::scratch;

#[test]
fn a_claude_md_that_cannot_be_read_is_said_and_is_not_written_into() {
    let dir = scratch("");
    std::fs::write(dir.join("CLAUDE.local.md"), "My own notes.\n").unwrap();
    // The setup: one that can be read is planned for the import, and nothing is said of it.
    std::fs::write(dir.join("CLAUDE.md"), "# Notes\n").unwrap();
    let readable = plan(&dir);
    assert!(
        matches!(readable.claude, Some(Claude::Import { .. })),
        "{readable:?}"
    );
    assert!(readable.notes.is_empty(), "{:?}", readable.notes);

    std::fs::write(dir.join("CLAUDE.md"), [0xff, 0xfe, b'#', 0, b' ', 0]).unwrap();
    let plan = plan(&dir);
    assert_eq!(plan.claude, None);
    let [note] = plan.notes.as_slice() else {
        panic!("one note: {:?}", plan.notes);
    };
    assert!(
        note.contains("CLAUDE.md is here and `sv` could not read it (the file is not UTF-8 text)")
            && note.contains("@AGENTS.md"),
        "{note}"
    );
    assert!(!note.contains("no CLAUDE.md"), "{note}");
}

#[test]
fn with_no_claude_md_the_note_about_claude_local_md_is_as_it_was() {
    let dir = scratch("");
    std::fs::write(dir.join("CLAUDE.local.md"), "My own notes.\n").unwrap();
    let plan = plan(&dir);
    assert_eq!(plan.claude, None);
    assert!(
        plan.notes.iter().any(|n| n.contains("no CLAUDE.md")),
        "{:?}",
        plan.notes
    );
}
