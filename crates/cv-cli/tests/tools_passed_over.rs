//! What Checkov and kube-linter pass over is said in `cv check`, though each exits as if it had read it all (backlog 1040).
//! Where they are installed, this holds the real ones to what Checkov 3.4.6 and kube-linter 0.8.3 were measured to do on 30
//! December 2026. What `cv` makes of each one's list is held on any computer by `src/read_lists_tests.rs`. Unix only: a link
//! to each tool is the only one on the PATH.

#![cfg(unix)]

use std::process::Command;

fn pod(name: &str, image: &str) -> String {
    format!(
        "apiVersion: v1\nkind: Pod\nmetadata:\n  name: {name}\nspec:\n  containers:\n  - name: a\n    image: {image}\n"
    )
}

/// Ordinary objects, one of each of these kinds, some of which neither tool has a check for.
const USUAL: &str = include_str!("tools_passed_over/usual.yaml");

/// The tool's line in the report of `cv check` over these files, with the exit code under `--fail-on not-assessed`, or
/// `None` where the tool is not installed.
fn line(
    tool: &str,
    asked: &str,
    test: &str,
    files: &[(&str, &str)],
) -> Option<(serde_json::Value, i32)> {
    let real = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(tool))
        .find(|at| {
            Command::new(at)
                .arg(asked)
                .output()
                .is_ok_and(|o| o.status.success())
        });
    let Some(real) = real else {
        println!("{tool} is not installed here, so this test was not run");
        return None;
    };
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-passed-over-{test}-{tool}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::os::unix::fs::symlink(real, root.join("bin").join(tool)).unwrap();
    for (path, text) in files {
        let path = root.join("app").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", ".", "--fail-on", "not-assessed", "--out"])
        .arg(root.join("report"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .output()
        .unwrap();
    let report = std::fs::read_to_string(root.join("report/report.json"))
        .unwrap_or_else(|e| panic!("no report: {e}; {}", String::from_utf8_lossy(&ran.stderr)));
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let line = report["outside_tools"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == tool)
        .cloned()
        .unwrap();
    Some((line, ran.status.code().unwrap()))
}

const TOOLS: [(&str, &str); 2] = [("checkov", "--version"), ("kube-linter", "version")];

#[test]
fn a_manifest_each_real_tool_passes_over_is_named() {
    let good = pod("good", "nginx:latest");
    let bare = pod("bare", "{{ .x }}");
    let mixed = format!("{}---\n{}", pod("one", "nginx:latest"), bare);
    // Read as it stands by `cv` and kube-linter: Checkov takes the words in the comment for a Helm template's.
    let comment = format!("# was {{{{ .Values.image }}}}\n{good}");
    let files = [
        ("k8s/good.yaml", good.as_str()),
        ("k8s/bare.yaml", bare.as_str()),
        ("k8s/mixed.yaml", mixed.as_str()),
        ("k8s/comment.yaml", comment.as_str()),
    ];
    for (tool, asked) in TOOLS {
        let Some((line, code)) = line(tool, asked, "named", &files) else {
            continue;
        };
        assert_eq!(line["status"], "ran in part", "{line}");
        assert_eq!(code, 2, "a pipeline that asks is told: {line}");
        assert!(
            line["findings"].as_u64() > Some(0),
            "the setup: it looked at the good one: {line}"
        );
        let said = line["said"].to_string();
        let left_out = match tool {
            "checkov" => "result: k8s/bare.yaml, k8s/comment.yaml, k8s/mixed.yaml\"",
            _ => "result: k8s/bare.yaml, k8s/mixed.yaml (1 of its 2 objects)\"",
        };
        assert!(said.contains(left_out), "just these, as measured: {said}");
    }
}

#[test]
fn each_real_tool_over_ordinary_objects_ran_whole() {
    let files = [
        ("k8s/usual.yaml", USUAL),
        ("a b/g%d,é.yaml", &pod("odd", "nginx:latest")),
        (
            "Dockerfile",
            "FROM ubuntu:24.04\nHEALTHCHECK CMD ls\nUSER nobody\n",
        ),
    ];
    for (tool, asked) in TOOLS {
        let Some((line, _)) = line(tool, asked, "whole", &files) else {
            continue;
        };
        assert_eq!(line["status"], "ran", "{line}");
        assert!(line["findings"].as_u64() > Some(0), "{line}");
    }
}

/// With no object it could load, kube-linter writes neither its findings nor its list.
#[test]
fn a_real_tool_that_read_nothing_is_not_a_clean_run() {
    let bare = pod("bare", "{{ .x }}");
    for (tool, asked) in TOOLS {
        let Some((line, code)) = line(tool, asked, "nothing", &[("k.yaml", &bare)]) else {
            continue;
        };
        assert_ne!(line["status"], "ran", "{line}");
        assert_eq!(code, 2, "{line}");
    }
}
