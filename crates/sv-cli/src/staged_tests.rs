//! What `sv staged` says and how it ends, for each thing that can come of looking (backlog 1095).

use super::*;
use sv_check::staged::Found;

fn found() -> Found {
    Found {
        file: "app.py".to_owned(),
        line: Some(3),
        what: "a key: AKIA… (16 more characters)".to_owned(),
    }
}

#[test]
fn a_key_outranks_what_was_not_looked_at_and_both_are_said() {
    let (said, status) = say(&Ok(Staged {
        found: vec![found()],
        files: 1,
        held_before: 0,
        not_read: vec!["`a.png`: not text".to_owned()],
    }));
    assert_eq!(status, sv_core::exit::ATTENTION);
    assert!(said.contains("  app.py, line 3: a key"), "{said}");
    assert!(said.contains("--no-verify"), "{said}");
    assert!(
        said.contains("did not look for keys in:\n  `a.png`"),
        "{said}"
    );
}

#[test]
fn what_was_not_looked_at_is_never_said_to_hold_no_key() {
    let (said, status) = say(&Ok(Staged {
        not_read: vec!["`a.png`: not text".to_owned()],
        ..Staged::default()
    }));
    assert_eq!(status, sv_core::exit::NOT_ASSESSED);
    assert!(!said.contains("no key"), "{said}");
    let (said, status) = say(&Err("git could not say".to_owned()));
    assert_eq!(status, sv_core::exit::NOT_ASSESSED);
    assert!(
        said.contains("did not look") && !said.contains("no key"),
        "{said}"
    );
}

#[test]
fn a_commit_that_was_all_read_ends_with_nothing_to_say_but_how_much() {
    let (said, status) = say(&Ok(Staged {
        files: 2,
        held_before: 1,
        ..Staged::default()
    }));
    assert_eq!(status, sv_core::exit::CLEAN);
    assert!(said.contains("the 2 files it read"), "{said}");
    assert!(said.contains("in the last commit already"), "{said}");
    let (said, status) = say(&Ok(Staged::default()));
    assert_eq!(status, sv_core::exit::CLEAN);
    assert!(said.contains("adds no lines"), "{said}");
}

#[test]
fn the_hook_names_a_program_whose_folder_holds_a_space_and_a_quote() {
    let hook = hook_text(Path::new("/Users/a b/it's/sv"));
    assert!(hook.contains(r"'/Users/a b/it'\''s/sv' staged"), "{hook}");
}
