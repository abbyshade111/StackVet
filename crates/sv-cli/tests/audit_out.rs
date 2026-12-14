//! `sv audit --out DIR` (ADR-160, backlog 0758): the comparison written as `audit.json`, in `report.json`'s own shape,
//! end to end through the binary. What a pipeline tracks is each finding's fingerprint, so the first test holds the
//! two files to the same findings, fingerprints included, and the same `advisory.` entry, for the same app.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;

/// A Python app with two vulnerable packages, a `stackvet.toml` (so `sv report` runs), and a database with a record
/// for each.
fn app(name: &str) -> (PathBuf, PathBuf) {
    // Its paths outlive this function, so the folder stays until the tests end (backlog 0813).
    let root = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-audit-out-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let (dir, osv) = (root.join("app"), root.join("osv"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&osv).unwrap();
    let hash = format!("--hash=sha256:{}", "0".repeat(64));
    std::fs::write(
        dir.join("requirements.txt"),
        format!("django==2.2.0 \\\n    {hash}\nflask==0.12 \\\n    {hash}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("app.py"), "print(1)\n").unwrap();
    let manifest =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tested-notes/stackvet.toml");
    std::fs::copy(&manifest, dir.join("stackvet.toml")).unwrap();
    for (id, package) in [("PYSEC-one", "django"), ("PYSEC-two", "flask")] {
        std::fs::write(
            osv.join(format!("{id}.json")),
            format!(
                r#"{{"id":"{id}","summary":"A vulnerability.","published":"2020-07-15T00:00:00Z",
                    "affected":[{{"package":{{"ecosystem":"PyPI","name":"{package}"}},
                    "ranges":[{{"type":"ECOSYSTEM","events":[{{"introduced":"0"}},{{"fixed":"99"}}]}}]}}]}}"#
            ),
        )
        .unwrap();
    }
    (dir, osv)
}

fn sv(args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .env_remove("SV_ADVISORY_DIR")
        .output()
        .unwrap()
}

fn read(path: &Path) -> Value {
    serde_json::from_str(
        &std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

fn advisory_entries(file: &Value) -> Vec<Value> {
    (file["examined"].as_array().unwrap().iter())
        .filter(|e| e["rules"] == "advisory.")
        .cloned()
        .collect()
}

fn advisory_findings(file: &Value) -> Vec<Value> {
    (file["findings"].as_array().unwrap().iter())
        .filter(|f| f["rule_id"].as_str().unwrap().starts_with("advisory."))
        .cloned()
        .collect()
}

#[test]
fn audit_json_holds_the_findings_and_entry_report_json_holds_for_the_same_app() {
    let (dir, osv) = app("same");
    let out = dir.parent().unwrap().join("out");
    let (d, o, w) = (
        dir.to_str().unwrap(),
        osv.to_str().unwrap(),
        out.to_str().unwrap(),
    );
    let audited = sv(&["audit", d, "--advisories", o, "--out", w]);
    assert_eq!(
        audited.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&audited.stderr)
    );
    let reported = sv(&["report", d, "--advisories", o]);
    let report_json = sv_scan::ecosystems::default_report_dir_in(&dir).join("report.json");
    assert!(
        report_json.is_file(),
        "sv report wrote no report.json: {}",
        String::from_utf8_lossy(&reported.stderr)
    );
    let (audit, report) = (read(&out.join("audit.json")), read(&report_json));

    // The setup worked: both vulnerable packages were found, each with a fingerprint of its own.
    let found = advisory_findings(&report);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        found
            .iter()
            .all(|f| !f["fingerprint"].as_str().unwrap().is_empty())
    );
    assert_ne!(found[0]["fingerprint"], found[1]["fingerprint"]);

    assert_eq!(audit["kind"], "audit");
    assert_eq!(audit["report_format"], report["report_format"]);
    assert_eq!(audit["sv"], report["sv"]);
    assert_eq!(
        advisory_findings(&audit),
        found,
        "the findings, fingerprints included, differ"
    );
    assert_eq!(
        audit["findings"].as_array().unwrap().len(),
        2,
        "audit.json holds only the comparison's findings"
    );
    let entry = advisory_entries(&report);
    assert_eq!(entry.len(), 1);
    assert_eq!(advisory_entries(&audit), entry);
    assert_eq!(entry[0]["advisories"]["records"], 2, "{entry:#?}");
}

#[test]
fn what_is_printed_and_the_exit_status_are_the_same_with_out_as_without() {
    let (dir, osv) = app("words");
    let out = dir.parent().unwrap().join("out");
    let (d, o, w) = (
        dir.to_str().unwrap(),
        osv.to_str().unwrap(),
        out.to_str().unwrap(),
    );
    let without = sv(&["audit", d, "--advisories", o]);
    assert!(!out.exists(), "nothing is written without --out");
    let with = sv(&["audit", d, "--advisories", o, "--out", w]);
    assert!(out.join("audit.json").is_file());
    assert_eq!(with.status.code(), without.status.code());
    assert_eq!(
        String::from_utf8_lossy(&with.stdout),
        String::from_utf8_lossy(&without.stdout)
    );
    assert!(String::from_utf8_lossy(&without.stdout).contains("2 known vulnerabilities"));
}

#[test]
fn no_database_writes_a_file_that_says_nothing_was_compared_never_an_empty_list_alone() {
    let (dir, _) = app("none");
    let out = dir.parent().unwrap().join("out");
    let audited = sv(&[
        "audit",
        dir.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(
        audited.status.code(),
        Some(2),
        "not assessed, as without --out"
    );
    let audit = read(&out.join("audit.json"));
    assert_eq!(audit["findings"].as_array().unwrap().len(), 0);
    let entry = advisory_entries(&audit);
    assert_eq!(entry.len(), 1);
    assert_eq!(entry[0]["state"], "not-run", "{entry:#?}");
    let gaps = audit["gaps"].as_array().unwrap();
    assert!(
        gaps.iter().any(|g| g["what"]
            .as_str()
            .unwrap()
            .contains("known vulnerabilities")),
        "{gaps:#?}"
    );
}
