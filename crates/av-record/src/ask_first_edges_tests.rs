//! The edges of reading a delete, a push, or an install from a command, which no test stood on (backlog 0957, from
//! the first weekly run of changed lines): what counts as a setting before a program, an option after a word that
//! passes the next one on, git's own options before its verb, and a package manager with another word.

use crate::ask_first::kinds;

#[test]
fn only_a_name_a_shell_would_take_is_a_setting_before_the_program() {
    // The setup: a setting is passed over, and the program after it is read.
    assert_eq!(kinds("KEEP_LOGS=1 rm old.txt"), ["delete"]);
    assert_eq!(kinds("_x9=1 rm old.txt"), ["delete"]);
    // A word with `=` whose name no shell takes as a setting is the program, and what follows is handed to it.
    for line in [
        "some-tool=1 rm old.txt",
        "a.b=1 rm old.txt",
        "9LIVES=1 rm old.txt",
        "=1 rm old.txt",
    ] {
        assert!(kinds(line).is_empty(), "{line}");
    }
}

#[test]
fn options_after_a_word_that_passes_the_next_one_on_are_passed_over() {
    assert_eq!(kinds("sudo -n rm old.txt"), ["delete"]);
    assert_eq!(kinds("sudo -E -n git push origin main"), ["push"]);
    assert_eq!(kinds("env -i PATH=/usr/bin rm old.txt"), ["delete"]);
    assert_eq!(kinds("nohup brew install jq"), ["install"]);
}

#[test]
fn git_s_own_options_before_its_verb_are_passed_over() {
    assert_eq!(kinds("git --no-pager push origin main"), ["push"]);
    assert_eq!(kinds("git -C ../other push"), ["push"]);
    assert_eq!(
        kinds("git -c user.name=x --no-pager rm old.txt"),
        ["delete"]
    );
    // The value of an option is not the verb.
    assert!(kinds("git -C push status").is_empty());
    assert!(kinds("git --no-pager log").is_empty());
}

#[test]
fn a_package_manager_installs_only_with_its_own_word_for_it() {
    assert_eq!(kinds("brew install jq"), ["install"]);
    assert_eq!(kinds("sudo apt-get -y install jq"), ["install"]);
    // The manager with another word, and the word with another program.
    for line in [
        "brew list",
        "apt update",
        "dnf search jq",
        "echo install",
        "ls install",
    ] {
        assert!(kinds(line).is_empty(), "{line}");
    }
    // `pacman` installs with `-S`, and with nothing else; `-S` handed to another program installs nothing.
    assert_eq!(kinds("pacman -S jq"), ["install"]);
    assert_eq!(kinds("sudo pacman -Syu"), ["install"]);
    assert!(kinds("pacman -Q").is_empty());
    assert!(kinds("ls -S").is_empty());
}
