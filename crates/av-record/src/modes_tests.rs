//! `modes::lines`: what a report says of the permission mode the calls on record ran in (backlog 0908).

use super::lines;
use crate::asked::Seen;

fn seen(by_mode: &[(&str, usize)], none: usize) -> Seen {
    Seen {
        runs_by_mode: by_mode.iter().map(|(m, n)| ((*m).to_owned(), *n)).collect(),
        runs_with_no_mode: none,
        ..Default::default()
    }
}

#[test]
fn nothing_run_says_nothing() {
    assert!(lines(&seen(&[], 0)).is_empty());
}

#[test]
fn a_record_from_before_the_mode_was_kept_says_it_cannot_tell() {
    let said = lines(&seen(&[], 3));
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("not written down for the 3 commands and file writes on record")
            && said[0].contains("cannot say whether asking was on"),
        "{said:?}"
    );
}

#[test]
fn asking_on_throughout_names_the_mode_and_explains_nothing_it_need_not() {
    let said = lines(&seen(&[("default", 1)], 0));
    assert_eq!(
        said,
        [
            "Permission mode, as Claude Code told the hook: of the 1 command or file write on record, 1 in `default` ran."
        ]
    );
}

#[test]
fn asking_off_is_said_and_is_never_read_as_a_yes() {
    let said = lines(&seen(
        &[("bypassPermissions", 4), ("default", 2), ("acceptEdits", 1)],
        2,
    ))
    .join("\n");
    // Claude Code's own order, then what has no mode.
    assert!(
        said.contains(
            "of the 9 commands and file writes on record, 2 in `default`, 1 in `acceptEdits`, 4 in \
             `bypassPermissions`, and 2 with no mode written down (kept before `sv` kept it) ran."
        ),
        "{said}"
    );
    assert!(
        said.contains("In `bypassPermissions`, Claude Code does not ask before a call")
            && said.contains("says nothing about what you would have allowed"),
        "{said}"
    );
    assert!(
        said.contains("In `acceptEdits`, file edits are accepted without asking"),
        "{said}"
    );
    // A mode that was not seen is not explained.
    let plain = lines(&seen(&[("default", 2), ("plan", 1)], 0)).join("\n");
    assert!(
        !plain.contains("bypassPermissions") && !plain.contains("acceptEdits"),
        "{plain}"
    );
    assert!(
        plain.contains("2 in `default` and 1 in `plan` ran."),
        "{plain}"
    );
}

#[test]
fn a_mode_with_no_name_here_is_said_to_be_one() {
    let said = lines(&seen(&[("other", 1)], 0)).join("\n");
    assert!(said.contains("1 in `other` ran."), "{said}");
    assert!(
        said.contains("a mode this copy of `av` has no name for"),
        "{said}"
    );
}
