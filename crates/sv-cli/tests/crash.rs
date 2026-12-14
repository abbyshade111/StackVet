//! A panic in `sv` ends as a failure of `sv`, with 3 and words a person can act on, not Rust's own
//! line and 101 (backlog 226, part 1, item 5). The panic is asked for with a switch only a debug
//! build has.

#[test]
fn a_panic_exits_3_and_says_it_is_sv_s_fault_and_nothing_was_assessed() {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("--version")
        .env("SV_PANIC_FOR_TEST", "1")
        .env_remove("RUST_BACKTRACE")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(3), "{said}");
    assert!(
        said.contains("sv itself failed: a fault in sv, not in your app"),
        "{said}"
    );
    assert!(said.contains("Nothing was assessed"), "{said}");
    assert!(
        said.contains("src/main.rs:"),
        "where it failed is not said: {said}"
    );
    assert!(
        !said.contains("thread 'main' panicked"),
        "Rust's own line too: {said}"
    );
    // The crash note went to the test's own home, not the person's (backlog 0817): this test used to leave one in the
    // person's history on every run, and the dashboard read each as a crash of theirs.
    let history = sv_cli::test_support::test_home()
        .join("data")
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("history");
    let notes = std::fs::read_dir(&history)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().starts_with("crash-"))
                .count()
        })
        .unwrap_or(0);
    assert_eq!(notes, 1, "no crash note in {}", history.display());
}
