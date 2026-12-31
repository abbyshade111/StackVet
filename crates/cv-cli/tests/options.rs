//! `cv`'s options as a pipeline gives them (backlog 0872; ADR-029, Later, 30 December 2026): a second `--fail-on` adds to
//! the first and never takes its place, and what would be passed over is refused. The reader is `sv_core::options`, whose
//! own tests hold each rule; these hold that every command of `cv` goes through it.

fn cv(root: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args)
        .current_dir(root)
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .env_remove("CLOUDFLARE_API_TOKEN")
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// `unsafe`, where `cv` finds something and reads everything it is given; and `past`, where it finds nothing and reads
/// past one setting.
fn apps(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!(
        "cv-cli-options-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("unsafe")).unwrap();
    std::fs::write(
        root.join("unsafe/Dockerfile"),
        "FROM node:24-alpine\nUSER root\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    root
}

#[test]
fn a_second_fail_on_adds_to_the_first_in_either_order() {
    let root = apps("both");
    let run = |more: &[&str]| {
        let mut args = vec!["check", "unsafe", "--no-tools"];
        args.extend_from_slice(more);
        cv(&root, &args)
    };
    // The setup: something is found, and nothing is said of it unless asked.
    let (code, said, err) = run(&[]);
    assert_eq!(code, 0, "{said}{err}");
    let (code, said, err) = run(&["--fail-on", "attention"]);
    assert_eq!(code, 1, "{said}{err}");
    for both in [
        // Until 30 December 2026 this ended with 0.
        &["--fail-on", "attention", "--fail-on", "not-assessed"][..],
        &["--fail-on", "not-assessed", "--fail-on", "attention"],
        &["--fail-on=attention", "--fail-on=not-assessed"],
        &["--fail-on", "attention,not-assessed"],
        &["--fail-on", "any"],
        &["--fail-on", "attention:critical", "--fail-on", "attention"],
    ] {
        let (code, said, err) = run(both);
        assert_eq!(code, 1, "{both:?}: {said}{err}");
    }
    // A bar nothing found reaches is no failure: what was found here is below critical.
    let (code, said, err) = run(&["--fail-on", "attention:critical"]);
    assert_eq!(code, 0, "{said}{err}");
}

#[test]
fn what_would_be_passed_over_is_refused_and_nothing_is_written() {
    let root = apps("refused");
    for (args, why) in [
        (
            &["check", "unsafe", "--out", "a", "--out", "b"][..],
            "`--out` was given twice",
        ),
        (&["check", "unsafe", "--out", ""], "an empty one"),
        (&["check", ""], "an empty word"),
        (
            &["check", "unsafe", "--out", "--no-tools"],
            "the option --no-tools",
        ),
        (
            &["check", "unsafe", "--fail-on", "atention"],
            "--fail-on atention",
        ),
        (
            &["check", "unsafe", "--no-tools=false"],
            "`--no-tools` takes no value",
        ),
        (&["check", "unsafe", "other"], "was given a second: other"),
        (&["check", "-x"], "unknown option for `cv check`: -x"),
        (
            &["verify", "--nope", "unsafe"],
            "unknown option for `cv verify`",
        ),
        (
            &["export", "--oscal", "unsafe", "--nope"],
            "unknown option for `cv export`",
        ),
        (&["export", "unsafe"], "cv export takes --oscal"),
        (
            &["mcp", "--root", "a", "--root", "b"],
            "`--root` was given twice",
        ),
        (&["mcp", "unsafe"], "`cv mcp` takes only options"),
        (
            &["live", "github", "o/r", "--out", "a", "--out", "b"],
            "`--out` was given twice",
        ),
        (&["chekc", "unsafe"], "unknown command: chekc"),
    ] {
        let (code, said, err) = cv(&root, args);
        assert_eq!(code, 3, "{args:?}: {said}{err}");
        assert!(err.contains(why), "{args:?}: {err}");
        assert!(said.is_empty(), "{args:?}: {said}");
    }
    let left: Vec<_> = std::fs::read_dir(&*root)
        .unwrap()
        .chain(std::fs::read_dir(root.join("unsafe")).unwrap())
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 2, "only what the test made: {left:?}");
}

/// The reason is what a person has to read, so it is not pushed off the screen by the whole help.
#[test]
fn a_refusal_shows_that_command_s_usage_alone() {
    let root = apps("short");
    let (_, _, err) = cv(&root, &["check", "unsafe", "--fial-on", "attention"]);
    assert!(err.contains("--fail-on not-assessed"), "{err}");
    assert!(err.lines().count() < 16 && !err.contains("cv mcp"), "{err}");
}

#[test]
fn a_value_joined_with_an_equals_sign_is_taken() {
    let root = apps("joined");
    let (code, said, err) = cv(&root, &["check", "unsafe", "--no-tools", "--out=here"]);
    assert_eq!(code, 0, "{said}{err}");
    assert!(root.join("here/report.json").is_file(), "{said}{err}");
    let (code, _, err) = cv(&root, &["export", "here", "--out=o.json", "--oscal"]);
    assert_eq!(code, 0, "{err}");
    assert!(root.join("o.json").is_file());
}

/// `cv live` is the command a token is near, so nothing that may be one is said back, wherever it was typed, and a token
/// given as an option is told where it goes.
#[test]
fn a_token_typed_in_the_wrong_place_is_not_said_back_by_cv_live() {
    let root = apps("token");
    let pasted = ["gh", "p_", "0123456789abcdef0123456789abcdef0123"].concat();
    let joined = format!("--token={pasted}");
    let as_option = format!("--{pasted}");
    for (words, why) in [
        (&["--fail-on", &pasted][..], "--fail-on takes attention"),
        (&["--token", &pasted], "put it in GH_TOKEN"),
        (&[&joined], "put it in GH_TOKEN"),
        (&["--out", &as_option], "was given another option"),
    ] {
        let mut args = vec!["live", "github", "o/r"];
        args.extend_from_slice(words);
        let (code, said, err) = cv(&root, &args);
        assert_eq!(code, 3, "{why}");
        assert!(!said.contains(&pasted) && !err.contains(&pasted), "{why}");
        assert!(err.contains(why), "{why}: {err}");
    }
}
