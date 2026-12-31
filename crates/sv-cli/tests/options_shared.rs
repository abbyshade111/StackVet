//! `sv`'s options as a pipeline gives them (backlog 0872; ADR-029, Later, 30 December 2026), beside `options.rs`: what
//! `sv` took and dropped unsaid until then. The reader is `sv_core::options`, whose own tests hold each rule.

fn sv(root: &std::path::Path, args: &[&str]) -> (i32, String) {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn app(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!(
        "sv-options-shared-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/app.py"), "print('hello')\n").unwrap();
    std::fs::write(
        root.join("app/stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Shared\"\n[stack]\nlanguages = [\"python\"]\n",
    )
    .unwrap();
    root
}

#[test]
fn what_would_be_passed_over_is_refused_and_nothing_is_written() {
    let root = app("refused");
    for (args, why) in [
        (
            &["report", "app", "--out", "a", "--out", "b"][..],
            "`--out` was given twice",
        ),
        (
            &["audit", "app", "--advisories", "a", "--advisories", "b"],
            "`--advisories` was given twice",
        ),
        (
            &["check", "app", "--baseline", "a", "--baseline=b"],
            "`--baseline` was given twice",
        ),
        (&["report", "app", "--run=false"], "`--run` takes no value"),
        (&["report", "app", "--advisories", ""], "an empty one"),
        (&["check", ""], "an empty word"),
    ] {
        let (code, said) = sv(&root, args);
        assert_eq!(code, 3, "{args:?}: {said}");
        assert!(said.contains(why), "{args:?}: {said}");
        assert!(
            said.contains(&format!("USAGE:\n  sv {}", args[0])),
            "{args:?}: {said}"
        );
    }
    assert_eq!(std::fs::read_dir(&*root).unwrap().count(), 1);
    assert_eq!(std::fs::read_dir(root.join("app")).unwrap().count(), 2);
}

#[test]
fn a_value_joined_with_an_equals_sign_is_taken_and_fail_on_adds_up() {
    let root = app("joined");
    let (code, said) = sv(&root, &["check", "app"]);
    assert_eq!(code, 0, "the setup: a finding, and nothing asked: {said}");
    for both in [
        &["--fail-on=attention", "--fail-on=not-assessed"][..],
        &["--fail-on=attention:critical", "--fail-on", "attention:low"],
        // Within one list the last severity once took the first one's place.
        &["--fail-on=attention:low,attention:critical"],
    ] {
        let mut args = vec!["check", "app"];
        args.extend_from_slice(both);
        let (code, said) = sv(&root, &args);
        assert_eq!(code, 1, "{both:?}: {said}");
    }
    let (code, said) = sv(&root, &["report", "app", "--out=here"]);
    assert_eq!(code, 0, "{said}");
    assert!(root.join("here/report.json").is_file(), "{said}");
}

/// A pipeline whose command comes from a variable that is not set runs `sv` alone. Nothing was checked, so it is no pass.
#[test]
fn sv_with_no_command_shows_the_help_and_does_not_end_as_a_pass() {
    let root = app("alone");
    let (code, said) = sv(&root, &[]);
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("USAGE:"), "{said}");
    let (code, said) = sv(&root, &["--help"]);
    assert_eq!(code, 0, "asked for, the help is what was wanted: {said}");
}
