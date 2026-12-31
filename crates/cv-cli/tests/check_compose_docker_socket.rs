//! `cv check` on a compose file whose service mounts the Docker socket, as a person runs it (backlog 0920): the service
//! is listed as needing attention, on the terminal, in `fix-now.md`, and in `report.json`, `--fail-on attention` exits
//! 1, and the mounts no rule looked at are still named as read past. Before, `volumes` was only named whole among the
//! settings read past, and the run had no finding. The rule's own tests are
//! `crates/cv-rules/src/compose_docker_socket_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  web:\n    image: shop/web:1.4@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n    volumes:\n      - ./data:/data\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-socket-{test}-{}",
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
fn a_compose_service_that_mounts_the_docker_socket_needs_attention() {
    let root = folder(
        "socket",
        &format!("{PLAIN}      - /var/run/docker.sock:/var/run/docker.sock:ro\n"),
    );
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    assert!(
        stdout.contains(
            "(cv.compose-docker-socket) set, unsafe compose service `web` in compose.yaml: \
             `/var/run/docker.sock:/var/run/docker.sock:ro` at compose.yaml line 9"
        ),
        "{stdout}"
    );
    assert!(stdout.contains("1 findings"), "{stdout}");
    // The mount no rule looked at is still said; the socket, which a rule spoke of, is not, and `volumes` is no longer
    // named whole.
    assert!(
        stdout.contains(
            "Read past in compose.yaml: compose service `web` (line 3) sets `volumes: ./data:/data`, which cv read \
             past"
        ),
        "{stdout}"
    );
    assert!(!stdout.contains("sets `volumes`"), "{stdout}");
    let findings = report["checked"]["findings"]
        .as_array()
        .expect("report.json lists the findings");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], "cv.compose-docker-socket");
    assert_eq!(findings[0]["severity"], "high");
    assert_eq!(findings[0]["location"]["line"], 9);
    assert_eq!(
        report["checked"]["read_past"][0]["settings"],
        serde_json::json!(["volumes: ./data:/data"])
    );
    assert!(
        fix_now.contains("A compose service mounts the Docker socket")
            && fix_now.contains("Remove the mount"),
        "{fix_now}"
    );
}

#[test]
fn the_control_a_service_with_an_ordinary_mount_needs_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every compose file with a mount.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert!(!stdout.contains("cv.compose-docker-socket"), "{stdout}");
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
    assert!(
        stdout.contains("sets `volumes: ./data:/data`, which cv read past"),
        "{stdout}"
    );
}
