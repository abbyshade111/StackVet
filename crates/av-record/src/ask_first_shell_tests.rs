//! A delete, a push, or an install is read from a command as a shell takes it (the review of 23 December 2026). Split
//! at every `&`, `|`, and `;` wherever it stood, a commit message read as a delete, and a command inside `$( )` or
//! after one of the shell's own words was not read.

use crate::ask_first::kinds;

#[test]
fn words_inside_quotes_are_text_handed_to_a_program_and_not_a_command() {
    // The setup: the same words outside quotes are read.
    assert_eq!(kinds("git commit -m tidy; rm the-old-file"), ["delete"]);
    assert_eq!(kinds("echo done && pip install requests"), ["install"]);
    assert_eq!(kinds("echo done | git push"), ["push"]);

    assert!(kinds("git commit -m \"tidy; rm the old file\"").is_empty());
    assert!(kinds("git commit -m 'next && pip install requests'").is_empty());
    assert!(kinds("echo \"later | git push\"").is_empty());
}

#[test]
fn a_command_the_shell_runs_inside_another_is_read() {
    assert_eq!(kinds("echo \"$(rm -rf build)\""), ["delete"]);
    assert_eq!(kinds("echo `git push origin main`"), ["push"]);
    assert_eq!(kinds("echo \"$(pip install requests)\""), ["install"]);
    // Inside single quotes the shell runs nothing.
    assert!(kinds("echo '$(rm -rf build)'").is_empty());
}

#[test]
fn a_command_after_one_of_the_shell_s_own_words_is_read() {
    assert_eq!(kinds("{ rm old.txt; }"), ["delete"]);
    assert_eq!(kinds("(rm old.txt)"), ["delete"]);
    assert_eq!(kinds("if [ -d build ]; then rm -r build; fi"), ["delete"]);
    assert_eq!(kinds("for f in a b; do rm \"$f\"; done"), ["delete"]);
    assert_eq!(kinds("! git push"), ["push"]);
    // The shell's own words alone are no command.
    assert!(kinds("if true; then echo ok; fi").is_empty());
}

#[test]
fn a_heredocs_body_is_text_and_the_line_after_it_is_read() {
    assert!(kinds("cat > notes.md <<EOF\nrm -rf build\ngit push\nEOF").is_empty());
    assert_eq!(kinds("cat <<EOF\nhello\nEOF\nrm old.txt"), ["delete"]);
}
