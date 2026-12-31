//! `cv check` on a compose file with the four mounts backlog 0930 is about, as a person runs it: a person's home
//! folder, a writable list of sign-in keys, and a writable program of the host are listed as needing attention at high
//! severity, and an SSH agent's socket at medium, on the terminal, in `fix-now.md`, and in `report.json`;
//! `--fail-on attention` exits 1; and the same mounts written so that they hand nothing over are still named as read
//! past. Before, the first three were only named as read past, the fourth was a source `cv` could not read, and the
//! run had no finding. The rules' own tests are `crates/cv-rules/src/compose_home_and_agent_tests.rs`.

use std::path::Path;

const PLAIN: &str = "services:\n  deploy:\n    image: shop/deploy:2.1@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    user: \"1000\"\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n    volumes:\n      \
                     - ~/projects/shop:/app\n      - /usr/bin/docker:/usr/bin/docker:ro\n";

fn folder(test: &str, compose: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-home-agent-{test}-{}",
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
fn a_home_folder_a_way_in_a_program_and_an_ssh_agent_need_attention_by_what_each_hands_over() {
    let root = folder(
        "four",
        &format!(
            "{PLAIN}      - ~:/home/dev\n      - ~/.ssh/authorized_keys:/keys\n      \
             - /usr/local/bin/kubectl:/usr/local/bin/kubectl\n      - ${{SSH_AUTH_SOCK}}:/ssh-agent\n"
        ),
    );
    let (code, stdout, report, fix_now) = cv(&root);
    assert_eq!(code, 1, "--fail-on attention, with a finding: {stdout}");
    for said in [
        "(cv.compose-host-folder-writable) set, unsafe compose service `deploy` in compose.yaml: `~:/home/dev (a \
         person's home folder, with their own files and any keys kept there), ~/.ssh/authorized_keys:/keys (the list \
         of keys that may sign in as its owner), /usr/local/bin/kubectl:/usr/local/bin/kubectl (a program the host \
         runs)` at compose.yaml line 10",
        "(cv.compose-ssh-agent) set, unsafe compose service `deploy` in compose.yaml: `${SSH_AUTH_SOCK}:/ssh-agent` \
         at compose.yaml line 13",
        "2 findings",
        // The app's own folder in a home, and a program mounted read-only, have no finding and are still said.
        "Read past in compose.yaml: compose service `deploy` (line 3) sets `volumes: ~/projects/shop:/app`, `volumes: \
         /usr/bin/docker:/usr/bin/docker:ro`, which cv read past",
    ] {
        assert!(stdout.contains(said), "{said}\n{stdout}");
    }
    // The agent's socket is read now, so it is no longer a source cv says it cannot read.
    assert!(!stdout.contains("whose source cv cannot read"), "{stdout}");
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
            ("cv.compose-host-folder-writable", "high", 10),
            ("cv.compose-ssh-agent", "medium", 13),
        ]
    );
    for said in [
        "A compose service can use the SSH keys of the person who runs it",
        "lend the agent to the build alone",
        "A compose service can change the host's own files",
    ] {
        assert!(fix_now.contains(said), "{said}\n{fix_now}");
    }
}

#[test]
fn the_control_the_same_mounts_written_so_that_they_hand_nothing_over_need_none() {
    // Without this, the test above would pass on a `cv` that exits 1 for every mount under a home folder or of a
    // program.
    let root = folder("plain", PLAIN);
    let (code, stdout, report, _) = cv(&root);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("0 findings, 4 credits"), "{stdout}");
    assert!(!stdout.contains("cv.compose-ssh-agent"), "{stdout}");
    assert!(!stdout.contains("cv.compose-host-folder"), "{stdout}");
    assert_eq!(report["checked"]["findings"], serde_json::json!([]));
    assert!(
        stdout.contains(
            "sets `volumes: ~/projects/shop:/app`, `volumes: /usr/bin/docker:/usr/bin/docker:ro`, which cv read past"
        ),
        "{stdout}"
    );
}
