//! What a pipeline keys on in `cv check`'s `report.json` (backlog 0755): a format number, a fingerprint on each finding
//! made as `sv`'s are, which keeps a finding's name when its line moves, and an `examined` list in `sv`'s shape.

use std::path::Path;
use std::process::Command;

fn cv(app: &Path, out: &Path) -> serde_json::Value {
    let ran = Command::new(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(app)
        .arg("--out")
        .arg(out)
        .arg("--no-tools")
        .output()
        .unwrap();
    assert!(ran.status.code().is_some());
    serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap()
}

fn root_finding(report: &serde_json::Value) -> (String, u64) {
    let f = report["checked"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "cv.container-root")
        .expect("the setup: a container that runs as root is a finding");
    (
        f["fingerprint"].as_str().unwrap().to_owned(),
        f["location"]["line"].as_u64().unwrap(),
    )
}

#[test]
fn report_json_carries_a_format_a_fingerprint_that_survives_a_move_and_what_was_examined() {
    let root = std::env::temp_dir().join(format!("cv-report-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    let dockerfile = "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n";
    std::fs::write(root.join("app/Dockerfile"), dockerfile).unwrap();
    let before = cv(&root.join("app"), &root.join("one"));

    assert_eq!(before["report_format"], 1);
    let examined: Vec<(String, String)> = before["examined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["rules"].as_str().unwrap().to_owned(),
                e["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(examined[0], ("cv.".to_owned(), "ran".to_owned()));
    for id in ["hadolint.", "checkov.", "trivy."] {
        assert!(
            examined.contains(&(id.to_owned(), "not-run".to_owned())),
            "{id} with --no-tools: {examined:?}"
        );
    }

    // Lines added above it: the finding's line moves, and its name does not.
    std::fs::write(
        root.join("app/Dockerfile"),
        format!("# built for the web app\n\n{dockerfile}"),
    )
    .unwrap();
    let after = cv(&root.join("app"), &root.join("two"));
    let (name_before, line_before) = root_finding(&before);
    let (name_after, line_after) = root_finding(&after);
    assert!(name_before.starts_with("v2-"), "{name_before}");
    assert_ne!(line_before, line_after, "the setup: the line moved");
    assert_eq!(
        name_before, name_after,
        "the finding was renamed by an edit that fixed nothing"
    );
}
