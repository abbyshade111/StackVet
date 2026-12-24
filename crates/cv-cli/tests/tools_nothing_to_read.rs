//! A tool with nothing to read is told from one that could not run by what the run recorded, never by the words of a
//! sentence (the review of 23 December 2026). The report's "examined" list read the phrase "has none of the files" out
//! of what the tool's line said, so rewording that sentence would have changed what the report concluded.

use std::path::Path;

fn cv(folder: &Path, out_dir: &Path) -> serde_json::Value {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(folder)
        .arg("check")
        .arg(folder)
        .arg("--out")
        .arg(out_dir)
        // A PATH holding none of the outside tools.
        .env("PATH", "/usr/bin:/bin")
        .output()
        .expect("cv runs");
    let report = std::fs::read_to_string(out_dir.join("report.json"))
        .unwrap_or_else(|e| panic!("no report: {e}; {}", String::from_utf8_lossy(&out.stderr)));
    serde_json::from_str(&report).expect("the report is JSON")
}

fn state<'a>(report: &'a serde_json::Value, rules: &str) -> &'a str {
    report["examined"]
        .as_array()
        .expect("the report lists what was examined")
        .iter()
        .find(|e| e["rules"] == rules)
        .unwrap_or_else(|| panic!("{rules} is in the list: {report}"))["state"]
        .as_str()
        .expect("a state")
}

#[test]
fn a_tool_with_nothing_to_read_and_one_not_installed_are_two_states_under_one_status() {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-nothing-to-read-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    // A compose file alone: Trivy, which is given the folder, reads no file here; hadolint is not installed.
    std::fs::write(
        app.join("compose.yaml"),
        "services:\n  web:\n    image: nginx:1.27\n",
    )
    .unwrap();
    let report = cv(&app, &root.join("report"));
    let status = |id: &str| {
        report["outside_tools"]["tools"]
            .as_array()
            .expect("the report lists the tools")
            .iter()
            .find(|t| t["id"] == id)
            .unwrap_or_else(|| panic!("{id} is in the report"))["status"]
            .clone()
    };
    // Both are "not run" as the tools' own lines say it, as before.
    assert_eq!(status("trivy"), "not run");
    assert_eq!(status("hadolint"), "not run");
    // And they are told apart in what was examined.
    assert_eq!(state(&report, "trivy."), "nothing-to-examine");
    assert_eq!(state(&report, "hadolint."), "not-run");
}
