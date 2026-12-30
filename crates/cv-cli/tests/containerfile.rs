//! `cv check` reads a `Containerfile`, the name Podman and Buildah look for first, as it reads a Dockerfile (backlog
//! 1041), and says which outside tool did not. Until 29 December 2026 it read none and did not say so.

use std::path::Path;
use std::process::Command;

const ROOT: &str = "FROM ubuntu:latest\nUSER root\n";

fn app(name: &str, files: &[(&str, &str)]) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::new(format!("cv-containerfile-{name}"));
    for (file, text) in files {
        let path = root.join("app").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

/// What was printed, and `report.json`.
fn check(root: &Path, more: &[&str]) -> (String, serde_json::Value) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", "."])
        .args(more)
        .arg("--out")
        .arg(root.join("report"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let report = std::fs::read_to_string(root.join("report/report.json"))
        .unwrap_or_else(|e| panic!("no report.json ({e}): {said}"));
    (said, serde_json::from_str(&report).unwrap())
}

/// The files `cv`'s own rule found a root user in.
fn found_root(report: &serde_json::Value) -> Vec<String> {
    let mut files: Vec<String> = report["checked"]["assessed"]
        .as_array()
        .unwrap_or_else(|| panic!("the report lists what was assessed: {report}"))
        .iter()
        .filter(|a| a["rule_id"] == "cv.container-root" && a["outcome"] == "set-unsafe")
        .map(|a| a["at"]["file"].as_str().unwrap().to_owned())
        .collect();
    files.sort();
    files
}

#[test]
fn every_name_is_read_and_what_only_looks_like_one_is_not() {
    let root = app(
        "names",
        &[
            ("Containerfile", ROOT),
            ("a/Containerfile.prod", ROOT),
            ("b/api.Containerfile", ROOT),
            ("c/Dockerfile-prod", ROOT),
            ("d/Dockerfile", ROOT),
            // None of these is one, and none is worth a word.
            ("e/Dockerfile.dockerignore", "node_modules\n"),
            ("e/dockerfile-lint", "#!/bin/sh\nexit 0\n"),
            ("e/dockerfile_parser.py", "FROM = 1\n"),
        ],
    );
    let (said, report) = check(&root, &["--no-tools"]);
    assert_eq!(
        found_root(&report),
        [
            "Containerfile",
            "a/Containerfile.prod",
            "b/api.Containerfile",
            "c/Dockerfile-prod",
            "d/Dockerfile"
        ],
        "{said}"
    );
    let report = report.to_string();
    for other in ["dockerignore", "dockerfile-lint", "dockerfile_parser"] {
        assert!(
            !report.contains(other) && !said.contains(other),
            "{other}: {said}"
        );
    }
}

/// Podman builds a service whose folder has only a `Containerfile` from it; Docker would refuse to.
#[test]
fn a_compose_service_is_built_from_the_containerfile_only_when_there_is_no_dockerfile() {
    let compose = "services:\n  web:\n    build: ./web\n";
    let safe = "FROM ubuntu:24.04\nUSER 1000\n";
    let units = |files: &[(&str, &str)], name: &str| {
        let root = app(name, files);
        let (said, report) = check(&root, &["--no-tools"]);
        (said, found_root(&report))
    };
    // The service speaks for its file: one finding, at the line that says it, and none of a build that was not read.
    let (said, found) = units(
        &[("compose.yaml", compose), ("web/Containerfile", ROOT)],
        "compose-only",
    );
    assert_eq!(found, ["web/Containerfile"], "{said}");
    assert!(
        said.contains("compose service `web`"),
        "it is the service's: {said}"
    );
    assert!(
        !said.contains("web/Dockerfile"),
        "it is not looked for: {said}"
    );
    // With both, the service's is the `Dockerfile`, and the other is still judged for itself.
    let root = app(
        "compose-both",
        &[
            ("compose.yaml", compose),
            ("web/Containerfile", ROOT),
            ("web/Dockerfile", safe),
        ],
    );
    let (said, report) = check(&root, &["--no-tools"]);
    assert_eq!(found_root(&report), ["web/Containerfile"], "{said}");
    let service = report["checked"]["assessed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| {
            a["rule_id"] == "cv.container-root"
                && a["unit"].as_str().unwrap().starts_with("compose service")
        })
        .unwrap_or_else(|| panic!("{said}"));
    assert_eq!(service["outcome"], "set-safe", "{service}");
    assert_eq!(service["at"]["file"], "web/Dockerfile", "{service}");
    // A service that names its file is taken at its word, there or not.
    let (said, _) = units(
        &[
            (
                "compose.yaml",
                "services:\n  web:\n    build: {context: ./web, dockerfile: Dockerfile}\n",
            ),
            ("web/Containerfile", safe),
        ],
        "compose-named",
    );
    assert!(said.contains("web/Dockerfile"), "it was not read: {said}");
}

/// A service that writes its Dockerfile inside the compose file is built from neither file beside it, and is credited
/// with nothing of theirs.
#[test]
fn a_dockerfile_written_inside_the_compose_file_is_not_taken_for_one_beside_it() {
    let compose = "services:\n  web:\n    build:\n      context: ./web\n      dockerfile_inline: |\n        FROM ubuntu\n        USER root\n";
    for beside in ["web/Dockerfile", "web/Containerfile"] {
        let root = app(
            "inline",
            &[
                ("compose.yaml", compose),
                (beside, "FROM ubuntu:24.04\nUSER 1000\n"),
            ],
        );
        let (said, report) = check(&root, &["--no-tools"]);
        let users: Vec<(&str, &str)> = report["checked"]["assessed"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["rule_id"] == "cv.container-root")
            .map(|a| (a["unit"].as_str().unwrap(), a["outcome"].as_str().unwrap()))
            .collect();
        let image = format!("the image built from {beside}");
        assert_eq!(
            users,
            [
                (image.as_str(), "set-safe"),
                ("compose service `web` in compose.yaml", "unknown")
            ],
            "{said}"
        );
        assert!(
            report
                .to_string()
                .contains("built from the text of its `dockerfile_inline`"),
            "{report}"
        );
    }
}

/// `cv` follows no link, so a `Dockerfile` that is one was not read; the `Containerfile` beside it is not what Docker
/// would build from, and must not stand in for it.
#[cfg(unix)]
#[test]
fn a_dockerfile_that_is_a_link_is_not_swapped_for_the_containerfile() {
    let root = app(
        "linked",
        &[
            ("compose.yaml", "services:\n  web:\n    build: ./web\n"),
            ("web/Containerfile", "FROM ubuntu:24.04\nUSER 1000\n"),
            ("elsewhere.txt", ROOT),
        ],
    );
    std::os::unix::fs::symlink("../elsewhere.txt", root.join("app/web/Dockerfile")).unwrap();
    let (said, report) = check(&root, &["--no-tools"]);
    let service = report["checked"]["assessed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| {
            a["rule_id"] == "cv.container-root"
                && a["unit"].as_str().unwrap().starts_with("compose service")
        })
        .unwrap_or_else(|| panic!("{said}"));
    assert_eq!(service["outcome"], "unknown", "{service}");
    assert!(
        service["why"].as_str().unwrap().contains("web/Dockerfile"),
        "{service}"
    );
}

#[test]
fn the_real_checkov_passes_over_a_containerfile_and_cv_says_so() {
    if !Command::new("checkov")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        println!("Checkov is not installed here, so this test was not run");
        return;
    }
    let root = app(
        "checkov",
        &[("Containerfile", ROOT), ("web/Dockerfile", ROOT)],
    );
    let (_, report) = check(&root, &[]);
    let line = report["outside_tools"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "checkov")
        .unwrap();
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["said"]
            .to_string()
            .contains("at these: Containerfile\""),
        "{line}"
    );
    let by_checkov: Vec<&str> = report["outside_tools"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["rule_id"].as_str().unwrap().starts_with("checkov."))
        .map(|f| f["location"]["file"].as_str().unwrap())
        .collect();
    assert!(
        !by_checkov.is_empty() && by_checkov.iter().all(|f| *f == "web/Dockerfile"),
        "Checkov reads a Containerfile now; measure again: {by_checkov:?}"
    );
}
