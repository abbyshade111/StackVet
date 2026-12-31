//! `cv check` on a compose file whose service is privileged, as a person runs it (backlog 0919): the service is listed
//! as needing attention, on the terminal, in `fix-now.md`, and in `report.json`, and `--fail-on attention` exits 1.
//! Before, `privileged` was only named among the settings read past, and the run had no finding. The rule's own tests
//! are `crates/cv-rules/src/compose_privileged_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  web:\n    image: shop/web:1.4@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-privileged-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/compose.yaml"), compose).unwrap();
    root
}

/// The exit code, what was printed, `report.json`, and `fix-now.md`.
fn cv(root: &Path) -> (i32, String, serde_json::Value, String) {
    let out_dir = root.join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out_dir)
        .arg("--no-tools")
        .args(["--fail-on", "attention"])
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out_dir.join("report.json")).unwrap_or_default();
    (
        ran.status.code().unwrap(),
        String::from_utf8_lossy(&ran.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        serde_json::from_str(&report).unwrap_or_default(),
        std::fs::read_to_string(out_dir.join("fix-now.md")).unwrap_or_default(),
    )
}

#[test]
fn a_privileged_compose_service_needs_attention() {
    let root = folder("privileged", &format!("{PLAIN}    privileged: true\n"));
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    assert!(
        stdout.contains(
            "(cv.compose-privileged) set, unsafe compose service `web` in compose.yaml: `privileged: true` at \
             compose.yaml line 7"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("1 findings"), "{stdout}");
    // No longer named as read past: it was read, and a rule spoke.
    assert!(!stdout.contains("Read past"), "{stdout}");
    // The user is not credited as not root while the service is privileged, and neither is what it drops: only its image,
    // which has a digest whatever the service may do.
    let credits = report["checked"]["verified"].as_array().unwrap();
    let credited: Vec<&str> = credits
        .iter()
        .filter_map(|v| v["check_id"].as_str())
        .collect();
    assert_eq!(credited, ["cv.image-no-digest"], "{stdout}");
    let findings = report["checked"]["findings"]
        .as_array()
        .expect("report.json lists the findings");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], "cv.compose-privileged");
    assert_eq!(findings[0]["severity"], "high");
    assert_eq!(findings[0]["location"]["line"], 7);
    assert!(
        fix_now.contains("A compose service is privileged")
            && fix_now.contains("Remove `privileged: true`"),
        "{fix_now}"
    );
}

#[test]
fn the_control_a_plain_service_needs_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every compose file.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
}
