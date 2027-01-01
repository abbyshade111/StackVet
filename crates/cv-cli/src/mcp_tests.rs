//! `cv mcp` (backlog 0898; ADR-166): what its one tool says of a folder, what it refuses, and what it never does.

use super::*;

pub(super) fn folder(test: &str, files: &[(&str, &str)]) -> sv_frameworks::scratch::Scratch {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-mcp-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    for (path, text) in files {
        let path = root.join("app").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

pub(super) fn server(root: &Path) -> Server {
    Server::new(root, None).expect("a server for the test's own folder")
}

pub(super) fn call(server: &Server, name: &str, args: Value) -> Value {
    let reply = server
        .handle(&json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": name, "arguments": args }
        }))
        .expect("a request with an id is answered");
    assert_eq!(reply["id"], 7, "{reply}");
    reply
}

pub(super) fn text(reply: &Value) -> String {
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text in {reply}"))
        .to_owned()
}

/// Where a tool's answer is in a reply.
pub(super) const TOOL_REPLY: &str = "result";

/// What `configvet_check` says of a folder holding `files`.
pub(super) fn checked_text(test: &str, files: &[(&str, &str)]) -> String {
    let root = folder(test, files);
    let reply = call(&server(&root), TOOL, json!({ "path": "app" }));
    assert_eq!(reply[TOOL_REPLY]["isError"], false, "{reply}");
    text(&reply)
}

/// A Dockerfile with no `USER`: `cv check` finds that the container runs as root.
pub(super) const ROOT_IMAGE: (&str, &str) = (
    "Dockerfile",
    "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nCMD [\"node\", \"index.js\"]\n",
);

/// Every file and folder below `dir`, with each file's bytes: what "it wrote nothing" is held to.
fn everything(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut out = Vec::new();
    let mut left = vec![dir.to_path_buf()];
    while let Some(next) = left.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.push((path.clone(), None));
                left.push(path);
            } else {
                out.push((path.clone(), Some(std::fs::read(&path).unwrap())));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_check_says_what_needs_attention_and_what_it_did_not_do_and_writes_nothing() {
    let root = folder("finds", &[ROOT_IMAGE]);
    let before = everything(&root);
    assert_eq!(before.len(), 2, "the setup: an app folder and one file");
    let reply = call(&server(&root), TOOL, json!({ "path": "app" }));
    let said = text(&reply);
    assert_eq!(reply["result"]["isError"], false, "{said}");
    assert!(said.contains("Needs attention (1):"), "{said}");
    assert!(said.contains("cv.container-root"), "{said}");
    assert!(said.contains("What to do: Add `USER`"), "{said}");
    // What it did not do is said every time, never left to be assumed.
    for not_done in [
        "hadolint, Checkov, Trivy, and kube-linter were not run",
        "opens no network connection",
        "No report was written",
        "Do not tell the person the deployment is secure",
    ] {
        assert!(said.contains(not_done), "{not_done}: {said}");
    }
    let counts = &reply["result"]["structuredContent"];
    assert_eq!(counts["needAttention"], 1, "{counts}");
    assert_eq!(counts["filesRead"], 1, "{counts}");
    assert_eq!(counts["outsideToolsRun"], false, "{counts}");
    assert_eq!(counts["reportWritten"], false, "{counts}");
    // Nothing was written: no report folder, and no file changed.
    assert_eq!(everything(&root), before);
}

#[test]
fn a_folder_with_no_deployment_file_is_not_a_pass() {
    let root = folder("empty", &[("README.md", "An app.\n")]);
    let reply = call(&server(&root), TOOL, json!({ "path": "app" }));
    let said = text(&reply);
    assert!(
        said.contains("That is not a pass: nothing was looked at"),
        "{said}"
    );
    assert!(!said.contains("Needs attention: nothing"), "{said}");
    assert_eq!(reply["result"]["structuredContent"]["filesRead"], 0);
}

#[test]
fn with_no_path_the_folder_the_server_was_started_for_is_checked() {
    let root = folder("no-path", &[ROOT_IMAGE]);
    let said = text(&call(&server(&root), TOOL, json!({})));
    // The Dockerfile is found one folder down, and named by its path from the root.
    assert!(said.contains("app/Dockerfile"), "{said}");
    assert!(said.contains("Needs attention (1):"), "{said}");
}

#[test]
fn a_path_outside_the_root_and_one_that_is_not_there_get_the_same_refusal() {
    let root = folder("outside", &[ROOT_IMAGE]);
    let server = server(&root);
    let refusal = |path: &str| {
        let reply = call(&server, TOOL, json!({ "path": path }));
        assert_eq!(reply["result"]["isError"], true, "{path}: {reply}");
        // What follows the path asked for, which is the only part that may differ, apart from the tags: they are named
        // afresh for each answer.
        let (tag, body) = super::fence_tests::taken_apart(&text(&reply));
        let asked = format!("<{tag}>{path}</{tag}>");
        let rest = body
            .strip_prefix(&asked)
            .unwrap_or_else(|| panic!("{body}"));
        rest.replace(&tag, "app-text")
    };
    let outside = refusal("..");
    assert!(outside.contains("is not a folder inside"), "{outside}");
    assert_eq!(refusal("../.."), outside);
    assert_eq!(refusal("no-such-folder"), outside);
    assert_eq!(refusal("/"), outside);
    assert_eq!(refusal("app/../.."), outside);
}

#[cfg(unix)]
#[test]
fn a_link_that_leaves_the_root_is_refused_and_a_linked_manifest_is_not_read() {
    let root = folder("links", &[ROOT_IMAGE]);
    let elsewhere = folder("links-elsewhere", &[ROOT_IMAGE]);
    std::fs::write(
        elsewhere.join("stackvet.toml"),
        "[repository]\nnot-the-app = [\"x\"]\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(elsewhere.join("app"), root.join("out")).unwrap();
    let server = server(&root);
    // The setup: the link is there, and leads to a folder that would be checked if it were followed.
    assert!(root.join("out").join("Dockerfile").is_file());
    let reply = call(&server, TOOL, json!({ "path": "out" }));
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert!(text(&reply).contains("is not a folder inside"), "{reply}");

    std::os::unix::fs::symlink(
        elsewhere.join("stackvet.toml"),
        root.join("app").join("stackvet.toml"),
    )
    .unwrap();
    let reply = call(&server, TOOL, json!({ "path": "app" }));
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    let said = text(&reply);
    let (tag, body) = super::fence_tests::taken_apart(&said);
    let says = format!("stackvet.toml in <{tag}>app</{tag}> is a link");
    assert!(body.contains(&says), "{said}");
    assert!(said.contains("nothing was checked"), "{said}");
}

#[test]
fn an_argument_it_does_not_know_is_refused_never_passed_over() {
    let root = folder("arguments", &[ROOT_IMAGE]);
    let server = server(&root);
    for args in [
        json!({ "path": "app", "tools": true }),
        json!({ "live": "github" }),
        json!({ "path": "app", "out": "report" }),
    ] {
        let reply = call(&server, TOOL, args.clone());
        assert_eq!(reply["result"]["isError"], true, "{args}: {reply}");
        let said = text(&reply);
        assert!(said.contains("takes `path` and nothing else"), "{said}");
        assert!(!said.contains("Needs attention"), "{said}");
    }
    for args in [json!("app"), json!(["app"]), json!({ "path": 3 })] {
        let reply = call(&server, TOOL, args.clone());
        assert_eq!(reply["result"]["isError"], true, "{args}: {reply}");
    }
}

#[test]
fn there_is_one_tool_and_it_says_it_only_reads() {
    let listed = tools();
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), 1, "{listed:?}");
    assert_eq!(listed[0]["name"], TOOL);
    assert_eq!(listed[0]["annotations"]["readOnlyHint"], true);
    assert_eq!(listed[0]["annotations"]["openWorldHint"], false);
    let properties = listed[0]["inputSchema"]["properties"].as_object().unwrap();
    assert_eq!(properties.keys().collect::<Vec<_>>(), ["path"]);

    let root = folder("one-tool", &[ROOT_IMAGE]);
    let server = server(&root);
    // A tool it does not have is a protocol error, and the name is cut to a plain one before it is said back.
    for name in [
        "configvet_live",
        "cv_live",
        "configvet_write_report",
        "stackvet_check",
    ] {
        let reply = call(&server, name, json!({ "path": "app" }));
        assert_eq!(reply["error"]["code"], -32602, "{name}: {reply}");
    }
    let reply = call(&server, "x<script>\n", json!({}));
    assert_eq!(reply["error"]["message"], "there is no tool called xscript");
}

#[test]
fn the_protocol_is_answered_as_sv_answers_it() {
    let root = folder("protocol", &[ROOT_IMAGE]);
    let server = server(&root);
    let ask = |message: Value| server.handle(&message);
    let opened = ask(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-03-26" }
    }))
    .unwrap();
    assert_eq!(opened["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(opened["result"]["serverInfo"]["name"], SERVER_NAME);
    assert_eq!(opened["result"]["instructions"], INSTRUCTIONS);
    assert_eq!(
        opened["result"]["capabilities"],
        json!({ "tools": { "listChanged": false } })
    );
    // A version it does not speak gets the newest it does.
    let newest = ask(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "1999-01-01" }
    }))
    .unwrap();
    assert_eq!(newest["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
    assert_eq!(
        ask(json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" })).unwrap()["result"],
        json!({})
    );
    // A notification is never answered, known or not.
    assert!(ask(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    assert!(ask(json!({ "jsonrpc": "2.0", "method": "tools/call" })).is_none());
    // What it does not do is "no such method", not silence: resources, prompts, and anything else.
    for method in ["resources/list", "prompts/list", "server/discover", "live"] {
        let reply = ask(json!({ "jsonrpc": "2.0", "id": 2, "method": method })).unwrap();
        assert_eq!(reply["error"]["code"], -32601, "{method}: {reply}");
    }
    for (bad, code) in [
        (
            json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]),
            -32600,
        ),
        (json!("ping"), -32600),
        (
            json!({ "jsonrpc": "2.0", "id": {}, "method": "ping" }),
            -32600,
        ),
        (
            json!({ "jsonrpc": "1.0", "id": 1, "method": "ping" }),
            -32600,
        ),
        (json!({ "jsonrpc": "2.0", "id": 1 }), -32600),
    ] {
        let reply = ask(bad.clone()).unwrap();
        assert_eq!(reply["error"]["code"], code, "{bad}: {reply}");
    }
    let reply: Value = serde_json::from_str(&server.handle_line("{not json").unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], -32700, "{reply}");
}

#[test]
fn a_line_too_long_or_not_text_is_answered_and_the_server_goes_on() {
    let root = folder("serve", &[ROOT_IMAGE]);
    let server = server(&root);
    let mut input = Vec::new();
    input.extend_from_slice(&vec![b'x'; MAX_REQUEST_BYTES + 1]);
    input.push(b'\n');
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    input.extend_from_slice(b"\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"ping\"}\n");
    let mut output = Vec::new();
    serve(&server, &input[..], &mut output).unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).expect("every line written is one JSON message"))
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0]["error"]["code"], -32600);
    assert_eq!(lines[1]["error"]["code"], -32700);
    assert_eq!(lines[2]["id"], 5);
}

#[test]
fn a_root_too_wide_to_serve_is_refused() {
    let root = folder("wide", &[ROOT_IMAGE]);
    let canonical = sv_frameworks::paths::canonical(&root).unwrap();
    // The setup: the same folder is served when it is not the home folder.
    assert!(Server::new(&root, None).is_ok());
    let why = Server::new(&root, Some(&canonical)).err().expect("refused");
    assert!(why.contains("cv mcp will not serve"), "{why}");
    assert!(why.contains("your whole home folder"), "{why}");
    let why = Server::new(&root, Some(&canonical.join("me")))
        .err()
        .expect("refused");
    assert!(why.contains("it holds your home folder"), "{why}");
    assert!(Server::new(Path::new("/"), None).is_err());
    assert!(Server::new(&root.join("no-such-folder"), None).is_err());
}

#[test]
fn past_the_most_shown_the_rest_are_counted_and_said_not_to_be_shown() {
    let files: Vec<(String, &str)> = (0..MOST_SHOWN + 3)
        .map(|n| (format!("svc{n}/Dockerfile"), ROOT_IMAGE.1))
        .collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let root = folder("many", &files);
    let reply = call(&server(&root), TOOL, json!({ "path": "app" }));
    let said = text(&reply);
    let all = MOST_SHOWN + 3;
    assert_eq!(reply["result"]["structuredContent"]["needAttention"], all);
    assert!(
        said.contains(&format!("Needs attention ({all}):")),
        "{said}"
    );
    assert!(said.contains(&format!("\n{MOST_SHOWN}. ")), "{said}");
    assert!(!said.contains(&format!("\n{}. ", MOST_SHOWN + 1)), "{said}");
    assert!(
        said.contains("3 more need attention and are not shown here"),
        "{said}"
    );
}

#[test]
fn the_server_names_no_live_client_no_outside_tool_and_no_way_to_write() {
    // The fence, held to the source: `cv live` and the outside tools are in other files of this crate, and this one
    // reaches neither, starts no program, and writes no file.
    let source = include_str!("mcp.rs");
    let code: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for never in [
        "cv_live",
        "super::live",
        "live::",
        "super::tools",
        "tools::run",
        "Command",
        "write_report",
        "fs::write",
        "File::create",
        "create_dir",
        "TcpStream",
        "curl",
    ] {
        assert!(!code.contains(never), "src/mcp.rs names {never}");
    }
    // The setup: the same search finds what the file does name.
    assert!(code.contains("fs::symlink_metadata"));
}
