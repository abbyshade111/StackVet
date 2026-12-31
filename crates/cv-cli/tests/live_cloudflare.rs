//! `cv live cloudflare` end to end (backlog 0732; ADR-157, decision 5, and its Later entry of 22 November 2026): the real
//! `cv`, with a stand-in for `curl` (`CV_CURL_FOR_TEST`, honored by a debug build only) that answers from canned settings
//! and records what it was given. As for GitHub (`live.rs`): the token reaches it on standard input and never in its
//! arguments, and appears nowhere in what `cv` prints or writes but as its first characters and its length.
//!
//! The stand-in is a Python script, so these run on Unix only.

#![cfg(unix)]

use std::path::Path;

const BASE: &str = "https://api.cloudflare.com/client/v4";

const FAKE_CURL: &str = r#"#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
url = args[-1]
headers_file = args[args.index("--dump-header") + 1]
body_file = args[args.index("--output") + 1]
stdin = sys.stdin.read()
want = os.environ["FAKE_TOKEN"]
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"args": args, "token_in_args": any(want in a for a in args),
                        "bearer_on_stdin": ("Authorization: Bearer " + want) in stdin,
                        "auth_key_sent": "X-Auth-Key" in stdin}) + "\n")
answers = json.load(open(os.environ["FAKE_ANSWERS"]))
path = url[len("https://api.cloudflare.com/client/v4"):]
status, body = answers.get(path, [404, {"success": False, "errors": [{"code": 7003, "message": "Could not route"}]}])
with open(headers_file, "w") as f:
    f.write("HTTP/2 %d\r\ncontent-type: application/json\r\n\r\n" % status)
with open(body_file, "w") as f:
    f.write(json.dumps(body))
sys.stdout.write("%d " % status)
"#;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-live-cf-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn user_token() -> String {
    ["cf", "ut_", &"W".repeat(40)].concat()
}

fn answers(ssl: &str) -> serde_json::Value {
    let z = "/zones/z1";
    let v = |value: serde_json::Value| serde_json::json!([200, {"success": true, "result": {"value": value}}]);
    serde_json::json!({
        "/zones?name=stackvet.dev": [200, {"success": true, "result": [{"id": "z1", "account": {"id": "a1"}, "plan": {"name": "Free Website"}}]}],
        "/user/tokens/verify": [200, {"success": true, "result": {"id": "t1", "status": "active"}}],
        format!("{z}/settings/ssl"): v(ssl.into()),
        format!("{z}/settings/ssl_automatic_mode"): v("custom".into()),
        format!("{z}/settings/min_tls_version"): v("1.2".into()),
        format!("{z}/settings/tls_1_3"): v("on".into()),
        format!("{z}/settings/always_use_https"): v("on".into()),
        format!("{z}/settings/security_header"): v(serde_json::json!({"strict_transport_security": {"enabled": true, "max_age": 31536000, "include_subdomains": true, "preload": false, "nosniff": true}})),
        format!("{z}/settings/automatic_https_rewrites"): v("on".into()),
        format!("{z}/rulesets/phases/http_request_cache_settings/entrypoint"): [200, {"success": true, "result": {"rules": []}}],
        format!("{z}/dns_records?proxied=true&per_page=5000"): [200, {"success": true, "result": [{"type": "A", "content": "203.0.113.7", "proxied": true, "name": "app.stackvet.dev"}], "result_info": {"page": 1, "total_pages": 1, "count": 1, "total_count": 1}}],
        // What its records say of mail and certificates (backlog 0901): no DMARC, and the rest as it should be.
        format!("{z}/dns_records?name.exact=stackvet.dev&per_page=5000"): [200, {"success": true, "result": [
            {"type": "TXT", "name": "stackvet.dev", "content": "\"v=spf1 include:mail.example.net -all\""},
            {"type": "CAA", "name": "stackvet.dev", "content": "0 issue \"ca.example.net\""}]}],
        format!("{z}/dns_records?name.exact=_dmarc.stackvet.dev&per_page=5000"): [200, {"success": true, "result": []}],
        format!("{z}/dns_records?name.exact=*.stackvet.dev&per_page=5000"): [200, {"success": true, "result": []}],
        format!("{z}/dns_records?name.endswith=._domainkey.stackvet.dev&per_page=5000"): [200, {"success": true, "result": [
            {"type": "CNAME", "name": "sel1._domainkey.stackvet.dev", "content": "sel1.example.net"}]}],
        format!("{z}/dnssec"): [200, {"success": true, "result": {"status": "active"}}],
    })
}

struct Ran {
    code: i32,
    said: String,
    report: serde_json::Value,
    calls: Vec<serde_json::Value>,
}

fn cv(dir: &Path, token: Option<&str>, args: &[&str], canned: &serde_json::Value) -> Ran {
    let curl = dir.join("curl");
    sv_check::test_support::executable(&curl, FAKE_CURL);
    std::fs::write(dir.join("answers.json"), canned.to_string()).unwrap();
    let log = dir.join("calls.log");
    let out_dir = dir.join("report");
    let mut command = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
    command
        .args(args)
        .arg("--out")
        .arg(&out_dir)
        .env("CV_CURL_FOR_TEST", &curl)
        .env("FAKE_LOG", &log)
        .env("FAKE_ANSWERS", dir.join("answers.json"))
        .env("FAKE_TOKEN", token.unwrap_or("none"))
        .env_remove("CLOUDFLARE_API_TOKEN")
        .env_remove("CLOUDFLARE_API_KEY")
        .env_remove("CLOUDFLARE_EMAIL")
        // GitHub's too, since `--app` became GitHub's as well (backlog 0733): a computer with a GitHub token of its
        // own, as a cloud container has for `gh`, would otherwise give one to a run that must have none (backlog 0816).
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN");
    if let Some(token) = token {
        command.env("CLOUDFLARE_API_TOKEN", token);
    }
    let out = command.output().unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let report = std::fs::read_to_string(out_dir.join("report.json"))
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap())
        .unwrap_or_default();
    let calls = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    Ran {
        code: out.status.code().unwrap(),
        said,
        report,
        calls,
    }
}

#[test]
fn a_whole_reading_sends_the_token_on_stdin_only_and_lists_every_request() {
    let dir = scratch("whole");
    let token = user_token();
    let ran = cv(
        &dir,
        Some(&token),
        &["live", "cloudflare", "stackvet.dev"],
        &answers("full"),
    );
    assert_eq!(ran.code, 0, "{}", ran.said);
    assert_eq!(
        ran.calls.len(),
        16,
        "the zone, the verify, seven settings, the cache rules, the DNS records four ways and by proxy, and DNSSEC: {}",
        ran.said
    );
    for call in &ran.calls {
        assert_eq!(
            call["token_in_args"], false,
            "the token was on curl's command line: {call}"
        );
        assert_eq!(
            call["bearer_on_stdin"], true,
            "the token did not reach curl's input: {call}"
        );
        assert_eq!(
            call["auth_key_sent"], false,
            "a Global API Key's header was sent: {call}"
        );
        let url = call["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        assert!(url.starts_with(BASE), "{url}");
    }
    let requests = ran.report["live"]["reading"]["requests"]
        .as_array()
        .unwrap();
    assert_eq!(
        requests.len(),
        ran.calls.len(),
        "every request sent is in the report"
    );
    assert!(
        requests
            .iter()
            .all(|r| r["method"] == "GET" && r["host"] == "api.cloudflare.com")
    );
    // The token, before any finding, and never whole; Full is a finding against V12.3.2.
    let token_line = ran.said.find("Token: ").expect("the token is spoken of");
    let first_finding = ran.said.find("finding ").expect("a finding is listed");
    assert!(token_line < first_finding, "{}", ran.said);
    assert!(
        ran.said.contains("could not confirm it is read-only"),
        "{}",
        ran.said
    );
    let written = ran.report.to_string();
    assert!(
        written.contains("cv.cloudflare-origin-certificate-unchecked"),
        "{written}"
    );
    for text in [&ran.said, &written] {
        assert!(!text.contains(&token), "the token was printed or written");
        assert!(
            !text.contains(&token[..16]),
            "a long piece of the token was printed or written"
        );
        // A DNS record's name and address are never kept, only how many there are (backlog 0739).
        assert!(
            !text.contains("203.0.113.7") && !text.contains("app.stackvet.dev"),
            "a record's address or name was printed or written"
        );
        assert!(
            !text.contains("example.net") && !text.contains("sel1"),
            "what a record holds was printed or written"
        );
        // What the records say is: a finding, a credit in part, and a line not assessed (backlog 0901).
        for said in [
            "stackvet.dev: it has no DMARC record.",
            "its SPF record ends in `-all`",
            "its DKIM keys are kept under other names",
        ] {
            assert!(text.contains(said), "{said:?} is not in {text}");
        }
    }
    assert_eq!(
        ran.report["live"]["reading"]["settings"]["origins"]["to_a_server"], 1,
        "{written}"
    );
    assert!(
        ran.said
            .contains("1 proxied DNS record sends requests on to a server of the app"),
        "{}",
        ran.said
    );
}

#[test]
fn a_global_api_key_is_refused_and_nothing_is_sent() {
    let dir = scratch("global");
    let key = ["cf", "k_", &"e".repeat(40)].concat();
    let ran = cv(
        &dir,
        Some(&key),
        &["live", "cloudflare", "stackvet.dev"],
        &answers("strict"),
    );
    assert!(ran.calls.is_empty(), "curl was run: {:?}", ran.calls);
    assert_eq!(ran.code, 2, "{}", ran.said);
    assert!(ran.said.contains("Global API Key"), "{}", ran.said);
    assert_eq!(
        ran.report["live"]["reading"]["token"]["standing"]["is"],
        "refused"
    );
}

#[test]
fn no_token_reads_nothing_and_a_token_is_never_an_option() {
    let dir = scratch("none");
    let ran = cv(
        &dir,
        None,
        &["live", "cloudflare", "stackvet.dev"],
        &answers("strict"),
    );
    assert_eq!(ran.code, 3, "{}", ran.said);
    assert!(ran.calls.is_empty());
    assert!(
        ran.said.contains("no token in CLOUDFLARE_API_TOKEN"),
        "{}",
        ran.said
    );
    let ran = cv(
        &dir,
        None,
        &["live", "cloudflare", "stackvet.dev", "--token", "abc"],
        &answers("strict"),
    );
    assert_eq!(ran.code, 3);
    assert!(
        ran.said.contains("put it in CLOUDFLARE_API_TOKEN"),
        "{}",
        ran.said
    );
}

#[test]
fn with_app_a_flexible_zone_under_django_s_hsts_is_joined_and_written() {
    // Join 3 (backlog 0733): the zone in Flexible mode, a proxied record to a server, and the app's settings sending HSTS
    // through Cloudflare's X-Forwarded-Proto. The app's folder is read offline.
    let dir = scratch("app");
    let app = dir.join("app");
    std::fs::create_dir_all(app.join("web")).unwrap();
    std::fs::write(
        app.join("web/settings.py"),
        "SECURE_HSTS_SECONDS = 31536000\nSECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n",
    )
    .unwrap();
    let token = user_token();
    let app_arg = app.display().to_string();
    let ran = cv(
        &dir,
        Some(&token),
        &["live", "cloudflare", "stackvet.dev", "--app", &app_arg],
        &answers("flexible"),
    );
    assert_eq!(ran.code, 0, "{}", ran.said);
    assert_eq!(ran.calls.len(), 16, "the app adds no request: {}", ran.said);
    assert!(
        ran.said
            .contains("cv.cloudflare-flexible-under-django-hsts"),
        "{}",
        ran.said
    );
    assert!(ran.said.contains("both read, a finding"), "{}", ran.said);
    let joins = ran.report["live"]["joins"].as_array().unwrap();
    assert_eq!(joins.len(), 1);
    assert_eq!(joins[0]["outcome"], "joined");

    // Full (strict): both read, no finding, and no credit for it.
    let ran = cv(
        &dir,
        Some(&token),
        &["live", "cloudflare", "stackvet.dev", "--app", &app_arg],
        &answers("strict"),
    );
    assert!(ran.said.contains("both read, no finding"), "{}", ran.said);
    let written = ran.report["live"]["evidence"].to_string();
    assert!(
        !written.contains("cv.cloudflare-flexible-under-django-hsts"),
        "{written}"
    );
}

#[test]
fn app_must_be_a_folder_and_is_taken_by_both_providers() {
    let dir = scratch("app-wrong");
    let token = user_token();
    let ran = cv(
        &dir,
        Some(&token),
        &[
            "live",
            "cloudflare",
            "stackvet.dev",
            "--app",
            "/no/such/folder/for/cv",
        ],
        &answers("flexible"),
    );
    assert_eq!(ran.code, 3, "{}", ran.said);
    assert!(
        ran.calls.is_empty(),
        "Cloudflare was asked before the folder was checked"
    );
    let ran = cv(
        &dir,
        None,
        &["live", "github", "o/r", "--app", "."],
        &answers("flexible"),
    );
    assert_eq!(ran.code, 3, "{}", ran.said);
    assert!(
        // Since backlog 0733's drift, `--app` is GitHub's too: it gets as far as asking for a token.
        !ran.said.contains("does not know") && ran.said.contains("no token in GH_TOKEN"),
        "{}",
        ran.said
    );
}

#[test]
fn with_app_a_plan_in_the_folder_is_compared_with_the_zone_and_adds_no_request() {
    let dir = scratch("drift");
    let app = dir.join("app");
    std::fs::create_dir_all(app.join("infra")).unwrap();
    let plan = serde_json::json!({
        "format_version": "1.2",
        "planned_values": {"root_module": {"resources": [
            {"address": "cloudflare_zone_setting.ssl", "type": "cloudflare_zone_setting", "name": "ssl",
             "values": {"zone_id": "z1", "setting_id": "ssl", "value": "strict"}},
            {"address": "cloudflare_zone_setting.tls", "type": "cloudflare_zone_setting", "name": "tls",
             "values": {"zone_id": "z1", "setting_id": "min_tls_version", "value": "1.2"}}
        ]}},
        "configuration": {"root_module": {"resources": []}}
    });
    std::fs::write(
        app.join("infra/plan.json"),
        serde_json::to_string_pretty(&plan).unwrap(),
    )
    .unwrap();
    let token = user_token();
    let app_arg = app.display().to_string();
    let ran = cv(
        &dir,
        Some(&token),
        &["live", "cloudflare", "stackvet.dev", "--app", &app_arg],
        &answers("flexible"),
    );
    assert_eq!(ran.code, 0, "{}", ran.said);
    assert_eq!(
        ran.calls.len(),
        16,
        "the plan adds no request: {}",
        ran.said
    );
    assert!(
        ran.said
            .contains("Drift against the folder's Terraform plans"),
        "{}",
        ran.said
    );
    assert!(ran.said.contains("cv.cloudflare-drift"), "{}", ran.said);
    let drift = ran.report["live"]["drift"].as_array().unwrap();
    let outcomes: Vec<(&str, &str)> = drift
        .iter()
        .map(|d| {
            (
                d["setting"].as_str().unwrap(),
                d["outcome"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        outcomes,
        [("ssl", "joined"), ("min_tls_version", "join-holds")]
    );
    let findings = ran.report["live"]["evidence"]["findings"].to_string();
    assert!(findings.contains("cv.cloudflare-drift"), "{findings}");
}

/// The four pages of a live report (backlog 0735): a finding to fix, an answer not read listed with what was not
/// examined, every credit in part, and the token on none of them.
#[test]
fn a_live_report_writes_the_four_pages_with_nothing_unread_as_a_pass() {
    let dir = scratch("pages");
    let token = user_token();
    let mut canned = answers("flexible");
    canned
        .as_object_mut()
        .unwrap()
        .remove("/zones/z1/settings/min_tls_version");
    // An answer only the reading names, which no rule assesses: it must still be listed.
    canned
        .as_object_mut()
        .unwrap()
        .remove("/zones/z1/dns_records?proxied=true&per_page=5000");
    let ran = cv(
        &dir,
        Some(&token),
        &["live", "cloudflare", "stackvet.dev"],
        &canned,
    );
    let evidence = &ran.report["live"]["evidence"];
    let findings = evidence["findings"].as_array().unwrap();
    assert!(
        !findings.is_empty(),
        "flexible made no finding: {}",
        ran.said
    );
    let read = |name: &str| {
        std::fs::read_to_string(dir.join("report").join(name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let fix_now = read("fix-now.md");
    for f in findings {
        assert!(fix_now.contains(f["title"].as_str().unwrap()), "{fix_now}");
    }
    let not_examined = read("not-examined.md");
    assert!(not_examined.contains("min_tls_version"), "{not_examined}");
    assert!(
        not_examined.contains("The DNS records (they need Zone > DNS > Read)"),
        "{not_examined}"
    );
    assert!(not_examined.contains("neither a pass nor a failure"));
    let security = read("security.md");
    let credits = security
        .split("## What was checked, in part")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_default();
    assert!(!credits.contains("min_tls_version"), "{credits}");
    assert!(
        credits
            .lines()
            .filter(|l| l.starts_with("- "))
            .all(|l| l.contains("checked in part")),
        "{credits}"
    );
    for name in [
        "report.html",
        "security.md",
        "fix-now.md",
        "not-examined.md",
    ] {
        let text = read(name);
        assert!(!text.contains(&token), "{name} holds the token");
        assert!(
            text.contains("stackvet.dev"),
            "{name} does not name the zone"
        );
        assert!(
            text.contains("cv live"),
            "{name} does not say what wrote it"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
