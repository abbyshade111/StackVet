//! Within the outside tools' stage, `sv report --tools` says each tool on stderr as it begins, so
//! the longest stage is not one line and then minutes of silence (backlog 226, part 2, item 15).
//! The suites of questions to a running app say themselves the same way, through the same line
//! (`sv_check::script`'s own tests, and `sv_run::RunPlan::on_step`).

use std::path::Path;
use std::process::Command;

#[test]
fn each_outside_tool_is_said_under_its_stage_on_stderr() {
    let dir =
        sv_frameworks::scratch::Scratch::unmade(format!("sv-report-steps-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let app = flask_with_codeql_on(&dir);
    // Nothing on the PATH, so no tool is found and the run is quick; each is still begun on, and
    // said, before `sv` finds it missing.
    let ran = Command::new(env!("CARGO_BIN_EXE_sv"))
        .arg("report")
        .arg(&app)
        .arg("--tools")
        .arg("--out")
        .arg(dir.join("report"))
        .env("PATH", dir.join("bin"))
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let stderr = String::from_utf8_lossy(&ran.stderr);
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let lines: Vec<&str> = stderr.lines().collect();
    let at = |stage: usize| {
        let prefix = format!("sv report: {stage} of ");
        lines
            .iter()
            .position(|l| l.starts_with(&prefix))
            .unwrap_or_else(|| panic!("no stage {stage}: {stderr}"))
    };
    let (tools, after) = (at(8), at(9));
    let steps: Vec<&str> = lines[tools + 1..after]
        .iter()
        .filter(|l| l.starts_with("  now: "))
        .copied()
        .collect();
    // Bandit runs in a lane of its own beside the others (backlog 0368), so it may be said before or
    // after Semgrep; within the other lane, Semgrep comes before CodeQL.
    let mut said = steps.clone();
    said.sort_unstable();
    assert_eq!(
        said,
        ["  now: Bandit", "  now: CodeQL (Python)", "  now: Semgrep"],
        "{stderr}"
    );
    let place = |tool: &str| steps.iter().position(|l| *l == tool).unwrap();
    assert!(
        place("  now: Semgrep") < place("  now: CodeQL (Python)"),
        "{stderr}"
    );
    assert!(
        !stdout.contains("  now: "),
        "progress went to stdout: {stdout}"
    );
}

/// A copy of the Flask example in `dir`, with CodeQL turned on (`[tools] codeql = true`), which it is not by
/// default (ADR-115): this test is about CodeQL's place among the tools, so it asks for it.
fn flask_with_codeql_on(dir: &Path) -> std::path::PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
    let app = dir.join("flask-booking");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking"),
        &app,
    );
    let manifest = app.join("stackvet.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{text}\n[tools]\ncodeql = true\n")).unwrap();
    app
}
