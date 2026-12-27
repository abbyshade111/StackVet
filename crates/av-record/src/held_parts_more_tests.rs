//! The lines of `held.rs` that the first weekly Mutants run changed with no test noticing (backlog 0956), each held
//! here by a command or a record that reads differently once the line is changed. One of them was a fault: a
//! here-string (`<<<word`) was read as a heredoc opened by its second and third `<`, so its word was waited for as an
//! end line and every line after it went unread.

use crate::envelope::parse;
use crate::held::{Group, against, is_assignment, parts, programs};
use sv_check::git::changes::Commit;

#[test]
fn the_lines_after_a_here_string_are_read() {
    // The fault: before the fix each of these gave `cat` alone, and `rm` was never listed.
    for command in [
        "cat <<< hello\nrm -rf x",
        "cat <<<hello\nrm -rf x",
        "cat <<< 'two words'\nrm -rf x",
        "cat <<< \"$NAME\"\nrm -rf x",
    ] {
        assert_eq!(programs(command), ["cat", "rm"], "{command}");
    }
    // The here-string stays in its part, whole.
    assert_eq!(
        parts("cat <<< hello\nrm -rf x"),
        ["cat <<< hello", "rm -rf x"]
    );
    // And a line that is the here-string's own word ends nothing, since nothing was opened.
    assert_eq!(
        programs("cat <<< EOF\nrm -rf x\nEOF\necho done"),
        ["cat", "rm", "EOF", "echo"]
    );
}

#[test]
fn one_less_than_sign_is_a_file_read_from_and_opens_nothing() {
    // Taken for a heredoc, the file's name would be waited for as an end line, and `rm` never listed.
    assert_eq!(programs("sort < in.txt\nrm -rf x"), ["sort", "rm"]);
    assert_eq!(programs("sort <in.txt\nrm -rf x"), ["sort", "rm"]);
    assert_eq!(parts("wc -l <a;rm x"), ["wc -l <a", "rm x"]);
}

#[test]
fn a_heredoc_s_body_is_still_left_out_with_a_space_or_a_tab_before_its_word() {
    // The setup: these are heredocs, so the body's `rm` is text handed to `cat` and is not a program.
    for command in [
        "cat <<EOF\nrm -rf /\nEOF\necho done",
        "cat << EOF\nrm -rf /\nEOF\necho done",
        "cat <<\tEOF\nrm -rf /\nEOF\necho done",
        "cat <<  \t EOF\nrm -rf /\nEOF\necho done",
        "cat <<- EOF\n\trm -rf /\n\tEOF\necho done",
    ] {
        assert_eq!(programs(command), ["cat", "echo"], "{command:?}");
    }
    assert_eq!(
        parts("cat << EOF\nrm -rf /\nEOF\necho done"),
        ["cat << EOF", "echo done"]
    );
}

#[test]
fn a_heredoc_s_body_begins_on_the_line_after_the_one_that_opens_it() {
    // The end word is one letter, and it is also the last letter of the line that opens the heredoc. Read from one
    // character too early, that letter alone would be taken for the end line, and the body read as commands.
    assert_eq!(programs("cat <<E\nrm -rf /\nE\necho done"), ["cat", "echo"]);
    assert_eq!(programs("cat > note <<X\nrm -rf /\nX\nls"), ["cat", "ls"]);
}

#[test]
fn each_line_of_a_command_is_a_part_of_its_own() {
    assert_eq!(parts("ls\nrm x"), ["ls", "rm x"]);
    assert_eq!(programs("ls\nrm x\n\nmake"), ["ls", "rm", "make"]);
}

#[test]
fn an_ampersand_ends_a_part_with_nothing_of_the_next_one_lost() {
    // `&&` is two characters and `&` is one: skip one too many after `&`, or one too few after `&&`, and the next
    // program loses its first letter or is not found.
    assert_eq!(parts("true&&rm x"), ["true", "rm x"]);
    assert_eq!(parts("sleep 1 &rm x"), ["sleep 1", "rm x"]);
    assert_eq!(parts("sleep 1&\nrm x"), ["sleep 1", "rm x"]);
    assert_eq!(programs("a&&b&c && d & e"), ["a", "b", "c", "d", "e"]);
}

#[test]
fn only_a_name_a_shell_would_take_is_a_setting_before_a_command() {
    for word in ["A=1", "MY_VAR=two", "_x=", "a1=b=c", "PATH=/usr/bin:$PATH"] {
        assert!(is_assignment(word), "{word}");
    }
    for word in [
        "=x",          // no name
        "a-b=c",       // a dash is not part of a name
        "--prefix=/x", // an option
        "1A=x",        // a name does not begin with a digit
        "9=x",
        "a.b=c",
        "plain",
    ] {
        assert!(!is_assignment(word), "{word}");
    }
    // So an option that holds `=` is the program's own word, and the program is still found past a real setting.
    assert_eq!(programs("CC=gcc ./configure --prefix=/usr"), ["configure"]);
    assert_eq!(programs("env -i A=1 make"), ["env", "make"]);
}

#[test]
fn a_file_a_commit_deleted_is_said_to_be_deleted() {
    let envelope =
        parse("envelope-version = 1\n[task]\ngoal = \"Tidy.\"\n[may]\nwrite = [\"src/\"]\n")
            .unwrap();
    let commit = Commit {
        hash: "0123456789abcdef".to_owned(),
        subject: "Change things".to_owned(),
        tool: Some("Claude".to_owned()),
        files: vec![
            ('D', "docs/gone.md".to_owned()),
            ('A', "docs/new.md".to_owned()),
            ('M', "docs/same.md".to_owned()),
        ],
        ..Default::default()
    };
    let held = against(&envelope, Ok(&[commit]), None);
    let whats: Vec<&str> = held.seen.iter().map(|s| s.what.as_str()).collect();
    assert_eq!(
        whats,
        [
            "docs/gone.md was deleted, and [may] write does not cover it",
            "docs/new.md was added, and [may] write does not cover it",
            "docs/same.md was changed, and [may] write does not cover it",
        ]
    );
}

#[test]
fn each_group_has_words_of_its_own() {
    assert_eq!(
        Group::Oversight.label(),
        "a file that guards oversight was changed"
    );
    assert_eq!(
        Group::OutsideEnvelope.label(),
        "outside what the task file allows"
    );
}
