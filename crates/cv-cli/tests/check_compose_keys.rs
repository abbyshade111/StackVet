//! `cv check` on a compose file whose service mounts a place where keys are kept, as a person runs it (backlog 0929):
//! it is listed as needing attention at high severity, read-only or not, on the terminal, in `fix-now.md`, and in
//! `report.json`; `--fail-on attention` exits 1; and what sits beside the keys and holds none is still named as read
//! past. Before, every one of these mounts was only named as read past, and the run had no finding. The rule's own
//! tests are `crates/cv-rules/src/compose_keys_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  deploy:\n    image: shop/deploy:2.1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n    volumes:\n      - ./data:/data\n      \
                     - ~/.ssh/known_hosts:/home/app/.ssh/known_hosts:ro\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-keys-{test}-{}",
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
fn a_compose_service_handed_a_place_where_keys_are_kept_needs_attention_read_only_or_not() {
    let root = folder(
        "keys",
        &format!(
            "{PLAIN}      - ~/.ssh:/home/app/.ssh:ro\n      - ${{HOME}}/.aws/credentials:/home/app/.aws/credentials:ro\n      \
             - /home/ana/.kube/config:/kube/config\n"
        ),
    );
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    for said in [
        "(cv.compose-keys-mounted) set, unsafe compose service `deploy` in compose.yaml: `~/.ssh:/home/app/.ssh:ro \
         (SSH keys), ${HOME}/.aws/credentials:/home/app/.aws/credentials:ro (the keys to an AWS account), \
         /home/ana/.kube/config:/kube/config (the sign-in to Kubernetes clusters)` at compose.yaml line 10",
        "1 findings",
        // What sits beside the keys and holds none, and the app's own folder, have no finding and are still said.
        "Read past in compose.yaml: compose service `deploy` (line 3) sets `volumes: ./data:/data`, `volumes: \
         ~/.ssh/known_hosts:/home/app/.ssh/known_hosts:ro`, which cv read past",
    ] {
        assert!(stdout.contains(said), "{said}\n{stdout}");
    }
    let findings = report["checked"]["findings"]
        .as_array()
        .expect("report.json lists the findings");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], "cv.compose-keys-mounted");
    assert_eq!(findings[0]["severity"], "high");
    assert_eq!(findings[0]["location"]["line"], 10);
    for said in [
        "A compose service is handed a folder or file where keys are kept",
        "If the service does not need the keys, remove the mount",
        "give it a key made for that one job",
    ] {
        assert!(fix_now.contains(said), "{said}\n{fix_now}");
    }
}

#[test]
fn the_control_a_service_that_mounts_only_what_holds_no_key_needs_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every mount from a home folder.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert!(!stdout.contains("cv.compose-keys-mounted"), "{stdout}");
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
    assert!(
        stdout.contains(
            "sets `volumes: ./data:/data`, `volumes: ~/.ssh/known_hosts:/home/app/.ssh/known_hosts:ro`, which cv read \
             past"
        ),
        "{stdout}"
    );
}
