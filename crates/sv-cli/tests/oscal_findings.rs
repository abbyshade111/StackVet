//! The OSCAL export names each finding behind a requirement by its rule id and fingerprint, as the report names it
//! (backlog 0754; ADR-156, Later, 10 December 2026), so a pipeline that tracks `sv`'s findings can join the two finding
//! by finding, not only file by file.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// What NIST's schema says is wrong with `document`, as lines; empty when it is valid.
fn schema_errors(document: &Value) -> Vec<String> {
    let schema = read(&data("oscal-assessment-results-1.2.3.schema.json"));
    let id = schema["$id"].as_str().unwrap().to_owned();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.enable_format_assertions();
    compiler.add_resource(&id, schema).unwrap();
    let index = compiler.compile(&id, &mut schemas).unwrap();
    match schemas.validate(document, index) {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(str::to_owned).collect(),
    }
}

fn export_of(report: &Value) -> Value {
    sv_cli::oscal::assessment_results(
        report,
        &read(&data("asvs-800-53-crosswalk.json")),
        &sv_cli::oscal::Provenance {
            report_sha256: "0".repeat(64),
            seal: None,
            app_commit: None,
            image: None,
        },
    )
    .expect("it exports")
}

/// A report holding one requirement that needs attention, with `findings` and `fingerprints` as its row gives them.
fn needing_attention(tool: &str, findings: Value, fingerprints: Option<Value>) -> Value {
    let mut row = json!({
        "id": "V1.2.5", "chapter": "x", "level": 1, "status": "needs-attention", "findings": findings,
        "information": [], "checked_by": [], "supported_by": [], "tested_by": [], "documented_by": [],
        "attested_by": [], "by_hand": [],
    });
    if let Some(f) = fingerprints {
        row["finding_fingerprints"] = f;
    }
    let mut report = json!({
        "app_name": "Example",
        "sv": { "version": "0.1.0", "commit": "abc" },
        "run_record": { "started": "2026-12-10T12:00:00Z" },
        "requirements": [row],
        "requirement_text": { "V1.2.5": "a" },
    });
    if tool == "cv" {
        report["tool"] = json!("cv");
        report["version"] = json!("0.1.0");
        report["commit"] = json!("abc");
    }
    report
}

/// Each finding the observation of `rid` names, as (group, rule, fingerprint).
fn named(document: &Value, rid: &str) -> Vec<(String, String, Option<String>)> {
    let observation = document["assessment-results"]["results"][0]["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"].as_str().unwrap().starts_with(&format!("{rid}:")))
        .unwrap_or_else(|| panic!("no observation of {rid}"));
    let props: Vec<&Value> = observation["props"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    for p in &props {
        assert_eq!(p["ns"], "https://stackvet.dev/ns/oscal", "{p}");
    }
    props
        .iter()
        .filter(|p| p["name"] == "finding-rule")
        .map(|rule| {
            let group = rule["group"].as_str().expect("a group").to_owned();
            let fingerprint = props
                .iter()
                .find(|p| p["name"] == "finding-fingerprint" && p["group"] == group.as_str())
                .map(|p| p["value"].as_str().unwrap().to_owned());
            (
                group,
                rule["value"].as_str().unwrap().to_owned(),
                fingerprint,
            )
        })
        .collect()
}

#[test]
fn each_finding_of_svs_row_is_named_by_rule_and_fingerprint_in_its_own_group() {
    let report = needing_attention(
        "sv",
        json!(["ast.shell-command", "ast.shell-command", "semgrep.x"]),
        Some(json!(["v2-a", "v2-b", ""])),
    );
    let document = export_of(&report);
    let errors = schema_errors(&document);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert_eq!(
        named(&document, "V1.2.5"),
        [
            (
                "finding-1".into(),
                "ast.shell-command".into(),
                Some("v2-a".into())
            ),
            (
                "finding-2".into(),
                "ast.shell-command".into(),
                Some("v2-b".into())
            ),
            // A finding with no fingerprint is named by its rule alone.
            ("finding-3".into(), "semgrep.x".into(), None),
        ]
    );
    // The sentence stays.
    let observation = &document["assessment-results"]["results"][0]["observations"][0];
    assert!(
        observation["description"]
            .as_str()
            .unwrap()
            .contains("Findings named against it in the report: 3."),
        "{observation}"
    );
}

#[test]
fn cvs_rows_name_each_finding_as_an_object_and_are_read_the_same() {
    let report = needing_attention(
        "cv",
        json!([{ "rule_id": "cv.root-user", "fingerprint": "v2-cv.root" }]),
        None,
    );
    let document = export_of(&report);
    let errors = schema_errors(&document);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert_eq!(
        named(&document, "V1.2.5"),
        [(
            "finding-1".into(),
            "cv.root-user".into(),
            Some("v2-cv.root".into())
        )]
    );
}

#[test]
fn sv_report_names_each_finding_behind_a_not_satisfied_requirement_as_report_json_does() {
    let sv = env!("CARGO_BIN_EXE_sv");
    let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-oscal-findings-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&scratch).ok();
    let app = scratch.join("app");
    std::fs::create_dir_all(&app).unwrap();
    // Two findings of one rule on two lines, so the two are told apart only by their fingerprints.
    std::fs::write(
        app.join("app.py"),
        "import hashlib\n\ndef a(b):\n    return hashlib.md5(b).hexdigest()\n\n\
         def c(d):\n    return hashlib.md5(d).hexdigest()\n",
    )
    .unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Shop\"\n[stack]\nlanguages = [\"python\"]\n[capabilities]\n\
         auth = false\n",
    )
    .unwrap();
    let oscal = scratch.join("oscal.json");
    let ran = Command::new(sv)
        .arg("report")
        .arg(&app)
        .arg("--no-tools")
        .arg("--oscal")
        .arg(&oscal)
        .env("XDG_CONFIG_HOME", scratch.join("config"))
        .env_remove("STACKVET_IMAGE")
        .output()
        .unwrap();
    assert!(
        oscal.exists(),
        "no OSCAL file: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let document = read(&oscal);
    let errors = schema_errors(&document);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let report = read(&app.join("stackvet-report").join("report.json"));

    // Every finding in report.json, by fingerprint, with its rule.
    let mut by_fingerprint = std::collections::BTreeMap::new();
    for f in report["findings"].as_array().unwrap() {
        if let Some(fp) = f["fingerprint"].as_str() {
            by_fingerprint.insert(fp.to_owned(), f["rule_id"].as_str().unwrap().to_owned());
        }
    }
    let result = &document["assessment-results"]["results"][0];
    let mut not_satisfied = 0;
    let mut fingerprints_named = 0;
    for finding in result["findings"].as_array().unwrap() {
        if finding["target"]["status"]["state"] != "not-satisfied" {
            continue;
        }
        not_satisfied += 1;
        let rid = finding["title"]
            .as_str()
            .unwrap()
            .split(':')
            .next()
            .unwrap();
        let row = report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == rid)
            .unwrap();
        let rules: Vec<&str> = row["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        assert_eq!(
            row["finding_fingerprints"].as_array().map_or(0, Vec::len),
            rules.len(),
            "{rid}: one fingerprint for each finding: {row}"
        );
        let names = named(&document, rid);
        assert!(
            !names.is_empty(),
            "{rid} is not satisfied and its observation names no finding"
        );
        assert_eq!(
            names.len(),
            rules.len(),
            "{rid}: {names:?} against {rules:?}"
        );
        for (i, (_, rule, fingerprint)) in names.iter().enumerate() {
            assert_eq!(rule, rules[i], "{rid}");
            if let Some(fp) = fingerprint {
                fingerprints_named += 1;
                assert_eq!(
                    by_fingerprint.get(fp),
                    Some(rule),
                    "{rid} names {fp}, which is not a finding of {rule} in report.json"
                );
            }
        }
    }
    // The setup worked: the weak hashes made a requirement need attention, and both are named.
    assert!(
        not_satisfied > 0,
        "no requirement needs attention: {}",
        report["requirements"]
    );
    assert!(
        fingerprints_named >= 2,
        "only {fingerprints_named} fingerprints named"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}
