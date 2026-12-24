//! `cv live` says what changed since the report that was in its folder (backlog 0900), with the stand-in for `curl`
//! that `tests/live.rs` uses, answering from canned settings.

#![cfg(unix)]

use std::path::Path;

const FAKE_CURL: &str = r#"#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
url = args[-1]
headers_file = args[args.index("--dump-header") + 1]
body_file = args[args.index("--output") + 1]
sys.stdin.read()
answers = json.load(open(os.environ["FAKE_ANSWERS"]))
path = url[len("https://api.github.com"):]
status, extra, body = answers.get(path, [404, {}, {"message": "Not Found"}])
with open(headers_file, "w") as f:
    f.write("HTTP/2 %d\r\n" % status + "".join("%s: %s\r\n" % kv for kv in extra.items()) + "\r\n")
with open(body_file, "w") as f:
    f.write(json.dumps(body))
sys.stdout.write("%d " % status)
"#;

/// What GitHub answers, as `tests/live.rs` cans it, with which Actions are allowed left to the test.
fn answers(allowed_actions: &str) -> serde_json::Value {
    let r = "/repos/o/r";
    let repo_headers = serde_json::json!({"x-accepted-github-permissions": "metadata=read"});
    serde_json::json!({
        r: [200, repo_headers, {"default_branch": "main", "security_and_analysis": {"secret_scanning": {"status": "enabled"}, "secret_scanning_push_protection": {"status": "enabled"}}}],
        format!("{r}/rulesets?includes_parents=true&per_page=30"): [200, {}, [{"id": 1}]],
        format!("{r}/rulesets/1"): [200, {}, {"name": "Main", "target": "branch", "enforcement": "active", "rules": [{"type": "pull_request"}], "bypass_actors": []}],
        format!("{r}/rules/branches/main"): [200, {}, [{"type": "pull_request", "parameters": {"required_approving_review_count": 1}}]],
        format!("{r}/actions/permissions"): [200, {}, {"enabled": true, "allowed_actions": allowed_actions, "sha_pinning_required": false}],
        format!("{r}/actions/permissions/workflow"): [200, {}, {"default_workflow_permissions": "read", "can_approve_pull_request_reviews": false}],
        format!("{r}/actions/permissions/fork-pr-contributor-approval"): [200, {}, {"approval_policy": "first_time_contributors"}],
        format!("{r}/environments?per_page=30"): [200, {}, {"environments": []}],
    })
}

/// Runs `cv live github <repo>` into the folder `report` under `dir`, and gives what it said and its report's data.
fn live(dir: &Path, repo: &str, canned: &serde_json::Value) -> (String, serde_json::Value) {
    let curl = dir.join("curl");
    sv_check::test_support::executable(&curl, FAKE_CURL);
    std::fs::write(dir.join("answers.json"), canned.to_string()).unwrap();
    let token = ["github", "_pat_", "11BBBB", &"z".repeat(70)].concat();
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["live", "github", repo, "--out"])
        .arg(dir.join("report"))
        .env("HOME", dir.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .env("CV_CURL_FOR_TEST", &curl)
        .env("FAKE_ANSWERS", dir.join("answers.json"))
        .env_remove("GITHUB_TOKEN")
        .env("GH_TOKEN", token)
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let report = std::fs::read_to_string(dir.join("report").join("report.json"))
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap())
        .unwrap_or_default();
    (said, report)
}

const HEADING: &str = "Since the last report in this folder";

#[test]
fn a_setting_changed_in_the_account_is_what_the_next_report_leads_with() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-live-since-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("home")).unwrap();

    let (said, first) = live(&dir, "o/r", &answers("all"));
    assert!(
        first
            .to_string()
            .contains("cv.github-actions-from-anywhere"),
        "the setup: the first report holds the finding: {said}"
    );
    assert!(!said.contains(HEADING), "{said}");
    assert!(first["since_last"].is_null());
    assert_eq!(first["subject"], "the GitHub repository o/r");

    // Somebody changes which Actions may run.
    let (said, second) = live(&dir, "o/r", &answers("selected"));
    assert!(said.contains(HEADING), "{said}");
    assert!(said.contains("  no longer found: "), "{said}");
    assert!(
        said.contains("(`cv.github-actions-from-anywhere`)"),
        "{said}"
    );
    assert!(said.contains("was not shown to be fixed"), "{said}");
    assert_eq!(second["since_last"]["compared"], true);
    assert_eq!(
        second["since_last"]["findings_gone"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "{said}"
    );
    let page = std::fs::read_to_string(dir.join("report").join("security.md")).unwrap();
    assert!(page.contains(HEADING), "{page}");

    // And back: the same setting is new to fix.
    let (said, third) = live(&dir, "o/r", &answers("all"));
    assert!(said.contains("  new to fix: "), "{said}");
    assert_eq!(
        third["since_last"]["new_findings"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "{said}"
    );

    // Another repository read into the same folder is not compared with this one.
    let (said, other) = live(&dir, "o/other", &answers("all"));
    assert!(
        said.contains("that report is of the GitHub repository o/r, and this one is of the GitHub repository o/other"),
        "{said}"
    );
    assert_eq!(other["since_last"]["compared"], false, "{said}");
}
