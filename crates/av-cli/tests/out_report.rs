//! `av report --out` and `av verify` (backlog 0783; ADR-159, Later, 13 December 2026), run as a person runs them:
//! the folder holds the three files and the seal, the data is what `--json` prints, the page is what the terminal
//! shows, the seal catches a change, and a folder inside the app's is refused before anything is read or written.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("av-out-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

/// Runs `av` with `state` as the folder `sv` keeps its records and keys under, so a test never reads, or writes
/// with, this computer's own.
fn av(args: &[&dyn AsRef<std::ffi::OsStr>], state: &Path) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_av"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// An app's folder with one file and no history, and the folder for `sv`'s state, side by side in `base`.
fn app_and_state(base: &Path) -> (PathBuf, PathBuf) {
    let (app, state) = (base.join("app"), base.join("state"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    (app, state)
}

#[test]
fn the_folder_holds_the_data_the_sarif_and_the_page_sealed_and_verify_says_so() {
    let base = folder("written");
    let (app, state) = app_and_state(&base);
    let out = base.join("report");
    let (code, terminal, err) = av(&[&"report", &app, &"--out", &out], &state);
    // Nothing in this folder is about a tool, which is its own exit code; the report is still made and written.
    assert_eq!(code, 2, "{terminal}{err}");
    assert!(err.contains("wrote the report into"), "{err}");
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            ".agentvet-report",
            "report.json",
            "report.md",
            "report.sarif"
        ]
    );
    // The data is what --json prints, and the page holds what the terminal showed, line for line.
    let (_, json, _) = av(&[&"report", &app, &"--json"], &state);
    let data = std::fs::read_to_string(out.join("report.json")).unwrap();
    assert_eq!(data, json);
    let page = std::fs::read_to_string(out.join("report.md")).unwrap();
    assert!(
        page.contains(terminal.trim_end()),
        "{page}\n---\n{terminal}"
    );
    assert!(
        terminal.contains("Nothing here is about the tool"),
        "{terminal}"
    );
    let sarif: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("report.sarif")).unwrap()).unwrap();
    assert_eq!(sarif["runs"][0]["tool"]["driver"]["name"], "av");
    // Nothing was read about a tool, and SARIF says what could not be shown rather than reading as clean.
    assert!(
        !sarif["runs"][0]["invocations"][0]["toolExecutionNotifications"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // av writes nothing into the app's folder.
    assert_eq!(std::fs::read_dir(&app).unwrap().count(), 1);

    let (code, said, _) = av(&[&"verify", &out], &state);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("av wrote this report on this computer, in this folder"),
        "{said}"
    );
    std::fs::write(out.join("report.md"), format!("{page}one more line\n")).unwrap();
    let (code, said, _) = av(&[&"verify", &out], &state);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.starts_with("av cannot show it wrote this report:"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn with_json_the_terminal_shows_the_data_and_the_folder_is_written_all_the_same() {
    let base = folder("json");
    let (app, state) = app_and_state(&base);
    let out = base.join("report");
    let (code, json, err) = av(&[&"report", &app, &"--json", &"--out", &out], &state);
    assert_eq!(code, 2, "{json}{err}");
    // Standard output is the report's alone: it parses as JSON, with nothing of av's about the folder in it.
    serde_json::from_str::<serde_json::Value>(&json).expect("standard output is the JSON alone");
    assert!(err.contains("wrote the report into"), "{err}");
    assert_eq!(
        std::fs::read_to_string(out.join("report.json")).unwrap(),
        json
    );
    let (code, said, _) = av(&[&"verify", &out], &state);
    assert_eq!(code, 0, "{said}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_report_folder_inside_the_app_s_folder_is_refused_before_anything_is_read() {
    let base = folder("inside");
    let (app, state) = app_and_state(&base);
    let (code, terminal, err) = av(&[&"report", &app, &"--out", &app.join("av-report")], &state);
    assert_eq!(code, 3, "{terminal}{err}");
    assert!(err.contains("inside the app's folder"), "{err}");
    assert!(terminal.is_empty(), "nothing was read or said: {terminal}");
    assert_eq!(
        std::fs::read_dir(&app).unwrap().count(),
        1,
        "nothing was written into the app's folder"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn out_needs_a_folder_and_verify_needs_one_report_folder() {
    let base = folder("asked");
    let (app, state) = app_and_state(&base);
    let (code, _, err) = av(&[&"report", &app, &"--out"], &state);
    assert_eq!(code, 3);
    assert!(err.contains("--out needs a folder"), "{err}");
    let (code, _, err) = av(&[&"verify"], &state);
    assert_eq!(code, 3);
    assert!(err.contains("av verify takes one report folder"), "{err}");
    let (code, said, _) = av(&[&"verify", &app], &state);
    assert_eq!(code, 1);
    assert!(said.contains(".agentvet-report"), "{said}");
    let _ = std::fs::remove_dir_all(&base);
}
