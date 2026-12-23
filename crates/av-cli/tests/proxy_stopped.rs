//! A call being carried out when `av proxy` is stopped is in the record, and a report says so (23 December 2026). A
//! call was written down only once its answer came, so stopping the pass-through at the right moment, or the
//! computer going down, left no trace of it.

#![cfg(unix)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-proxy-stopped-{test}-{}",
        std::process::id()
    ))
}

fn record_in(state: &Path, app: &Path) -> PathBuf {
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    state
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("proxy-records")
        .join(format!("{}.jsonl", &key[..16]))
}

fn lines(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

fn report(app: &Path, state: &Path) -> String {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap(), "--proxy-record"])
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn a_call_in_flight_when_av_proxy_is_killed_is_in_the_record_and_the_report() {
    let (app, state) = (folder("killed"), folder("killed-state"));
    // A tool server that takes the call and is still carrying it out a few seconds on. `exec`, so nothing of it is
    // left once the sleep ends.
    let mut proxy = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["proxy", "--app", app.to_str().unwrap(), "--"])
        .args(["sh", "-c", "IFS= read -r line; exec sleep 5"])
        .env("XDG_STATE_HOME", &*state)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("av runs");
    let mut to_proxy = proxy.stdin.take().unwrap();
    writeln!(
        to_proxy,
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"delete_branch","arguments":{{"name":"main"}}}}}}"#
    )
    .unwrap();
    to_proxy.flush().unwrap();

    // The asked line is written before the call goes on: wait for it, then stop av proxy the hard way.
    let path = record_in(&state, &app);
    let began = std::time::Instant::now();
    while !lines(&path).iter().any(|l| l["event"] == "asked") {
        assert!(
            began.elapsed() < std::time::Duration::from_secs(20),
            "the setup: no asked line was written: {:?}",
            lines(&path)
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    proxy.kill().unwrap();
    proxy.wait().unwrap();

    let kept = lines(&path);
    assert_eq!(kept.len(), 2, "a start line and the asked line: {kept:?}");
    assert_eq!(kept[1]["tool"], "delete_branch");
    assert!(kept[1].get("answer").is_none(), "{kept:?}");

    let said = report(&app, &state);
    assert!(said.contains("1 call written down"), "{said}");
    assert!(
        said.contains("1 call was asked with no line that says how it was answered"),
        "{said}"
    );
    assert!(said.contains("delete_branch: 1 call"), "{said}");
}

#[test]
fn a_call_answered_is_one_call_in_the_report_though_the_record_holds_two_lines_for_it() {
    let (app, state) = (folder("answered"), folder("answered-state"));
    let mut proxy = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["proxy", "--app", app.to_str().unwrap(), "--"])
        .args([
            "sh",
            "-c",
            r#"IFS= read -r line; printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"content":[]}}'"#,
        ])
        .env("XDG_STATE_HOME", &*state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("av runs");
    writeln!(
        proxy.stdin.take().unwrap(),
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"read_file","arguments":{{}}}}}}"#
    )
    .unwrap();
    assert!(proxy.wait_with_output().unwrap().status.success());

    let kept = lines(&record_in(&state, &app));
    let events: Vec<&str> = kept
        .iter()
        .map(|l| l["event"].as_str().or(l["answer"].as_str()).unwrap_or("?"))
        .collect();
    assert_eq!(events, ["started", "asked", "ok"], "{kept:?}");
    assert_eq!(kept[1]["call"], kept[2]["call"]);

    let said = report(&app, &state);
    assert!(said.contains("1 call written down"), "{said}");
    assert!(said.contains("1 answered"), "{said}");
    assert!(!said.contains("asked with no line"), "{said}");
}
