//! `cv check` on a compose file whose service mounts the host's own folders, as a person runs it (backlog 0928): a
//! writable one is listed as needing attention at high severity and a read-only one that holds private files at
//! medium, on the terminal, in `fix-now.md`, and in `report.json`; `--fail-on attention` exits 1; and the mounts a
//! monitoring agent reads, and the app's own, are still named as read past. Before, every one of these mounts was only
//! named as read past, and the run had no finding. The rules' own tests are
//! `crates/cv-rules/src/compose_host_folder_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  agent:\n    image: shop/agent:2.1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n    volumes:\n      - ./data:/data\n      \
                     - /proc:/host/proc:ro\n      - /sys:/host/sys:ro\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-host-folder-{test}-{}",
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
fn a_compose_service_that_mounts_the_hosts_own_folders_needs_attention_by_what_it_may_do() {
    let root = folder(
        "host",
        &format!(
            "{PLAIN}      - /etc:/host-etc\n      - /var/lib/docker/containers:/var/lib/docker/containers:ro\n      \
             - hosthome:/host-home\nvolumes:\n  hosthome:\n    driver_opts:\n      type: none\n      o: bind\n      \
             device: /home\n"
        ),
    );
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    for said in [
        "(cv.compose-host-folder-writable) set, unsafe compose service `agent` in compose.yaml: `/etc:/host-etc (the \
         host's settings, its accounts and passwords among them), hosthome:/host-home (a volume bound to /home at \
         the top of the file) (the home folders of the host's users)` at compose.yaml line 11",
        "(cv.compose-host-folder-readable) set, unsafe compose service `agent` in compose.yaml: \
         `/var/lib/docker/containers:/var/lib/docker/containers:ro (the files of every container on the host)` at \
         compose.yaml line 12",
        "2 findings",
        // What a monitoring agent reads, and the app's own folder, have no finding and are still said.
        "Read past in compose.yaml: compose service `agent` (line 3) sets `volumes: ./data:/data`, `volumes: \
         /proc:/host/proc:ro`, `volumes: /sys:/host/sys:ro`, which cv read past",
    ] {
        assert!(stdout.contains(said), "{said}\n{stdout}");
    }
    let findings = report["checked"]["findings"]
        .as_array()
        .expect("report.json lists the findings");
    let mut rules: Vec<(&str, &str, u64)> = findings
        .iter()
        .map(|f| {
            (
                f["rule_id"].as_str().unwrap(),
                f["severity"].as_str().unwrap(),
                f["location"]["line"].as_u64().unwrap(),
            )
        })
        .collect();
    rules.sort();
    assert_eq!(
        rules,
        [
            ("cv.compose-host-folder-readable", "medium", 12),
            ("cv.compose-host-folder-writable", "high", 11),
        ]
    );
    for said in [
        "A compose service can change the host's own files",
        "add `:ro` to the mount",
        "A compose service can read files that are private to the host",
        "mount that part alone",
    ] {
        assert!(fix_now.contains(said), "{said}\n{fix_now}");
    }
}

#[test]
fn the_control_a_monitoring_agents_read_only_mounts_need_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every mount of a folder of the host.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert!(!stdout.contains("cv.compose-host-folder"), "{stdout}");
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
    assert!(
        stdout.contains(
            "sets `volumes: ./data:/data`, `volumes: /proc:/host/proc:ro`, `volumes: /sys:/host/sys:ro`, which cv \
             read past"
        ),
        "{stdout}"
    );
}
