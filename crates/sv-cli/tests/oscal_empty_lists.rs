//! The OSCAL export leaves out a list it would write empty (backlog 0841). OSCAL has no empty list: every array in
//! NIST's schema has `minItems: 1`, so a result with no finding leaves `findings` out, and one with nothing observed
//! leaves `observations` out. A report whose rows make no finding (a small tool, a library, a folder of configuration)
//! is common, and its export must still be a document the schema accepts, for `sv`'s report and for `cv`'s.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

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
    let id = schema["$id"]
        .as_str()
        .expect("the schema names itself")
        .to_owned();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.enable_format_assertions();
    compiler
        .add_resource(&id, schema)
        .expect("the schema loads");
    let index = compiler
        .compile(&id, &mut schemas)
        .expect("the schema compiles");
    match schemas.validate(document, index) {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(str::to_owned).collect(),
    }
}

/// A report of `tool` whose ASVS rows are at `statuses`, none of which need make a finding.
fn report(tool: &str, statuses: &[(&str, &str)]) -> Value {
    let rows: Vec<Value> = statuses
        .iter()
        .map(|(id, status)| {
            let mut r = json!({
                "id": id, "chapter": "x", "level": 1, "status": status, "findings": [], "information": [],
                "checked_by": [], "supported_by": [], "tested_by": [], "documented_by": [], "attested_by": [], "by_hand": [],
            });
            if *status != "not-verified" {
                r["checked_by"] = json!([{ "check_id": format!("check.{id}"), "scope": "app" }]);
            }
            r
        })
        .collect();
    let text: serde_json::Map<String, Value> = statuses
        .iter()
        .map(|(id, _)| ((*id).to_owned(), json!("The requirement's words.")))
        .collect();
    let mut report = json!({
        "app_name": "Example",
        "target_level": 1,
        "run_record": { "started": "2026-12-21T12:00:00Z", "started_unix_ms": 0, "securevibe_toml_sha256": "x", "run_id": "0123456789ab" },
        "requirements": rows,
        "requirement_text": text,
    });
    if tool == "cv" {
        report["tool"] = json!("cv");
        report["version"] = json!("0.1.0");
        report["commit"] = json!("abc");
    } else {
        report["sv"] = json!({ "version": "0.1.0", "commit": "abc", "uncommitted_changes": false });
    }
    report
}

fn export_of(report: &Value) -> Value {
    sv_cli::oscal::assessment_results(
        report,
        &read(&data("asvs-800-53-crosswalk.json")),
        &sv_cli::oscal::Provenance {
            report_sha256: "0".repeat(64),
            seal: Some("v1:key:mac".to_owned()),
            app_commit: None,
            image: None,
        },
    )
    .expect("it exports")
}

fn result(document: &Value) -> &serde_json::Map<String, Value> {
    document["assessment-results"]["results"][0]
        .as_object()
        .unwrap()
}

#[test]
fn a_report_that_concludes_nothing_exports_with_no_findings_key_and_the_schema_accepts_it() {
    for tool in ["sv", "cv"] {
        let document = export_of(&report(
            tool,
            &[("V6.2.1", "checked-in-part"), ("V3.4.1", "not-verified")],
        ));
        let errors = schema_errors(&document);
        assert!(errors.is_empty(), "{tool}: {}", errors.join("\n"));
        let result = result(&document);
        assert!(
            !result.contains_key("findings"),
            "{tool}: {:?}",
            result.get("findings")
        );
        // What was observed is still there: only the empty list goes.
        assert_eq!(
            result["observations"].as_array().map(Vec::len),
            Some(1),
            "{tool}"
        );
    }
}

#[test]
fn a_report_that_observed_nothing_exports_with_neither_list_and_the_schema_accepts_it() {
    for tool in ["sv", "cv"] {
        let document = export_of(&report(
            tool,
            &[("V6.2.1", "not-verified"), ("V3.4.1", "not-verified")],
        ));
        let errors = schema_errors(&document);
        assert!(errors.is_empty(), "{tool}: {}", errors.join("\n"));
        let result = result(&document);
        assert!(!result.contains_key("findings"), "{tool}");
        assert!(!result.contains_key("observations"), "{tool}");
        // The objectives are still listed, so the reader sees what was in scope and that nothing was concluded.
        assert_eq!(
            document["assessment-results"]["local-definitions"]["objectives-and-methods"]
                .as_array()
                .map(Vec::len),
            Some(2),
            "{tool}"
        );
    }
}

#[test]
fn the_schema_refuses_an_empty_findings_list_so_these_tests_can_fail() {
    // The break this item was filed for, put back by hand: the schema must refuse it, or the tests above prove nothing.
    let mut document = export_of(&report("sv", &[("V6.2.1", "checked-in-part")]));
    document["assessment-results"]["results"][0]["findings"] = json!([]);
    assert!(
        !schema_errors(&document).is_empty(),
        "the schema accepted an empty findings list"
    );
}
