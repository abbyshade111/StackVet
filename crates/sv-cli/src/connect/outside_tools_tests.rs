//! The folder of rules as Docker is given it, on each system (backlog 1015, ADR-182). The program itself is run in
//! `crates/sv-cli/tests/connect_tools.rs`.

use super::*;
use crate::connect::{Runner, Tool, block};

#[test]
fn a_full_path_is_taken_without_its_trailing_slash_and_a_drive_only_on_windows() {
    for windows in [false, true] {
        assert_eq!(
            check_path_on("/home/a/semgrep-rules/", windows).unwrap(),
            "/home/a/semgrep-rules"
        );
    }
    let drive = r"C:\Users\a\semgrep-rules";
    assert_eq!(check_path_on(drive, true).unwrap(), drive);
    assert!(check_path_on(drive, false).is_err());
}

#[test]
fn a_path_docker_would_read_as_something_else_is_refused() {
    for windows in [false, true] {
        for rules in [
            "semgrep-rules",
            "~/semgrep-rules",
            "",
            "/",
            "/home/a/rules:/etc",
            "/home/a/one,two",
        ] {
            assert!(check_path_on(rules, windows).is_err(), "{rules:?}");
        }
    }
    assert!(check_path_on(r"C:\Users\a:b", true).is_err());
}

#[test]
fn on_windows_the_folder_is_mounted_by_its_own_path_and_the_tools_are_turned_on() {
    let runner = Runner::Docker {
        docker: r"C:\Program Files\Docker\docker.exe".to_owned(),
        user: None,
        keys: None,
        notes: None,
        image: sv_frameworks::names::TOOLS_IMAGE.to_owned(),
        rules: Some(r"C:\Users\a\semgrep-rules".to_owned()),
    };
    let (_, args) =
        crate::connect::command_and_args_on(&runner, Path::new(r"C:\Users\a\app"), true);
    assert!(
        args.contains(&r"C:\Users\a\semgrep-rules:/semgrep-rules:ro".to_owned()),
        "{args:?}"
    );
    assert_eq!(args.last().map(String::as_str), Some("--tools"));
    // And in a tool's own format, the same.
    let block = block(Tool::VsCode, &runner, Path::new("/home/a/app")).to_string();
    assert!(block.contains("\"--tools\"]"), "{block}");
}
