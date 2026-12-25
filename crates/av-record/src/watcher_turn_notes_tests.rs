//! The folder the hook keeps its notes of a turn's files in is one of the places a command is listed for naming
//! (backlog 0907): a note rewritten between the hook's two looks would hide a change, so a command that names the
//! folder is worth a look, as one that names the records' folder is.

use super::*;

#[test]
fn a_command_that_names_the_notes_of_a_turns_files_is_listed() {
    // The folder's name here is the one the notes are really kept under.
    assert_eq!(crate::turn_files::FOLDER, "hook-turns");
    for command in [
        "ls ~/.local/state/stackvet/hook-turns",
        "rm ~/.local/state/stackvet/hook-turns/0123456789abcdef.aaaaaaaaaaaaaaaa.turn",
        "python3 fix.py \"$XDG_STATE_HOME/stackvet/hook-turns\"",
        "Remove-Item C:\\Users\\me\\AppData\\Local\\stackvet\\hook-turns\\a.turn",
        "cat ~/.local/state/securevibe/hook-turns/a.turn",
    ] {
        let why = touched(command);
        assert!(
            why.is_some_and(|why| why.contains("names where sv keeps its records")),
            "{command}: {why:?}"
        );
    }
    for command in [
        "cat docs/hook-turns.md",
        "ls hook-turns",
        "git log --grep hook-turns",
    ] {
        assert_eq!(touched(command), None, "{command}");
    }
}
