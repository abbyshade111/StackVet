//! A redirection before the program does not hide the command behind it, and a variable in the program's place
//! still does (backlog 0969).

use crate::ask_first::kinds;
use crate::tool_behavior::installed;

#[test]
fn a_redirection_before_the_program_is_passed_over_with_the_file_it_names() {
    // The setup: after the program, where it usually stands, it never hid anything.
    assert_eq!(kinds("rm old.txt > out.txt 2>&1"), ["delete"]);
    for command in [
        "> out.txt rm old.txt",
        ">out.txt rm old.txt",
        ">> log.txt rm old.txt",
        "2>/dev/null rm old.txt",
        "2> /dev/null rm old.txt",
        "2>&1 rm old.txt",
        "&> log.txt rm old.txt",
        ">& log.txt rm old.txt",
        "< names.txt rm old.txt",
        "> out.txt 2>&1 rm old.txt",
        // With the other things that may stand before a program.
        "FOO=1 2>/dev/null rm old.txt",
        "sudo > log.txt rm old.txt",
        "if 2>/dev/null rm old.txt; then echo gone; fi",
    ] {
        assert_eq!(kinds(command), ["delete"], "{command}");
    }
    assert_eq!(kinds("1>&2 git push origin main"), ["push"]);
    assert_eq!(kinds("2>/dev/null pip install requests"), ["install"]);
    assert_eq!(kinds(">> log.txt brew install jq"), ["install"]);
    let names: Vec<String> = installed("> log.txt 2>&1 FOO=1 pip install requests")
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(names, ["requests"]);
}

#[test]
fn the_file_a_redirection_names_is_not_the_program() {
    // Written to a file called `rm`, or `git`: the program is the word after it.
    assert!(kinds("> rm old.txt").is_empty());
    assert!(kinds("2> rm echo old.txt").is_empty());
    assert!(kinds(">> git push").is_empty());
    assert!(kinds("< pip install requests").is_empty());
    // A redirection and nothing after it runs nothing.
    assert!(kinds("> out.txt").is_empty());
    assert!(kinds("2>").is_empty());
    // A number, or `&`, with no redirection is a word like any other.
    assert!(kinds("2 rm old.txt").is_empty());
    assert!(
        kinds("& rm old.txt") == ["delete"],
        "a command after `&` is one of its own"
    );
    // Words handed to another program stay that program's.
    assert!(kinds("> out.txt echo rm old.txt").is_empty());
}

#[test]
fn a_variable_in_the_program_s_place_is_still_taken_as_the_program() {
    // What the variable holds is not in the command's text: this limit is written down in ADR-159.
    for command in [
        "$SUDO rm old.txt",
        "\"$SUDO\" rm old.txt",
        "${RUNNER} git push",
        "$PYTHON -m pip install requests",
    ] {
        assert!(kinds(command).is_empty(), "{command}");
    }
}
