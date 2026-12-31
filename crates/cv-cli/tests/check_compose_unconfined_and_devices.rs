//! `cv check` on a compose file whose service turns off seccomp, shares the host's user namespace, and is handed a
//! disk, as a person runs it (backlog 0921): each is listed as needing attention, on the terminal, in `fix-now.md`,
//! and in `report.json`, `--fail-on attention` exits 1, and the device no rule looked at and `sysctls` are still named
//! as read past. Before, all of these were only named among the settings read past, and the run had no finding. The
//! rules' own tests are `crates/cv-rules/src/compose_unconfined_tests.rs` and
//! `crates/cv-rules/src/compose_host_devices_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  web:\n    image: shop/web:1.4@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt:\n      - no-new-privileges:true\n    \
                     devices:\n      - /dev/ttyUSB0:/dev/ttyUSB0\n    sysctls:\n      net.core.somaxconn: 1024\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-unconfined-{test}-{}",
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
fn a_compose_service_with_seccomp_off_the_hosts_users_and_a_disk_needs_attention_for_each() {
    let root = folder(
        "all",
        "services:\n  web:\n    image: shop/web:1.4@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt:\n      - no-new-privileges\n      - seccomp:unconfined\n    \
         userns_mode: host\n    devices:\n      - /dev/ttyUSB0:/dev/ttyUSB0\n      - /dev/sda:/dev/xvda\n    sysctls:\n      \
         net.core.somaxconn: 1024\n",
    );
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    for said in [
        "(cv.compose-unconfined) set, unsafe compose service `web` in compose.yaml: `seccomp:unconfined` at \
         compose.yaml line 8",
        "(cv.compose-privileged) set, unsafe compose service `web` in compose.yaml: `userns_mode: host` at \
         compose.yaml line 9",
        "(cv.compose-host-devices) set, unsafe compose service `web` in compose.yaml: `devices: /dev/sda:/dev/xvda (a \
         disk of the host)` at compose.yaml line 12",
        "3 findings",
        // The serial port and `sysctls` have no rule, and are still said so; what a rule spoke of is not.
        "Read past in compose.yaml: compose service `web` (line 3) sets `devices: /dev/ttyUSB0:/dev/ttyUSB0`, \
         `sysctls`, which cv read past",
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
            ("cv.compose-host-devices", "high", 12),
            ("cv.compose-privileged", "high", 9),
            ("cv.compose-unconfined", "high", 8),
        ]
    );
    assert_eq!(
        report["checked"]["read_past"][0]["settings"],
        serde_json::json!(["devices: /dev/ttyUSB0:/dev/ttyUSB0", "sysctls"])
    );
    for said in [
        "A compose service turns off one of the kernel's guards around its container",
        "Remove the `unconfined` and `disable` entries",
        "A compose service is handed a disk or the memory of the computer it runs on",
        "Remove the device from the service's `devices`",
        "`userns_mode: host`",
    ] {
        assert!(fix_now.contains(said), "{said}\n{fix_now}");
    }
}

#[test]
fn the_control_a_service_with_a_guard_added_and_a_serial_port_needs_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every compose file with a `security_opt` or a
    // device.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert!(!stdout.contains("cv.compose-host-devices"), "{stdout}");
    assert!(
        stdout.contains("(cv.compose-unconfined) not assessed"),
        "never credited: {stdout}"
    );
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
    assert!(
        stdout.contains("sets `devices: /dev/ttyUSB0:/dev/ttyUSB0`, `sysctls`, which cv read past"),
        "{stdout}"
    );
}
