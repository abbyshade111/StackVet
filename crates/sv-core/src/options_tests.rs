use super::*;

const REPORT: Takes = Takes {
    command: "xx report",
    word: Some("PATH"),
    flags: &["--run"],
    valued: &["--out", "--fail-on"],
    maybe_valued: &["--transcript"],
};

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

fn read(args: &[&str]) -> Vec<String> {
    REPORT
        .read(&words(args))
        .unwrap_or_else(|why| panic!("{args:?}: {why}"))
}

fn problem(args: &[&str]) -> Problem {
    match REPORT.read(&words(args)) {
        Ok(read) => panic!("{args:?} was taken: {read:?}"),
        Err(why) => why.problem,
    }
}

#[test]
fn a_value_joined_with_an_equals_sign_is_read_as_the_word_after() {
    for (joined, apart) in [
        (&["app", "--out=there"][..], &["app", "--out", "there"][..]),
        (&["--out=there", "app"], &["--out", "there", "app"]),
        (&["--transcript=a.jsonl"], &["--transcript", "a.jsonl"]),
        // What follows the first sign is the value, whatever is in it, and a value may start with one dash.
        (&["--out=a=b"], &["--out", "a=b"]),
        (&["--out=-there"], &["--out", "-there"]),
    ] {
        assert_eq!(read(joined), read(apart), "{joined:?}");
        assert_eq!(read(joined), words(apart), "{joined:?}");
    }
    // A folder with the sign in its name is a folder.
    assert_eq!(read(&["a=b"]), words(&["a=b"]));
}

#[test]
fn what_is_taken_is_given_on_as_it_came() {
    for args in [
        &[][..],
        &["app"],
        &["--run", "app", "--out", "there"],
        &["app", "--transcript"],
        &["app", "--transcript", "--run"],
        &["--run", "--run"],
        &["-"],
    ] {
        assert_eq!(read(args), words(args));
    }
}

#[test]
fn an_option_given_twice_is_refused_but_for_fail_on() {
    for args in [
        &["--out", "a", "--out", "b"][..],
        &["--out=a", "--out", "b"],
        &["--out", "a", "--out=b"],
        &["--out", "a", "--run", "app", "--out", "a"],
    ] {
        assert_eq!(problem(args), Problem::Twice("--out".to_owned()));
    }
    assert_eq!(
        problem(&["--transcript", "--transcript"]),
        Problem::Twice("--transcript".to_owned())
    );
    // Both are handed on, for `FailOn::take` to add up.
    assert_eq!(
        read(&["--fail-on", "attention", "--fail-on=not-assessed"]),
        words(&["--fail-on", "attention", "--fail-on", "not-assessed"])
    );
}

#[test]
fn a_value_that_is_missing_empty_or_another_option_is_refused() {
    let out = || "--out".to_owned();
    assert_eq!(problem(&["app", "--out"]), Problem::NoValue(out()));
    assert_eq!(problem(&["app", "--out", ""]), Problem::EmptyValue(out()));
    assert_eq!(problem(&["app", "--out="]), Problem::EmptyValue(out()));
    assert_eq!(
        problem(&["--transcript="]),
        Problem::EmptyValue("--transcript".to_owned())
    );
    for args in [&["--out", "--run"][..], &["--out=--run"]] {
        assert_eq!(
            problem(args),
            Problem::OptionForValue(out(), "--run".to_owned())
        );
    }
    assert_eq!(
        problem(&["--run=false"]),
        Problem::TakesNoValue("--run".to_owned())
    );
}

#[test]
fn an_unknown_option_and_a_word_too_many_are_refused() {
    for args in [&["--nope"][..], &["app", "--nope"], &["--nope=1"]] {
        assert_eq!(problem(args), Problem::Unknown("--nope".to_owned()));
    }
    assert_eq!(problem(&["-x"]), Problem::Unknown("-x".to_owned()));
    assert_eq!(problem(&["--"]), Problem::Unknown("--".to_owned()));
    // Part of an option's name is not the option.
    assert_eq!(problem(&["--ou", "x"]), Problem::Unknown("--ou".to_owned()));
    assert_eq!(problem(&["a", "b"]), Problem::SecondWord("b".to_owned()));
    assert_eq!(problem(&[""]), Problem::EmptyWord);
    let none = Takes {
        word: None,
        ..REPORT
    };
    assert_eq!(
        none.read(&words(&["a"])).unwrap_err().problem,
        Problem::NoWord("a".to_owned())
    );
    let several = Takes {
        word: Some("FOLDER..."),
        ..REPORT
    };
    assert_eq!(several.read(&words(&["a", "b"])).unwrap().len(), 2);
}

/// A token pasted into the wrong place is kept by a pipeline's log, so nothing after an `=` is said back.
#[test]
fn what_follows_an_equals_sign_is_never_said_back() {
    let pasted = ["gh", "p_", "0123456789abcdef"].concat();
    for args in [
        vec![format!("--nope={pasted}")],
        vec![format!("--run={pasted}")],
        vec!["--out".to_owned(), format!("--nope={pasted}")],
        vec![format!("--out=--nope={pasted}")],
        vec![format!("--out={pasted}"), format!("--out={pasted}")],
    ] {
        let why = REPORT.read(&args).unwrap_err().to_string();
        assert!(!why.contains(&pasted), "{why}");
        assert!(why.contains("--"), "{why}");
    }
}
