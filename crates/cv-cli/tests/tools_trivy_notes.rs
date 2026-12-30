//! A comment that hides what Trivy finds makes its run partial in `cv check`, and names the file (backlog 1034). A
//! stand-in `trivy`, first on the PATH, makes a clean report whatever it reads, so the guard runs on any computer; where
//! Trivy itself is installed, the last test holds the real one to what Trivy 0.74.0 was measured to do on 29 December
//! 2026. Unix only: the stand-in is a shell script.

#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

/// An image tagged `latest`, which is Trivy's DS-0001.
const DOCKERFILE: &str = "FROM ubuntu:latest\nUSER nobody\n";

/// Says it read every file it was given, then writes a report with no results, each to the file after `-o`.
const STAND_IN: &str = r#"#!/bin/sh
case "$1" in --version) echo "Version: 0.74.0"; exit 0 ;; esac
step="$1"
out=""
last=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then out="$2"; fi
  last="$1"
  shift
done
if [ "$step" = config ]; then
  names=$(cd "$last" && find . -type f | sed 's|^\./||; s|.*|{"Target":"&","Type":"dockerfile"}|' | paste -sd, -)
  echo '{"SchemaVersion":2,"Results":['"$names"']}' > "$out"
  exit 0
fi
echo '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Trivy","version":"0.74.0","rules":[]}},"results":[]}]}' > "$out"
"#;

struct App {
    root: sv_frameworks::scratch::Scratch,
}

impl App {
    fn new(test: &str, files: &[(&str, &str)]) -> App {
        let root = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-trivy-notes-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let app = App { root };
        for (path, text) in files {
            app.write(path, text);
        }
        app
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join("app").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// `cv check` with the stand-in as the only outside tool.
    fn with_the_stand_in(&self) -> serde_json::Value {
        let bin = self.root.join("bin");
        sv_check::test_support::executable(&bin.join("trivy"), STAND_IN);
        self.check(&format!("{}:/usr/bin:/bin", bin.display()))
    }

    fn check(&self, path: &str) -> serde_json::Value {
        let out: PathBuf = self.root.join("report");
        let _ = std::fs::remove_dir_all(&out);
        let mut command = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
        command
            .current_dir(self.root.join("app"))
            .args(["check", "."])
            .arg("--out")
            .arg(&out)
            .env("PATH", path);
        let ran = command.output().unwrap();
        let report = std::fs::read_to_string(out.join("report.json"))
            .unwrap_or_else(|e| panic!("no report: {e}; {}", String::from_utf8_lossy(&ran.stderr)));
        serde_json::from_str(&report).unwrap()
    }
}

fn trivy(report: &serde_json::Value) -> &serde_json::Value {
    report["outside_tools"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "trivy")
        .unwrap_or_else(|| panic!("Trivy is in the report: {report}"))
}

/// Trivy reads `.tf` files, and `cv` gives it none (backlog 1039). Its run over what it was given is whole, and beside it
/// is said what it did not look at.
#[test]
fn a_terraform_file_it_was_not_given_is_said_beside_its_run() {
    let app = App::new("terraform", &[("web/Dockerfile", DOCKERFILE)]);
    let report = app.with_the_stand_in();
    assert_eq!(
        trivy(&report)["status"],
        "ran",
        "the setup: {}",
        trivy(&report)
    );
    app.write("infra/main.tf", "resource \"aws_s3_bucket\" \"a\" {}\n");
    let report = app.with_the_stand_in();
    let trivy = trivy(&report);
    assert_eq!(trivy["status"], "ran", "{trivy}");
    assert!(
        trivy["said"][0]
            .as_str()
            .unwrap()
            .contains("cv does not give Trivy Terraform's own files"),
        "{trivy}"
    );
}

#[test]
fn a_comment_that_can_hide_a_finding_makes_the_run_partial_and_its_place_is_named() {
    let app = App::new("commented", &[("web/Dockerfile", DOCKERFILE)]);
    // The setup: the stand-in ran, and with no comment its run is whole.
    let report = app.with_the_stand_in();
    assert_eq!(trivy(&report)["status"], "ran", "{}", trivy(&report));
    for comment in [
        "#trivy:ignore:DS-0001 the-app-s-own-words",
        // Made to be missed by a search for `trivy:ignore`: Trivy takes the pieces in any order.
        "#trivy:exp:2030-01-01:ignore:DS-0001 the-app-s-own-words",
        "#tfsec:ignore:DS-0001 the-app-s-own-words",
    ] {
        app.write("web/Dockerfile", &format!("{comment}\n{DOCKERFILE}"));
        let report = app.with_the_stand_in();
        let line = trivy(&report);
        assert_eq!(line["status"], "ran in part", "{comment}: {line}");
        let said = line["said"].to_string();
        assert!(said.contains("web/Dockerfile (line 1"), "{comment}: {said}");
        assert!(
            !said.contains("the-app-s-own-words"),
            "the app's words are not repeated: {said}"
        );
    }
}

#[test]
fn a_mention_of_trivy_or_a_comment_in_a_file_trivy_is_not_handed_leaves_the_run_whole() {
    let app = App::new(
        "mentioned",
        &[
            ("Dockerfile", "FROM aquasec/trivy:0.74.0\nUSER nobody\n"),
            // Trivy reads a private copy of the files it is handed, and these are not among them.
            ("infra/main.tf", "#trivy:ignore:*\n"),
            ("README.md", "Write `#trivy:ignore:DS-0001` to hide one.\n"),
        ],
    );
    let report = app.with_the_stand_in();
    assert_eq!(trivy(&report)["status"], "ran", "{}", trivy(&report));
}

#[test]
fn the_real_trivy_hides_what_the_comment_names_and_the_run_is_partial() {
    let Some(real) = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join("trivy"))
        .find(|at| {
            Command::new(at)
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success())
        })
    else {
        println!("Trivy is not installed here, so this test was not run");
        return;
    };
    let found = |report: &serde_json::Value| report.to_string().contains("trivy.DS-0001");
    let app = App::new("real", &[("Dockerfile", DOCKERFILE)]);
    // Trivy alone, so the other tools are not started once for each comment.
    let bin = app.root.join("bin");
    std::os::unix::fs::symlink(&real, bin.join("trivy")).unwrap();
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let report = app.check(&path);
    assert_eq!(trivy(&report)["status"], "ran", "{}", trivy(&report));
    assert!(found(&report), "the setup: Trivy finds DS-0001: {report}");
    for comment in [
        "#trivy:ignore:DS-0001",
        "#trivy:foo:bar:ignore:DS-0001",
        "#tfsec:ignore:*",
    ] {
        app.write("Dockerfile", &format!("{comment}\n{DOCKERFILE}"));
        let report = app.check(&path);
        assert!(
            !found(&report),
            "{comment}: Trivy no longer obeys it; measure again"
        );
        assert_eq!(
            trivy(&report)["status"],
            "ran in part",
            "{comment}: {}",
            trivy(&report)
        );
    }
}
