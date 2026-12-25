//! A folder left out as installed or built code that holds files git tracks is not assessed (backlog 0847): `sv`
//! says so, `--fail-on not-assessed` exits 2 for it, and the report lists it as a gap. Before, a folder named `venv`,
//! or one given a `pyvenv.cfg`, dropped out of grading with the report calling it normal and every exit 0.

use std::path::{Path, PathBuf};
use std::process::Command;

fn sv(args: &[&str]) -> (Option<i32>, String) {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .env_remove("SV_ADVISORY_DIR")
        .output()
        .expect("sv runs");
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// An app with its code in `venv/` beside `app.py`, and a Python environment under another name holding code too;
/// added to git when `tracked`.
fn app(root: &Path, tracked: bool) -> PathBuf {
    let app = root.join(if tracked { "tracked" } else { "untracked" });
    write(
        &app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Hidden\"\naudience = \"customers\"\ndeployment = \"internet\"\n\
         [stack]\nlanguages = [\"python\"]\n",
    );
    write(&app.join("app.py"), "def hello():\n    return 'hello'\n");
    write(
        &app.join("venv/routes.py"),
        "def calc(expr):\n    return eval(expr)\n",
    );
    write(&app.join("server/pyvenv.cfg"), "home = /usr/bin\n");
    write(
        &app.join("server/run.py"),
        "import os\n\ndef run(cmd):\n    os.system(cmd)\n",
    );
    let git = |args: &[&str]| {
        let ok = Command::new("git")
            .args(args)
            .current_dir(&app)
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(ok, "the setup: git {args:?}");
    };
    git(&["init", "-q"]);
    if tracked {
        git(&["add", "-A"]);
    } else {
        git(&["add", "app.py", "stackvet.toml"]);
    }
    app
}

#[test]
fn tracked_code_in_a_left_out_folder_is_not_assessed() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git is not installed here: the case was not tested");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-skipped-tracked-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    std::fs::create_dir_all(&root).unwrap();
    let tracked = app(&root, true);
    let untracked = app(&root, false);
    let s = |p: &Path| p.to_str().unwrap().to_owned();

    let (plain, plain_said) = sv(&["check", &s(&tracked)]);
    let (strict, strict_said) = sv(&["check", &s(&tracked), "--fail-on", "not-assessed"]);
    let (quiet, quiet_said) = sv(&["check", &s(&untracked), "--fail-on", "not-assessed"]);
    let out = root.join("report");
    let (_, report_said) = sv(&[
        "report",
        &s(&tracked),
        "--out",
        &s(&out),
        "--no-tools",
        "--fail-on",
        "not-assessed",
    ]);
    let report = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("no report.json ({e}): {report_said}"));
    std::fs::remove_dir_all(&root).ok();

    // The setup: neither folder was read, so neither finding was made.
    assert!(!plain_said.contains("eval"), "{plain_said}");
    assert_eq!(plain, Some(0), "not by default, as a link: {plain_said}");
    assert!(
        plain_said.contains("venv/ (1 tracked file)"),
        "{plain_said}"
    );
    assert!(
        plain_said.contains("server/ (2 tracked files)"),
        "{plain_said}"
    );
    assert_eq!(strict, Some(2), "{strict_said}");
    assert!(
        strict_said.contains("3 file(s) git tracks are in 2 folder(s) left out"),
        "{strict_said}"
    );
    assert_eq!(
        quiet,
        Some(0),
        "what git does not track is installed code: {quiet_said}"
    );

    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let gap = report["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["what"].as_str().is_some_and(|w| w.contains("git tracks")))
        .unwrap_or_else(|| panic!("no gap for the tracked files: {}", report["gaps"]));
    assert_eq!(gap["paths"], serde_json::json!(["server", "venv"]), "{gap}");
    assert!(
        !report.to_string().contains("which is normal"),
        "a skip is not called normal"
    );
}
