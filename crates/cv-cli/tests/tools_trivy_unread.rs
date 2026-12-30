//! What Trivy did not read is said in `cv check`, though Trivy exits 0 and mostly says nothing of it (backlog 1035). Each
//! file here was tried on Trivy 0.74.0 on 29 December 2026. A stand-in `trivy`, first on the PATH, names as read only the
//! files a test chooses, so the guards run on any computer; where Trivy itself is installed, the last tests hold the real
//! one to what was measured. Unix only: the stand-in is a shell script.

#![cfg(unix)]

use std::process::Command;

const DOCKERFILE: &str = "FROM ubuntu:latest\nUSER nobody\n";
const POD: &str = "apiVersion: v1\nkind: Pod\nmetadata: {name: web}\nspec:\n  containers:\n  - name: web\n    image: shop/web:latest\n    securityContext: {privileged: true}\n";
const LIST: &str = "apiVersion: v1\nkind: List\nitems:\n- apiVersion: v1\n  kind: Pod\n  metadata: {name: two}\n  spec:\n    containers:\n    - name: two\n      image: shop/two:latest\n      securityContext: {privileged: true}\n";
const PLAN: &str = include_str!("terraform_plan/plan/plan.json");

/// Asked to look, writes `seen.json` from beside itself; asked to convert, a report with no results.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
case "$1" in --version) echo "Version: 0.74.0"; exit 0 ;; esac
step="$1"
out=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then out="$2"; fi
  shift
done
if [ "$step" = config ]; then cp "$here/seen.json" "$out"; exit 0; fi
echo '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Trivy","version":"0.74.0","rules":[]}},"results":[]}]}' > "$out"
"#;

struct App {
    root: sv_frameworks::scratch::Scratch,
}

impl App {
    fn new(test: &str, files: &[(&str, &str)]) -> App {
        let root = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-trivy-unread-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        for (path, text) in files {
            let path = root.join("app").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        App { root }
    }

    /// Trivy's line in the report of `cv check`, with whatever is in `bin` as the only outside tool.
    fn trivy(&self) -> serde_json::Value {
        let out = self.root.join("report");
        let _ = std::fs::remove_dir_all(&out);
        let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
            .current_dir(self.root.join("app"))
            .args(["check", "."])
            .arg("--out")
            .arg(&out)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.root.join("bin").display()),
            )
            .output()
            .unwrap();
        let report = std::fs::read_to_string(out.join("report.json"))
            .unwrap_or_else(|e| panic!("no report: {e}; {}", String::from_utf8_lossy(&ran.stderr)));
        let report: serde_json::Value = serde_json::from_str(&report).unwrap();
        report["outside_tools"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == "trivy")
            .cloned()
            .unwrap_or_else(|| panic!("Trivy is in the report: {report}"))
    }

    /// The same, with the stand-in saying that it read `seen`, as pairs of a name and Trivy's type.
    fn saying_it_read(&self, seen: &[(&str, &str)]) -> serde_json::Value {
        let results: Vec<serde_json::Value> = seen
            .iter()
            .map(|(target, kind)| serde_json::json!({"Target": target, "Type": kind}))
            .collect();
        self.saying(&serde_json::json!({"SchemaVersion": 2, "Results": results}).to_string())
    }

    fn saying(&self, seen: &str) -> serde_json::Value {
        sv_check::test_support::executable(&self.root.join("bin/trivy"), STAND_IN);
        std::fs::write(self.root.join("bin/seen.json"), seen).unwrap();
        self.trivy()
    }

    /// The same, with the Trivy installed here, or `None` without one.
    fn with_the_real_one(&self) -> Option<serde_json::Value> {
        let real = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join("trivy"))
            .find(|at| {
                Command::new(at)
                    .arg("--version")
                    .output()
                    .is_ok_and(|o| o.status.success())
            })?;
        std::os::unix::fs::symlink(real, self.root.join("bin/trivy")).unwrap();
        Some(self.trivy())
    }
}

#[test]
fn a_file_trivy_does_not_say_it_read_makes_the_run_partial_and_is_named() {
    let app = App::new(
        "named",
        &[("web/Dockerfile", DOCKERFILE), ("k8s/web.yaml", POD)],
    );
    let both = [
        ("web/Dockerfile", "dockerfile"),
        ("k8s/web.yaml", "kubernetes"),
    ];
    let line = app.saying_it_read(&both);
    assert_eq!(line["status"], "ran", "both read, nothing found: {line}");
    let line = app.saying_it_read(&both[..1]);
    assert_eq!(line["status"], "ran in part", "{line}");
    let said = line["said"].to_string();
    assert!(
        said.contains("does not name `k8s/web.yaml` among the files it read (1 of the 2"),
        "{said}"
    );
    // A file of the same name elsewhere is another file.
    let line = app.saying_it_read(&[("web/Dockerfile", "dockerfile"), ("web.yaml", "kubernetes")]);
    assert_eq!(line["status"], "ran in part", "{line}");
    // With nothing read, Trivy writes no list at all; and one that is no report of Trivy's shows nothing.
    for seen in [r#"{"SchemaVersion":2}"#, "{}", "not json"] {
        let line = app.saying(seen);
        assert_eq!(line["status"], "ran in part", "{seen}: {line}");
    }
}

#[test]
fn one_plan_is_known_to_be_read_and_which_of_two_is_not() {
    let read = [
        (".", "terraformplan"),
        ("main.tf", "terraformplan"),
        ("Dockerfile", "dockerfile"),
    ];
    let app = App::new("plan", &[("Dockerfile", DOCKERFILE), ("a/plan.json", PLAN)]);
    let line = app.saying_it_read(&read);
    assert_eq!(line["status"], "ran", "{line}");
    // It read no plan: that the file ends in `.json` does not excuse it.
    let line = app.saying_it_read(&read[2..]);
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["said"]
            .to_string()
            .contains("does not name `a/plan.json` among"),
        "{line}"
    );
    let app = App::new("plans", &[("a/plan.json", PLAN), ("b/plan.json", PLAN)]);
    let line = app.saying_it_read(&read[..2]);
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["said"]
            .to_string()
            .contains("each of these 2 is not known"),
        "{line}"
    );
}

/// Trivy names the file as read, for the pod before the list, so only `cv` can say that the list was not looked in.
#[test]
fn a_list_beside_a_pod_in_a_file_trivy_says_it_read_is_said_not_to_be_looked_in() {
    let app = App::new("list", &[("k.yaml", &format!("{POD}---\n{LIST}"))]);
    let line = app.saying_it_read(&[("k.yaml", "kubernetes")]);
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["said"]
            .to_string()
            .contains("these files hold one: k.yaml"),
        "{line}"
    );
    // A kind that only ends the same way hides nothing, and nor does an empty list.
    let custom = "apiVersion: example.com/v1\nkind: AllowList\nmetadata: {name: x}\nspec: {items: [a]}\n---\napiVersion: v1\nkind: List\nitems: []\n";
    let app = App::new("no-list", &[("k.yaml", &format!("{POD}---\n{custom}"))]);
    let line = app.saying_it_read(&[("k.yaml", "kubernetes")]);
    assert_eq!(line["status"], "ran", "{line}");
}

#[test]
fn the_real_trivy_passes_over_what_it_cannot_take_in_and_cv_says_so() {
    let broken = format!("{DOCKERFILE}BOGUS x\n");
    let twice = format!("{POD}kind: Pod\n");
    let app = App::new(
        "real",
        &[
            ("good/Dockerfile", DOCKERFILE),
            ("a b/Dockerfile", DOCKERFILE),
            ("bad/Dockerfile", &broken),
            ("good.yaml", POD),
            ("twice.yaml", &twice),
            ("list.yaml", LIST),
            ("plan.json", PLAN),
        ],
    );
    let Some(line) = app.with_the_real_one() else {
        println!("Trivy is not installed here, so this test was not run");
        return;
    };
    assert_eq!(line["status"], "ran in part", "{line}");
    assert!(
        line["findings"].as_u64() > Some(0),
        "the setup: it looked at the others: {line}"
    );
    let said = line["said"].to_string();
    assert!(
        said.contains("does not name `bad/Dockerfile`, `list.yaml`, `twice.yaml` among"),
        "just these three, as measured: {said}"
    );
}

#[test]
fn the_real_trivy_over_files_it_reads_ran_whole() {
    let clean = "FROM ubuntu:24.04\nHEALTHCHECK CMD ls\nUSER nobody\n";
    let app = App::new(
        "real-whole",
        &[
            ("Dockerfile", clean),
            ("web/Dockerfile.prod", DOCKERFILE),
            ("k8s/web.yaml", POD),
            (
                "k8s/settings.yaml",
                "apiVersion: v1\nkind: ConfigMap\nmetadata: {name: x}\ndata: {a: b}\n",
            ),
            ("infra/plan.json", PLAN),
        ],
    );
    let Some(line) = app.with_the_real_one() else {
        println!("Trivy is not installed here, so this test was not run");
        return;
    };
    assert_eq!(line["status"], "ran", "{line}");
}
