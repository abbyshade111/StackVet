//! `cv check` on an app whose `stackvet.toml` says a proxy names who is signed in, as a person runs it (backlog 0821;
//! ADR-171): the header is read from the file as `sv` reads it, a port open to more than the host is a finding at
//! high severity, a port on the host alone is no finding and no credit, and the proxy itself is always listed with
//! what was not examined. Before, `cv` read nothing of this and said nothing. The rule's own tests are
//! `crates/cv-rules/src/identity_header_tests.rs`.

use std::io::Write;
use std::path::Path;
use std::process::Stdio;

const RULE: &str = "cv.identity-header-open-port";
const BY_PROXY: &str = "[capabilities]\nauth = true\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";
const OPEN: &str = "    ports:\n      - \"8770:8770\"\n";
const HOST_ONLY: &str = "    ports:\n      - \"127.0.0.1:8770:8770\"\n";

fn folder(test: &str, manifest: Option<&str>, ports: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-identity-header-bin-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(
        app.join("Dockerfile"),
        "FROM python:3.13-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER app\nCMD [\"python\", \"app.py\"]\n",
    )
    .unwrap();
    std::fs::write(
        app.join("compose.yaml"),
        format!("services:\n  web:\n    build: .\n{ports}    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n"),
    )
    .unwrap();
    if let Some(text) = manifest {
        std::fs::write(app.join("stackvet.toml"), text).unwrap();
    }
    root
}

struct Ran {
    code: i32,
    stdout: String,
    report: serde_json::Value,
    fix_now: String,
    not_examined: String,
}

fn cv(root: &Path) -> Ran {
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
    let read = |name: &str| std::fs::read_to_string(out_dir.join(name)).unwrap_or_default();
    Ran {
        code: ran.status.code().unwrap(),
        stdout: String::from_utf8_lossy(&ran.stdout)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        report: serde_json::from_str(&read("report.json")).unwrap_or_default(),
        fix_now: read("fix-now.md"),
        not_examined: read("not-examined.md"),
    }
}

fn row(report: &serde_json::Value) -> &serde_json::Value {
    report["requirements"]
        .as_array()
        .expect("report.json lists the requirements")
        .iter()
        .find(|r| r["id"] == "V4.1.3")
        .expect("V4.1.3 has a row")
}

#[test]
fn a_port_open_to_more_than_the_host_needs_attention_and_the_proxy_is_listed_as_not_examined() {
    let root = folder("open", Some(BY_PROXY), OPEN);
    let ran = cv(&root);
    assert_eq!(
        ran.code, 1,
        "--fail-on attention, with a finding: {}",
        ran.stdout
    );
    for said in [
        "the header that names who is signed in (cv.identity-header-open-port) both read, a finding compose service \
         `web` in compose.yaml: stackvet.toml says a proxy names who is signed in, in `Tailscale-User-Login`, and \
         `ports: 8770:8770` is published on every address the host has (compose.yaml line 5)",
        "not assessed the proxy in front of the app: stackvet.toml says a proxy in front of the app names who is \
         signed in, in `Tailscale-User-Login`.",
        "1 findings",
    ] {
        assert!(ran.stdout.contains(said), "{said}\n{}", ran.stdout);
    }
    let findings = ran.report["checked"]["findings"]
        .as_array()
        .expect("report.json lists the findings");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], RULE);
    assert_eq!(findings[0]["severity"], "high");
    assert_eq!(findings[0]["location"]["file"], "compose.yaml");
    assert_eq!(findings[0]["location"]["line"], 5);
    assert_eq!(row(&ran.report)["status"], "needs-attention");
    assert!(
        ran.fix_now
            .contains("The app takes who is signed in from a header, while its port is open"),
        "{}",
        ran.fix_now
    );
    assert!(
        ran.not_examined
            .contains("`tailscale serve status` prints it"),
        "{}",
        ran.not_examined
    );
}

#[test]
fn a_port_on_the_host_alone_is_no_finding_and_the_requirement_is_not_called_met() {
    let root = folder("host-only", Some(BY_PROXY), HOST_ONLY);
    let ran = cv(&root);
    assert_eq!(ran.code, 0, "{}", ran.stdout);
    assert!(
        ran.stdout.contains(
            "(cv.identity-header-open-port) both read, no finding compose service `web` in compose.yaml: its ports \
             published only on the host itself"
        ),
        "{}",
        ran.stdout
    );
    assert_eq!(
        ran.report["checked"]["findings"].as_array().map(Vec::len),
        Some(0)
    );
    // One way in is closed. That is not the requirement met, and the row says so.
    assert_eq!(row(&ran.report)["status"], "not-verified");
    assert_eq!(
        row(&ran.report)["checked_by"].as_array().map(Vec::len),
        Some(0)
    );
    assert!(
        ran.not_examined
            .contains("cv.identity-header-open-port, the proxy in front of the app:"),
        "{}",
        ran.not_examined
    );
}

#[test]
fn with_no_such_answer_or_a_file_that_cannot_be_read_the_rule_is_not_asked() {
    // The setup for both: the same folder with the answer is a finding (the first test). Here the port is open too.
    for (test, manifest) in [
        ("no-file", None),
        ("no-answer", Some("[capabilities]\nauth = true\n")),
        ("broken", Some("[stack.auth\nvia = 3\n")),
    ] {
        let root = folder(test, manifest, OPEN);
        let ran = cv(&root);
        assert_eq!(ran.code, 0, "{test}: {}", ran.stdout);
        assert!(!ran.stdout.contains(RULE), "{test}: {}", ran.stdout);
        assert!(
            ran.stdout.contains("(cv.container-root)"),
            "the setup: the folder was checked: {}",
            ran.stdout
        );
        assert_eq!(
            ran.stdout
                .contains("what it says of how people sign in was not used"),
            test == "broken",
            "{test}: {}",
            ran.stdout
        );
    }
}

#[test]
fn the_tool_server_reads_the_same_answer() {
    let root = folder("mcp", Some(BY_PROXY), OPEN);
    let mut child = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["mcp", "--root", root.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cv starts");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            concat!(
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
                "\n",
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"configvet_check","arguments":{"path":"app"}}}"#,
                "\n",
            )
            .as_bytes(),
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let answer: serde_json::Value =
        serde_json::from_str(stdout.lines().nth(1).expect("two answers"))
            .unwrap_or_else(|_| panic!("not JSON: {stdout}"));
    let result = &answer["result"];
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(result["structuredContent"]["needAttention"], 1, "{result}");
    let said = result["content"][0]["text"].as_str().unwrap();
    assert!(said.contains(RULE), "{said}");
    assert!(said.contains("Tailscale-User-Login"), "{said}");
}

const CADDY: &str = "cv.identity-header-passed-on";

/// Whether the Caddyfile lets a visitor write the header itself (backlog 0965), as a person sees it: where it does, a
/// finding; where it takes the header out in every place, a part of what the requirement needs and no more.
#[test]
fn what_a_caddyfile_does_with_the_header_is_said_beside_the_port() {
    let by_caddy = BY_PROXY.replace("Tailscale-User-Login", "X-User");
    let root = folder("caddy", Some(&by_caddy), HOST_ONLY);
    let caddyfile = root.join("app/Caddyfile");
    std::fs::write(
        &caddyfile,
        "example.com {\n\thandle /api/* {\n\t\treverse_proxy web:8770\n\t}\n\thandle {\n\t\treverse_proxy web:8770 {\n\t\t\t\
         header_up X-User {http.auth.user.id}\n\t\t}\n\t}\n}\n",
    )
    .unwrap();
    let ran = cv(&root);
    assert_eq!(ran.code, 1, "{}", ran.stdout);
    let findings = ran.report["checked"]["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["rule_id"], CADDY);
    assert_eq!(findings[0]["location"]["file"], "Caddyfile");
    assert_eq!(findings[0]["location"]["line"], 3);
    assert_eq!(row(&ran.report)["status"], "needs-attention");
    assert!(
        ran.fix_now.contains(
            "The proxy passes on a visitor's own copy of the header that says who is signed in"
        ),
        "{}",
        ran.fix_now
    );

    std::fs::write(
        &caddyfile,
        "example.com {\n\trequest_header -X-User\n\treverse_proxy web:8770\n}\n",
    )
    .unwrap();
    let ran = cv(&root);
    assert_eq!(ran.code, 0, "{}", ran.stdout);
    assert_eq!(row(&ran.report)["status"], "checked-in-part");
    // What no file shows is still listed.
    assert!(
        ran.not_examined
            .contains("says on a line of its own what that does with the header"),
        "{}",
        ran.not_examined
    );
}
