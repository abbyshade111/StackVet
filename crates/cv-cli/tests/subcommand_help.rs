//! `--help` or `-h` after any of `cv`'s subcommands prints that subcommand's own usage and exits cleanly, never "cv
//! check does not know --help" and a failure (backlog 0822).

fn cv(args: &[&str]) -> (i32, String, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args)
        .output()
        .expect("cv runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn every_subcommand_answers_help_with_its_own_usage() {
    for (sub, rest) in [
        ("check", &[][..]),
        ("check", &["some-folder", "--out", "x"][..]),
        ("live", &[][..]),
        ("live", &["github", "owner/repo"][..]),
        ("verify", &[][..]),
        ("export", &["--oscal"][..]),
        ("mcp", &[][..]),
        ("mcp", &["--root", "some-folder"][..]),
    ] {
        for help in ["--help", "-h"] {
            let mut args = vec![sub];
            args.extend_from_slice(rest);
            args.push(help);
            let (code, out, err) = cv(&args);
            assert_eq!(code, 0, "cv {}: {out}{err}", args.join(" "));
            assert!(out.starts_with("Usage:"), "cv {}: {out}", args.join(" "));
            assert!(
                out.contains(&format!("cv {sub}")),
                "cv {} printed another command's usage: {out}",
                args.join(" ")
            );
            assert!(err.is_empty(), "cv {}: {err}", args.join(" "));
        }
    }
}

#[test]
fn an_unknown_word_after_check_is_still_refused() {
    // The control: only the two help words are taken; any other unknown word still fails as before.
    let (code, _, err) = cv(&["check", "some-folder", "--hepl"]);
    assert_eq!(code, 3, "{err}");
    assert!(
        err.contains("unknown option for `cv check`: --hepl"),
        "{err}"
    );
}
