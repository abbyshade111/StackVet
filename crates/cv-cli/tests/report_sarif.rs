//! `cv check` writes `report.sarif` beside `report.json` (backlog 0735; ADR-157, Later, 10 December 2026), made by
//! `sv`'s own SARIF writer: each finding once, with its fingerprint, and what the run did not examine as notes, so a
//! file of no results is never read as a clean run.

use std::path::Path;

fn cv(app: &Path, out: &Path) -> (serde_json::Value, serde_json::Value, i32) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(app)
        .arg("--out")
        .arg(out)
        .arg("--no-tools")
        .output()
        .unwrap();
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_str(
            &std::fs::read_to_string(out.join(name)).unwrap_or_else(|e| panic!("{name}: {e}")),
        )
        .unwrap()
    };
    (
        read("report.json"),
        read("report.sarif"),
        ran.status.code().unwrap(),
    )
}

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-report-sarif-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    root
}

#[test]
fn each_finding_is_a_result_under_cv_with_the_fingerprint_report_json_gives_it() {
    let root = scratch("findings");
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    let (report, sarif, _) = cv(&root.join("app"), &root.join("out"));

    let findings = report["checked"]["findings"].as_array().unwrap();
    assert!(
        !findings.is_empty(),
        "the setup: a container run as root is a finding"
    );
    let run = &sarif["runs"][0];
    assert_eq!(sarif["version"], "2.1.0");
    assert_eq!(run["tool"]["driver"]["name"], "cv");
    assert_eq!(run["tool"]["driver"]["version"], report["version"]);
    assert_eq!(
        run["tool"]["driver"]["properties"]["commit"],
        report["commit"]
    );
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), findings.len(), "each finding once");
    for f in findings {
        let r = results
            .iter()
            .find(|r| r["partialFingerprints"]["svFingerprint/v1"] == f["fingerprint"])
            .unwrap_or_else(|| panic!("no result for {f}"));
        assert_eq!(r["ruleId"], f["rule_id"]);
        assert_eq!(
            r["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "Dockerfile"
        );
        assert_eq!(
            r["locations"][0]["physicalLocation"]["region"]["startLine"],
            f["location"]["line"]
        );
    }
    let rules: Vec<&str> = run["tool"]["driver"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"cv.container-root"), "{rules:?}");
    // With --no-tools, the three outside tools were not run, and the file says so.
    let notes: Vec<&str> = run["invocations"][0]["toolExecutionNotifications"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["message"]["text"].as_str().unwrap())
        .collect();
    for id in ["hadolint", "checkov", "trivy", "kube-linter"] {
        assert!(
            notes
                .iter()
                .any(|n| n.contains(&format!("the {id}.* rules, not-run"))),
            "{id}: {notes:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_with_nothing_to_examine_has_no_results_and_says_why() {
    let root = scratch("nothing");
    std::fs::write(root.join("app/README.md"), "an app\n").unwrap();
    let (_, sarif, _) = cv(&root.join("app"), &root.join("out"));
    let run = &sarif["runs"][0];
    assert_eq!(run["results"].as_array().unwrap().len(), 0);
    let notes = run["invocations"][0]["toolExecutionNotifications"].to_string();
    assert!(notes.contains("cv.* rules, nothing-to-examine"), "{notes}");
    assert!(notes.contains("cv.not-examined"), "{notes}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_not_read_is_a_note() {
    let root = scratch("unread");
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nUSER node\n",
    )
    .unwrap();
    std::fs::write(root.join("app/compose.yaml"), "services: [unclosed\n").unwrap();
    let (report, sarif, _) = cv(&root.join("app"), &root.join("out"));
    let unread = report["checked"]["unread"].as_array().unwrap();
    assert!(
        !unread.is_empty(),
        "the setup: a compose file that is not YAML is not read: {report}"
    );
    let notes = sarif["runs"][0]["invocations"][0]["toolExecutionNotifications"].to_string();
    assert!(notes.contains("compose.yaml"), "{notes}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_second_run_writes_over_its_own_two_files_and_nothing_else() {
    let root = scratch("again");
    std::fs::write(root.join("app/Dockerfile"), "FROM node:24-alpine\n").unwrap();
    let out = root.join("out");
    cv(&root.join("app"), &out);
    let (_, _, code) = cv(&root.join("app"), &out);
    assert_ne!(
        code, 3,
        "a second run into its own report folder was refused"
    );
    std::fs::write(out.join("notes.txt"), "mine\n").unwrap();
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["check"])
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&ran.stderr).contains("holds files cv did not write"));
    let _ = std::fs::remove_dir_all(&root);
}

/// A stand-in hadolint that finds DL3008 on line 2 of the Dockerfile it is handed, as hadolint 2.15.1 writes it.
#[cfg(unix)]
const HADOLINT: &str = r#"#!/bin/sh
case "$1" in --version) echo "Haskell Dockerfile Linter 2.15.1"; exit 0 ;; esac
out=""; prev=""
for a in "$@"; do
  if [ "$prev" = "-o" ]; then out="$a"; fi
  prev="$a"; file="$a"
done
printf '{"$schema":"http://json.schemastore.org/sarif-2.1.0","version":"2.1.0","runs":[{"tool":{"driver":{"name":"Hadolint"}},"results":[{"level":"warning","ruleId":"DL3008","message":{"text":"Pin versions in apt get install."},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"%s"},"region":{"startLine":2,"startColumn":1}}}]}]}]}' "$file" > "$out"
exit 1
"#;

#[cfg(unix)]
#[test]
fn an_outside_tool_s_finding_is_a_result_too() {
    let root = scratch("tool");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    sv_check::test_support::executable(&root.join("bin/hadolint"), HADOLINT);
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nRUN apt-get install curl\nUSER node\n",
    )
    .unwrap();
    sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .current_dir(root.join("app"))
        .args(["check", "."])
        .arg("--out")
        .arg(root.join("out"))
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", root.join("bin").display()),
        )
        .output()
        .unwrap();
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(root.join("out").join(name)).unwrap())
            .unwrap()
    };
    let report = read("report.json");
    let tool_findings = report["outside_tools"]["findings"].as_array().unwrap();
    assert!(
        tool_findings
            .iter()
            .any(|f| f["rule_id"] == "hadolint.DL3008"),
        "the setup: the stand-in's finding reached report.json: {}",
        report["outside_tools"]
    );
    let sarif = read("report.sarif");
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert!(
        results.iter().any(|r| r["ruleId"] == "hadolint.DL3008"),
        "{results:?}"
    );
    let notes = sarif["runs"][0]["invocations"][0]["toolExecutionNotifications"].to_string();
    assert!(notes.contains("checkov.* rules, not-run"), "{notes}");
    let _ = std::fs::remove_dir_all(&root);
}

// ---- The seal (backlog 0735, part 2) ------------------------------------------------------------------------------

/// Runs `cv verify <folder>`, with HOME set so the report key is the test's own.
fn verify(folder: &Path, home: &Path) -> (i32, String) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("verify")
        .arg(folder)
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    (
        ran.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

#[test]
fn cv_check_seals_its_report_and_cv_verify_says_whether_it_still_holds() {
    let root = scratch("seal");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(root.join("app/Dockerfile"), "FROM node:24-alpine\n").unwrap();
    let out = root.join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(
        out.join(".configvet-report").is_file(),
        "the report was not sealed: {said}{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(said.contains("Made this computer's report key"), "{said}");

    let (code, words) = verify(&out, &home);
    assert_eq!(code, 0, "{words}");
    assert!(
        words.contains("cv check wrote this report on this computer, in this folder"),
        "{words}"
    );

    // A second run seals again, over its own files.
    let again = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    assert_ne!(
        again.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert_eq!(verify(&out, &home).0, 0);

    // A changed SARIF file no longer holds.
    let sarif = std::fs::read_to_string(out.join("report.sarif")).unwrap();
    std::fs::write(
        out.join("report.sarif"),
        sarif.replacen("\"cv\"", "\"cv \"", 1),
    )
    .unwrap();
    let (code, words) = verify(&out, &home);
    assert_eq!(code, 1, "{words}");
    assert!(
        words.starts_with("cv cannot show it wrote this report:"),
        "{words}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sv_s_marker_is_never_written_into_cv_s_report() {
    let root = scratch("not-sv");
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(root.join("app/Dockerfile"), "FROM node:24-alpine\n").unwrap();
    let out = root.join("out");
    sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    // The data, the SARIF, and the four pages the owner chose (backlog 0735), and no marker but cv's own.
    assert_eq!(
        names,
        [
            ".configvet-report",
            "fix-now.md",
            "not-examined.md",
            "report.html",
            "report.json",
            "report.sarif",
            "security.md",
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}
