//! kube-linter in `cv check` (backlog 0734; ADR-157, Later, 10 December 2026). A stand-in `kube-linter`, first on the
//! PATH, records what it was given and answers with the report a test chooses, so the guards run on any computer; where
//! kube-linter itself is installed, the last test holds the real one to what kube-linter 0.8.3 was measured to do. Unix
//! only: the stand-in is a shell script.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// A workload kube-linter finds things in, with no annotation of its own.
const PLAIN: &str = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  selector: {matchLabels: {app: web}}\n  template:\n    metadata: {labels: {app: web}}\n    spec:\n      containers:\n      - name: web\n        image: shop/web:latest\n        securityContext: {privileged: true}\n";

/// The same workload, whose own metadata tells kube-linter to skip every check on it.
fn annotated(annotation: &str) -> String {
    PLAIN.replace(
        "  name: web\n",
        &format!("  name: web\n  annotations:\n    {annotation}: \"fine\"\n"),
    )
}

/// Records its arguments, then writes `report.sarif` from beside itself to the file after `--output`, and the line in
/// `stderr.txt`, if there is one, to its stderr, and exits with the code in `exit.txt`. Asked for JSON, as `cv` asks when
/// it wants the list of what was read, it says that it read the Deployment in `k8s/web.yaml`.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
call="$*"
echo "$call" >> "$here/calls.log"
case "$1" in version) echo "0.8.3"; exit 0 ;; esac
out=""
while [ $# -gt 0 ]; do
  if [ "$1" = "--output" ]; then out="$2"; fi
  shift
done
case "$call" in *"--format json"*)
  printf '{"Checks":[],"Reports":[{"Check":"cv-read","Object":{"Metadata":{"FilePath":"%s/k8s/web.yaml"},"K8sObject":{"Namespace":"","Name":"web","GroupVersionKind":{"Kind":"Deployment"}}}}]}' "$PWD" > "$out"
  exit 1 ;;
esac
cp "$here/report.sarif" "$out"
[ -f "$here/stderr.txt" ] && cat "$here/stderr.txt" >&2
exit $(cat "$here/exit.txt")
"#;

/// A SARIF report as kube-linter 0.8.3 writes one, with these results and this mark on the run.
fn sarif(results: &str, successful: bool) -> String {
    format!(
        r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"kube-linter","version":"0.8.3","rules":[{{"id":"privileged-container","shortDescription":{{"text":"Indicates when deployments have containers running in privileged mode."}}}}]}}}},"invocations":[{{"executionSuccessful":{successful}}}],"results":[{results}]}}]}}"#
    )
}

const ONE_RESULT: &str = r#"{"ruleId":"privileged-container","level":"error","message":{"text":"container \"web\" is privileged"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"k8s/web.yaml"},"region":{"startLine":1}}}]}"#;

struct Stand {
    root: sv_frameworks::scratch::Scratch,
}

impl Stand {
    fn new(test: &str, files: &[(&str, &str)]) -> Stand {
        let root = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-kube-linter-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        for (path, text) in files {
            let path = root.join("app").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        sv_check::test_support::executable(&root.join("bin/kube-linter"), STAND_IN);
        let stand = Stand { root };
        stand.answers(&sarif(ONE_RESULT, false), 1, None);
        stand
    }
    fn answers(&self, report: &str, exit: i32, stderr: Option<&str>) {
        std::fs::write(self.root.join("bin/report.sarif"), report).unwrap();
        std::fs::write(self.root.join("bin/exit.txt"), exit.to_string()).unwrap();
        let _ = std::fs::remove_file(self.root.join("bin/stderr.txt"));
        if let Some(line) = stderr {
            std::fs::write(self.root.join("bin/stderr.txt"), line).unwrap();
        }
    }
    fn app(&self) -> PathBuf {
        self.root.join("app")
    }
    /// `cv check`, with the stand-in as the only kube-linter: its line in the report, and the calls it was given.
    fn run(&self) -> (serde_json::Value, Vec<String>) {
        let _ = std::fs::remove_file(self.root.join("bin/calls.log"));
        let out = self.root.join("report");
        let _ = std::fs::remove_dir_all(&out);
        let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
            .current_dir(self.app())
            .args(["check", "."])
            .arg("--out")
            .arg(&out)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.root.join("bin").display()),
            )
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(out.join("report.json")).unwrap_or_default(),
        )
        .unwrap_or_default();
        let line = report["outside_tools"]["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| t["id"] == "kube-linter")
            .cloned()
            .unwrap_or_else(|| {
                panic!(
                    "kube-linter is in the report: {}",
                    String::from_utf8_lossy(&ran.stdout)
                )
            });
        let calls = std::fs::read_to_string(self.root.join("bin/calls.log")).unwrap_or_default();
        (line, calls.lines().map(str::to_owned).collect())
    }
}

/// The calls that looked at files: the one for the list of what it reads, then the one for its findings.
fn run_calls(calls: &[String]) -> Vec<&String> {
    let runs: Vec<&String> = calls.iter().filter(|c| c.starts_with("lint ")).collect();
    assert_eq!(
        runs.len(),
        2,
        "the setup: cv ran kube-linter twice: {calls:?}"
    );
    runs
}

#[test]
fn it_is_handed_only_the_manifests_cv_read_with_a_settings_file_of_cv_s() {
    let stand = Stand::new(
        "handed",
        &[
            ("k8s/web.yaml", PLAIN),
            ("Dockerfile", "FROM node:24-alpine\nUSER node\n"),
            (
                ".kube-linter.yaml",
                "checks:\n  exclude: [\"privileged-container\"]\n",
            ),
        ],
    );
    let (line, calls) = stand.run();
    for call in run_calls(&calls) {
        let (flags, files) = call.split_once(" -- ").expect("the files follow `--`");
        // As `sv`'s runner hands every file: from the folder, so no name can be read as a flag.
        assert_eq!(
            files, "./k8s/web.yaml",
            "only the manifest, by name: {call}"
        );
        let config = flags
            .split_whitespace()
            .skip_while(|a| *a != "--config")
            .nth(1)
            .expect("--config is given");
        assert!(
            !Path::new(config).starts_with(stand.app()),
            "cv's own settings file, not the app's: {config}"
        );
        assert_ne!(
            Path::new(config).file_name().unwrap(),
            ".kube-linter.yaml",
            "{config}"
        );
    }
    assert_eq!(line["handed"][0], "k8s/web.yaml", "{line}");
    assert_eq!(
        line["status"], "ran",
        "it is not held to the Dockerfile, which it was not handed: {line}"
    );
}

#[test]
fn an_annotation_that_can_skip_checks_makes_the_run_partial_and_is_named() {
    for annotation in [
        "kube-linter.io/ignore-all",
        "ignore-check.kube-linter.io/privileged-container",
    ] {
        let stand = Stand::new("annotated", &[("k8s/web.yaml", &annotated(annotation))]);
        stand.answers(&sarif("", true), 0, None);
        let (line, _) = stand.run();
        assert_eq!(line["status"], "ran in part", "{annotation}: {line}");
        assert!(
            line["said"].to_string().contains("k8s/web.yaml"),
            "the file is named: {line}"
        );
    }
    // Without it, the same clean run is whole.
    let stand = Stand::new("plain", &[("k8s/web.yaml", PLAIN)]);
    stand.answers(&sarif("", true), 0, None);
    let (line, _) = stand.run();
    assert_eq!(line["status"], "ran", "{line}");
}

#[test]
fn a_run_marked_unsuccessful_counts_only_when_it_found_nothing() {
    let stand = Stand::new("marked", &[("k8s/web.yaml", PLAIN)]);
    // As kube-linter 0.8.3 marks every run that found something.
    stand.answers(&sarif(ONE_RESULT, false), 1, None);
    let (line, _) = stand.run();
    assert_eq!(line["status"], "ran", "{line}");
    assert_eq!(line["findings"], 1, "{line}");
    // Marked so with nothing found, something went wrong that the report does not say.
    stand.answers(&sarif("", false), 0, None);
    let (line, _) = stand.run();
    assert_eq!(line["status"], "ran in part", "{line}");
}

#[test]
fn a_run_that_found_no_object_it_could_read_is_partial() {
    let stand = Stand::new("no-objects", &[("k8s/web.yaml", PLAIN)]);
    stand.answers(
        &sarif("", true),
        0,
        Some("Warning: no valid objects found.\n"),
    );
    let (line, _) = stand.run();
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["said"].to_string().contains("no Kubernetes object"),
        "{line}"
    );
}

#[test]
fn the_real_kube_linter_is_kept_from_the_app_s_settings_and_its_annotations_are_named() {
    if !Command::new("kube-linter")
        .arg("version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        println!("kube-linter is not installed here, so this test was not run");
        return;
    }
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-kube-linter-real-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app/k8s")).unwrap();
    std::fs::write(root.join("app/k8s/web.yaml"), PLAIN).unwrap();
    // Measured on 10 December 2026 to hide both checks when cv did nothing about it.
    std::fs::write(
        root.join("app/.kube-linter.yaml"),
        "checks:\n  exclude: [\"privileged-container\", \"latest-tag\"]\n",
    )
    .unwrap();
    let check = || {
        let out = root.join("report");
        let _ = std::fs::remove_dir_all(&out);
        sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
            .current_dir(root.join("app"))
            .args(["check", "."])
            .arg("--out")
            .arg(&out)
            .output()
            .unwrap();
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap())
                .unwrap();
        let line = report["outside_tools"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == "kube-linter")
            .cloned()
            .unwrap();
        (report, line)
    };
    let (report, line) = check();
    assert_eq!(line["status"], "ran", "{line}");
    let text = report.to_string();
    for rule in ["kube-linter.privileged-container", "kube-linter.latest-tag"] {
        assert!(
            text.contains(rule),
            "{rule} hidden by the app's settings: {line}"
        );
    }
    std::fs::write(
        root.join("app/k8s/web.yaml"),
        annotated("kube-linter.io/ignore-all"),
    )
    .unwrap();
    let (report, line) = check();
    assert_eq!(line["status"], "ran in part", "{line}");
    assert_eq!(
        line["findings"], 0,
        "the annotation hid every check, as measured: {line}"
    );
    assert!(
        !report
            .to_string()
            .contains("kube-linter.privileged-container")
    );
    let _ = std::fs::remove_dir_all(&root);
}
