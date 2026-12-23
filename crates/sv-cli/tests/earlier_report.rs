//! An earlier report put back over a newer one is not offered as the app's last report (the review of 23 December
//! 2026). Its seal holds, since `sv` wrote it and nothing changed it, so `sv explain` repeated it as the last report.

use std::path::{Path, PathBuf};
use std::process::Output;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).unwrap();
        }
    }
}

fn sv(root: &Path, args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("RUST_BACKTRACE")
        .output()
        .expect("sv runs")
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn an_earlier_report_put_back_is_not_repeated_as_the_last_report() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-earlier-report-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let app: PathBuf = root.join("app");
    copy(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/partly-passing"
        )),
        &app,
    );
    std::fs::create_dir_all(root.join("home")).unwrap();
    let report = app.join("stackvet-report");
    let app_arg = app.to_str().unwrap();

    sv(&root, &["report", app_arg]);
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(report.join("report.json")).expect("a report"))
            .unwrap();
    let id = json["requirements"][0]["id"]
        .as_str()
        .expect("a requirement")
        .to_owned();
    let kept = root.join("kept");
    copy(&report, &kept);
    let said = text(&sv(&root, &["explain", &id, "--app", app_arg]));
    assert!(
        said.contains("last report"),
        "the setup: the first report is repeated: {said}"
    );

    // The app changes, and is reported on again.
    std::fs::write(app.join("added.py"), "import os\nos.system(input())\n").unwrap();
    sv(&root, &["report", app_arg]);
    assert_ne!(
        std::fs::read(report.join("report.json")).unwrap(),
        std::fs::read(kept.join("report.json")).unwrap(),
        "the setup: the second report differs"
    );
    let said = text(&sv(&root, &["explain", &id, "--app", app_arg]));
    assert!(
        said.contains("last report"),
        "the newest report is repeated: {said}"
    );

    // The first report's files put back, each over its name.
    copy(&kept, &report);
    let out = sv(&root, &["explain", &id, "--app", app_arg]);
    let said = text(&out);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("is left out"), "{said}");
    assert!(said.contains("an earlier report of this folder"), "{said}");
    assert!(!said.contains("last report"), "{said}");
}
