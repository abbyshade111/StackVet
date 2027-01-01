//! `cv mcp` as an AI coding tool starts it (backlog 0898; ADR-166): requests in on standard input, one JSON message
//! out per line and nothing else, and what the server says of itself on standard error.

use std::io::Write;
use std::process::Stdio;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-mcp-bin-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        root.join("app").join("Dockerfile"),
        "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    root
}

/// Runs `cv` with `args`, gives it `input`, and returns its exit code and what it wrote.
fn cv(args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cv starts");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_session_is_answered_one_json_message_a_line_and_nothing_else_is_on_standard_output() {
    let root = folder("session");
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"configvet_check","arguments":{"path":"app"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"configvet_check","arguments":{"path":".."}}}"#,
        "\n",
    );
    let (code, out, err) = cv(&["mcp", "--root", root.to_str().unwrap()], input);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("cv mcp: serving"), "{err}");
    assert!(err.contains("paths outside it are refused"), "{err}");
    let lines: Vec<serde_json::Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("not JSON: {line}")))
        .collect();
    // Four requests carried an id; the notification is not answered.
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "configvet");
    // The whole name of the build, its commit with it (ADR-198).
    assert_eq!(
        lines[0]["result"]["serverInfo"]["version"],
        env!("CV_VERSION")
    );
    assert_eq!(lines[1]["result"]["tools"][0]["name"], "configvet_check");
    let checked = &lines[2]["result"];
    assert_eq!(checked["isError"], false, "{checked}");
    let said = checked["content"][0]["text"].as_str().unwrap();
    assert!(said.contains("cv.container-root"), "{said}");
    assert_eq!(lines[3]["result"]["isError"], true, "{}", lines[3]);
    // Nothing was written into the folder: the one file it was given is all that is there.
    let held: Vec<_> = std::fs::read_dir(root.join("app"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(held, ["Dockerfile"]);
}

#[test]
fn an_option_it_does_not_know_and_a_folder_that_is_not_there_stop_it_before_it_serves() {
    let root = folder("options");
    for args in [
        &["mcp", "--live"][..],
        &["mcp", "--tools"][..],
        &["mcp", "--root"][..],
        &["mcp", "--root", "/no/such/folder/anywhere"][..],
        &["mcp", "--root", "/"][..],
        &["mcp", root.to_str().unwrap()][..],
    ] {
        let (code, out, err) = cv(args, "");
        assert_eq!(code, 3, "{args:?}: {err}");
        assert!(out.is_empty(), "{args:?} wrote to standard output: {out}");
        assert!(err.starts_with("cv: "), "{args:?}: {err}");
    }
}

#[test]
fn the_usage_says_what_it_does_not_do() {
    let (code, out, _) = cv(&["mcp", "--help"], "");
    assert_eq!(code, 0);
    for said in [
        "cv mcp [--root <folder>]",
        "writes nothing",
        "opens no network\nconnection",
        "cannot run cv live",
    ] {
        assert!(out.contains(said), "{said}: {out}");
    }
    let (_, whole, _) = cv(&["--help"], "");
    assert!(whole.contains("cv mcp [--root <folder>]"), "{whole}");
}
