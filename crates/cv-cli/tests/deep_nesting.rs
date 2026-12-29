//! A compose file or manifest nested thousands of levels deep is said to be unreadable, and `cv check` goes on
//! (23 December 2026). Before, twenty thousand `[` in a row ended `cv check` with "stack overflow" and no report.

fn check(test: &str, name: &str, text: &str) -> (Option<i32>, String) {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-deep-nesting-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app").join(name), text).unwrap();
    std::fs::write(root.join("app/Dockerfile"), "FROM alpine:3.20\nUSER root\n").unwrap();
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", "."])
        .arg("--out")
        .arg(root.join("report"))
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    (
        ran.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

#[test]
fn a_compose_file_or_manifest_nested_far_past_the_limit_is_said_to_be_unreadable() {
    let deep = format!("{}{}", "[".repeat(20_000), "]".repeat(20_000));
    for (name, text) in [
        (
            "compose.yaml",
            format!("services:\n  web:\n    image: nginx:1.27\n    command: {deep}\n"),
        ),
        (
            "deploy.yaml",
            format!(
                "apiVersion: v1\nkind: Pod\nmetadata:\n  name: web\nspec:\n  containers: {deep}\n"
            ),
        ),
    ] {
        let (code, said) = check("past", name, &text);
        assert!(code.is_some(), "{name}: a signal ended cv check: {said}");
        assert!(
            said.contains(&format!("Could not read {name}")) && said.contains("levels deep"),
            "{name}: {said}"
        );
        // The file beside it is still read and reported.
        assert!(said.contains("cv.container-root"), "{name}: {said}");
    }
}

#[test]
fn a_compose_file_nested_as_deep_as_people_write_is_read() {
    let deep = format!("{}{}", "[".repeat(40), "]".repeat(40));
    let (code, said) = check(
        "within",
        "compose.yaml",
        &format!("services:\n  web:\n    image: nginx:1.27\n    command: {deep}\n"),
    );
    assert!(code.is_some(), "{said}");
    assert!(
        !said.contains("Could not read") && said.contains("compose.yaml"),
        "{said}"
    );
}

/// nginx's and Caddy's own blocks, which are read without a parser of anybody else's (backlog 0879): sixty thousand of
/// them inside one another ended `cv check` with "stack overflow" until 29 December 2026.
#[test]
fn nginx_and_caddy_blocks_are_read_to_a_hundred_levels_and_said_to_be_too_deep_past_it() {
    for (name, open, close) in [
        ("nginx.conf", "a {\n", "}\n"),
        ("Caddyfile", "a {\n", "}\n"),
    ] {
        let nested = |n: usize| format!("{}{}", open.repeat(n), close.repeat(n));
        let (code, said) = check("blocks-within", name, &nested(100));
        assert_eq!(code, Some(0), "{name}: {said}");
        assert!(!said.contains("Could not read"), "{name}: {said}");
        for n in [102, 60_000] {
            let (code, said) = check("blocks-past", name, &nested(n));
            assert_eq!(code, Some(2), "{name}, {n}: {said}");
            assert!(
                said.contains(&format!(
                    "Could not read {name}: the block opened on line 101"
                )) && said.contains("cv.container-root"),
                "{name}, {n}: {said}"
            );
        }
    }
}
