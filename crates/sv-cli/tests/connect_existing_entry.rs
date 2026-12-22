//! `sv connect` reads the `stackvet` entry already in the tool's settings file in the folder, and says on standard
//! error what pasting the printed block over it would drop (backlog 0833). It still writes nothing.

use std::path::Path;
use std::process::Output;

fn sv(folder: &Path, args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(folder)
        .args(args)
        .env("SV_CONNECT_IN_CONTAINER", "1")
        .output()
        .expect("sv runs")
}

fn told(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

const DOCKER: &str = "/usr/local/bin/docker";

#[test]
fn an_entry_wrapped_in_av_proxy_with_a_mount_and_a_variable_is_named_and_left_as_it_was() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-existing-{}",
        std::process::id()
    ));
    let there = serde_json::json!({
        "mcpServers": { "stackvet": {
            "command": "/opt/homebrew/bin/av",
            "args": ["proxy", "--", DOCKER, "run", "--rm", "-i",
                     "-v", "/Users/me/.local/state/stackvet/loop-notes:/sv-state/stackvet/loop-notes",
                     "-e", "XDG_STATE_HOME=/sv-state", "ghcr.io/abbyshade111/stackvet-sv", "mcp"],
        } }
    });
    let text = serde_json::to_string_pretty(&there).unwrap();
    std::fs::write(dir.join(".mcp.json"), &text).unwrap();
    let said = told(&sv(&dir, &["connect", "claude", "--docker", DOCKER]));
    assert!(
        said.contains(".mcp.json in the app's folder already has a `stackvet` entry"),
        "{said}"
    );
    assert!(said.contains("its `av proxy` wrapping"), "{said}");
    assert!(
        said.contains(
            "the mount `/Users/me/.local/state/stackvet/loop-notes:/sv-state/stackvet/loop-notes`"
        ),
        "{said}"
    );
    assert!(
        said.contains("the environment variable `XDG_STATE_HOME`"),
        "{said}"
    );
    assert!(said.contains("sv wrote nothing"), "{said}");
    assert_eq!(
        std::fs::read_to_string(dir.join(".mcp.json")).unwrap(),
        text,
        "the file is left as it was"
    );
}

#[test]
fn an_entry_the_block_keeps_whole_or_no_entry_at_all_says_nothing_more() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-same-{}",
        std::process::id()
    ));
    let quiet = |dir: &Path| {
        !told(&sv(dir, &["connect", "claude", "--docker", DOCKER]))
            .contains("already has a `stackvet` entry")
    };
    assert!(quiet(&dir), "no settings file");
    let printed = sv(&dir, &["connect", "claude", "--docker", DOCKER]).stdout;
    std::fs::write(dir.join(".mcp.json"), &printed).unwrap();
    assert!(quiet(&dir), "the same entry as printed");
    std::fs::write(
        dir.join(".mcp.json"),
        r#"{"mcpServers": {"other": {"command": "x"}}}"#,
    )
    .unwrap();
    assert!(quiet(&dir), "another server only");
}

#[test]
fn a_settings_file_that_is_not_plain_json_is_said_to_need_a_look() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-jsonc-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join(".vscode")).unwrap();
    std::fs::write(dir.join(".vscode/mcp.json"), "// mine\n{\"servers\": {}}\n").unwrap();
    let said = told(&sv(&dir, &["connect", "vscode", "--docker", DOCKER]));
    assert!(
        said.contains(".vscode/mcp.json in the app's folder could not be read as plain JSON"),
        "{said}"
    );
}
