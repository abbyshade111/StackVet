//! A file nested thousands of levels deep is said to be not read, and the check goes on (23 December 2026). Before,
//! a Python file of twenty thousand `(` in a row, twenty kilobytes anyone can write, ended `sv check` with "stack
//! overflow": no report, and nothing said about any other file. The limit is `sv_yaml::depth::MAX_TREE_DEPTH`, and
//! the run is on a thread whose stack holds it (`sv_frameworks::deep_stack`).

use std::path::Path;

fn folder(test: &str, files: &[(&str, String)]) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-deep-nesting-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (name, text) in files {
        std::fs::write(root.join(name), text).unwrap();
    }
    root
}

/// `sv check` over `dir`: its exit code, `None` when a signal ended it, and what it printed.
fn check(dir: &Path) -> (Option<i32>, String) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(dir)
        .args(["check", "."])
        .output()
        .unwrap();
    (
        ran.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

/// A line the code rules report, so a test can tell a file that was read from one that was not.
const FOUND: &str =
    "import subprocess\n\ndef run(name):\n    subprocess.call(\"ls \" + name, shell=True)\n";

fn nested(open: &str, close: &str, levels: usize) -> String {
    format!("x = {}1{}\n", open.repeat(levels), close.repeat(levels))
}

#[test]
fn a_file_nested_far_past_the_limit_is_not_read_and_the_rest_of_the_check_goes_on() {
    for (name, text) in [
        ("deep.py", nested("(", ")", 20_000)),
        ("deep.py", nested("[", "]", 20_000)),
        (
            "deep.js",
            format!("const x = a{};\n", ".b()".repeat(20_000)),
        ),
        (
            "deep.js",
            format!("const x = {};\n", vec!["a"; 20_000].join(" + ")),
        ),
    ] {
        let dir = folder("past", &[(name, text), ("app.py", FOUND.to_owned())]);
        let (code, said) = check(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            code,
            Some(2),
            "{name}: sv check did not end as a check with something not assessed: {said}"
        );
        assert!(
            said.contains(&format!("{name} — the file nests")) && said.contains("levels deep"),
            "{name}: the file is not said to be unread: {said}"
        );
        assert!(
            said.contains("app.py"),
            "{name}: the file beside it was not read and reported: {said}"
        );
    }
}

#[test]
fn a_file_nested_as_deep_as_long_real_code_is_still_read() {
    // The control: nine hundred values joined with `+` is deeper than the stack a thread starts with holds in a
    // build made for tests, and well within the limit. The finding after it shows the file was read to its end.
    let chain = format!("x = {}\n{FOUND}", vec!["a"; 900].join(" + "));
    let dir = folder("within", &[("chain.py", chain)]);
    let (code, said) = check(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(code.is_some(), "a signal ended sv check: {said}");
    assert!(!said.contains("levels deep"), "{said}");
    assert!(
        said.contains("chain.py") && said.contains("Parsed 1 "),
        "the file was not read: {said}"
    );
}
