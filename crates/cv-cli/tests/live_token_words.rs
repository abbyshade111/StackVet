//! A token typed in the wrong place is never said back (23 December 2026). `cv live` takes its token from the
//! environment alone, and refuses `--token`; but `--token=<value>`, and a token pasted as a second word, each fell to
//! a message that named the word, so the whole token was on the screen and in a pipeline's log. Nothing here opens a
//! connection: every case is refused while the arguments are read.

/// A value shaped like a fine-grained token, built from pieces so no file holds one.
fn token() -> String {
    ["github", "_pat_", "11BBBB", &"z".repeat(70)].concat()
}

fn cv(args: &[&str]) -> (bool, String) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("live")
        .args(args)
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .output()
        .unwrap();
    (
        ran.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

#[test]
fn a_token_typed_as_an_option_or_a_word_is_not_said_back() {
    let token = token();
    let with_equals = format!("--token={token}");
    let as_an_option = format!("--{token}");
    let other_option = format!("--auth={token}");
    for args in [
        vec!["github", "o/r", with_equals.as_str()],
        vec!["github", "o/r", "--token", token.as_str()],
        vec!["github", "o/r", token.as_str()],
        vec!["github", "o/r", as_an_option.as_str()],
        vec!["github", "o/r", other_option.as_str()],
        vec![token.as_str()],
        vec!["cloudflare", "example.com", with_equals.as_str()],
    ] {
        let (worked, said) = cv(&args);
        assert!(!worked, "cv live took {} arguments", args.len());
        assert!(
            !said.contains(&token) && !said.contains(&token[..12]),
            "cv live said the token back"
        );
    }
}

#[test]
fn the_token_option_says_where_the_token_goes_in_both_forms() {
    let token = token();
    for form in [vec!["--token".to_owned()], vec![format!("--token={token}")]] {
        let mut args = vec!["github", "o/r"];
        args.extend(form.iter().map(String::as_str));
        let (_, said) = cv(&args);
        assert!(said.contains("GH_TOKEN"), "{}", said.replace(&token, "…"));
    }
}

#[test]
fn an_option_it_does_not_know_is_still_named_when_it_reads_as_one() {
    let (_, said) = cv(&["github", "o/r", "--verbose"]);
    assert!(said.contains("cv live does not know --verbose"), "{said}");
    let (_, said) = cv(&["github", "o/r", "--depth=3"]);
    assert!(said.contains("cv live does not know --depth"), "{said}");
    assert!(!said.contains("--depth=3"), "{said}");
}
