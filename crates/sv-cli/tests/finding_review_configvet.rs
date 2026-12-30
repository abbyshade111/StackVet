//! `sv` reads a `[[finding-review]]` entry about one of ConfigVet's findings as what it is (backlog 0903): not one of
//! `sv`'s, and never a finding that is gone or a rule nobody has.

#[test]
fn an_entry_about_a_configvet_finding_is_left_to_cv_check() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-finding-review-configvet-{}",
        std::process::id()
    ));
    std::fs::write(dir.join("app.py"), "print('hello')\n").unwrap();
    std::fs::write(dir.join("Dockerfile"), "FROM alpine:3.20\nUSER root\n").unwrap();
    std::fs::write(
        dir.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n\n[[finding-review]]\n\
         rule = \"cv.container-root\"\nfile = \"Dockerfile\"\nfingerprint = \"v2-0123456789abcdef\"\n\
         verdict = \"false-alarm\"\nwhy = \"Read on the host, where this user has no rights at all.\"\nby = \"Sam Lee\"\n",
    )
    .unwrap();
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("check")
        .arg(&*dir)
        .output()
        .expect("sv runs");
    let said = String::from_utf8_lossy(&out.stdout);
    let line = said
        .lines()
        .find(|l| l.contains("cv.container-root"))
        .unwrap_or_else(|| panic!("the entry is not named: {said}"));
    assert!(line.contains("not looked for this time"), "{line}");
    assert!(
        line.contains("`cv check` or `cv live` looks for it, not `sv`"),
        "{line}"
    );
    assert!(!line.contains("has no rule"), "{line}");
}
