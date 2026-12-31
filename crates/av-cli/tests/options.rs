//! `av`'s options as a pipeline gives them (backlog 0872; ADR-029, Later, 30 December 2026). The reader is
//! `sv_core::options`, whose own tests hold each rule; these hold that every command of `av` goes through it.

fn av(root: &std::path::Path, args: &[&str]) -> (i32, String, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(args)
        .current_dir(root)
        .env("XDG_STATE_HOME", root)
        .env("XDG_CONFIG_HOME", root)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn root(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!(
        "av-cli-options-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/app.py"), "print(1)\n").unwrap();
    root
}

#[test]
fn what_would_be_passed_over_is_refused_with_that_command_s_usage_alone() {
    let root = root("refused");
    for (args, why) in [
        (
            &["report", "app", "--out", "a", "--out", "b"][..],
            "`--out` was given twice",
        ),
        (
            &["report", "app", "--transcript", "a", "--transcript", "b"],
            "`--transcript` was given twice",
        ),
        (&["report", "app", "--out="], "an empty one"),
        (&["report", ""], "an empty word"),
        (&["report", "app", "--json=no"], "`--json` takes no value"),
        (
            &["report", "app", "--fail-on", "not-assessed,attention"],
            "av judges nothing",
        ),
        (&["report", "app", "--fail-on", "nope"], "--fail-on nope"),
        (&["verify", "--nope"], "unknown option for `av verify`"),
        (&["verify", "a", "b"], "was given a second: b"),
        (
            &["checkpoint", "app", "--nope"],
            "unknown option for `av checkpoint`",
        ),
        (
            &["proxy", "--port", "1", "--port", "2"],
            "`--port` was given twice",
        ),
    ] {
        let (code, said, err) = av(&root, args);
        assert_eq!(code, 3, "{args:?}: {said}{err}");
        assert!(err.contains(why), "{args:?}: {err}");
        assert!(said.is_empty(), "{args:?}: {said}");
        // Its own lines and no other command's, and short enough that the reason stays on the screen.
        assert!(
            err.contains(&format!("\n  av {}", args[0])),
            "{args:?}: {err}"
        );
        assert!(err.lines().count() < 10, "{args:?}: {err}");
        for other in ["report", "verify", "checkpoint", "proxy"] {
            assert!(
                other == args[0] || !err.contains(&format!("\n  av {other}")),
                "{args:?}: {err}"
            );
        }
    }
    let (code, _, err) = av(&root, &["reprot", "app"]);
    assert_eq!(code, 3, "{err}");
    assert!(err.trim_end().ends_with("unknown command: reprot"), "{err}");
    assert_eq!(std::fs::read_dir(root.join("app")).unwrap().count(), 1);
}

#[test]
fn a_value_joined_with_an_equals_sign_is_taken_and_fail_on_may_be_given_again() {
    let root = root("joined");
    // 2: nothing is kept about a tool in this folder. The report is written all the same.
    let (code, said, err) = av(
        &root,
        &[
            "report",
            "app",
            "--out=here",
            "--fail-on=not-assessed",
            "--fail-on",
            "not-assessed",
        ],
    );
    assert_eq!(code, 2, "{said}{err}");
    assert!(root.join("here/report.json").is_file(), "{said}{err}");
}
