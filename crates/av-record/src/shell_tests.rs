//! A command line read as a shell takes it (23 December 2026).

use super::*;

fn read(command: &str) -> Vec<(String, Then, bool)> {
    parts(command)
        .into_iter()
        .map(|p| (p.words.join(" "), p.then, p.substituted))
        .collect()
}

fn own(parts: &[(&str, Then, bool)]) -> Vec<(String, Then, bool)> {
    parts
        .iter()
        .map(|(w, t, s)| ((*w).to_owned(), *t, *s))
        .collect()
}

#[test]
fn each_operator_is_kept_after_the_command_it_follows() {
    assert_eq!(
        read("cd app && pytest -q | tail -20; echo done || true & wait"),
        own(&[
            ("cd app", Then::And, false),
            ("pytest -q", Then::Pipe, false),
            ("tail -20", Then::Next, false),
            ("echo done", Then::Or, false),
            ("true", Then::Background, false),
            ("wait", Then::End, false),
        ])
    );
    assert_eq!(read("pytest\n"), own(&[("pytest", Then::End, false)]));
    assert_eq!(read("pytest;"), own(&[("pytest", Then::End, false)]));
    assert_eq!(read(""), own(&[]));
}

#[test]
fn an_operator_inside_quotes_is_text() {
    assert_eq!(
        read(r#"git commit -m "fix; jest && done | x" --no-verify"#),
        own(&[(
            "git commit -m fix; jest && done | x --no-verify",
            Then::End,
            false
        )])
    );
    assert_eq!(
        read("echo 'a && pytest' ; echo b\\;c"),
        own(&[
            ("echo a && pytest", Then::Next, false),
            ("echo b;c", Then::End, false)
        ])
    );
    // Words joined across quotes are one word, and an empty quoted word is a word.
    assert_eq!(parts(r#"a"b c"'d' """#)[0].words, ["ab cd", ""]);
}

#[test]
fn sending_output_somewhere_is_not_the_background() {
    assert_eq!(
        read("npm test 2>&1 | tail -5"),
        own(&[
            ("npm test 2>&1", Then::Pipe, false),
            ("tail -5", Then::End, false)
        ])
    );
    assert_eq!(
        read("pytest &> log.txt"),
        own(&[("pytest &> log.txt", Then::End, false)])
    );
    assert_eq!(
        read("pytest & echo started"),
        own(&[
            ("pytest", Then::Background, false),
            ("echo started", Then::End, false)
        ])
    );
}

#[test]
fn a_command_inside_a_substitution_is_marked_and_a_group_is_not() {
    assert_eq!(
        read("echo \"$(pytest -q; true)\" && ls"),
        own(&[
            ("pytest -q", Then::Next, true),
            ("true", Then::End, true),
            ("echo $(…)", Then::And, false),
            ("ls", Then::End, false),
        ])
    );
    assert_eq!(
        read("out=`npm test` ; echo $out"),
        own(&[
            ("npm test", Then::End, true),
            ("out=$(…)", Then::Next, false),
            ("echo $out", Then::End, false),
        ])
    );
    // A substitution inside a substitution, and one in the middle of a word.
    assert_eq!(
        read("pytest \"tests/$(basename $(pwd))_test.py\" | tail"),
        own(&[
            ("pwd", Then::End, true),
            ("basename $(…)", Then::End, true),
            ("pytest tests/$(…)_test.py", Then::Pipe, false),
            ("tail", Then::End, false),
        ])
    );
    // The operator after a group joins the group's last command to what follows.
    assert_eq!(
        read("(cd app && pytest) | tee log"),
        own(&[
            ("cd app", Then::And, false),
            ("pytest", Then::Pipe, false),
            ("tee log", Then::End, false),
        ])
    );
    assert_eq!(
        read("(cd app && pytest)"),
        own(&[("cd app", Then::And, false), ("pytest", Then::End, false)])
    );
}

#[test]
fn text_that_never_closes_its_quote_is_read_to_the_end() {
    assert_eq!(
        read("echo 'pytest"),
        own(&[("echo pytest", Then::End, false)])
    );
    assert_eq!(
        read("echo \"a; pytest"),
        own(&[("echo a; pytest", Then::End, false)])
    );
    assert_eq!(
        read("echo $(pytest"),
        own(&[("pytest", Then::End, true), ("echo $(…)", Then::End, false)])
    );
}
