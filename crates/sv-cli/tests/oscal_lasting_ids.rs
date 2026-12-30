//! The OSCAL export names the same thing the same way in every report of an app, and says what was found in words as
//! well as in properties (backlog 1049; ADR-156, Later, 30 December 2026). Somebody who signs that they have looked at a
//! finding names it by its uuid or by its target, and their signature covers its words: the first has to last, and the
//! second has to change when one flaw is exchanged for another.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `report` exported, from a `report.json` whose SHA-256 is `sha` 64 times over; NIST's schema accepts it.
fn export(report: &Value, sha: &str) -> Value {
    let document = sv_cli::oscal::assessment_results(
        report,
        &read(&data("asvs-800-53-crosswalk.json")),
        &sv_cli::oscal::Provenance {
            report_sha256: sha.repeat(64),
            ..Default::default()
        },
    )
    .expect("it exports");
    let schema = read(&data("oscal-assessment-results-1.2.3.schema.json"));
    let id = schema["$id"].as_str().unwrap().to_owned();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.enable_format_assertions();
    compiler.add_resource(&id, schema).unwrap();
    let index = compiler.compile(&id, &mut schemas).unwrap();
    if let Err(e) = schemas.validate(&document, index) {
        panic!("NIST's schema: {e:#}");
    }
    document
}

/// A finding as `report.json` holds it.
fn finding(rule: &str, fingerprint: &str, title: &str) -> Value {
    json!({ "rule_id": rule, "fingerprint": fingerprint, "title": title, "requirement_ids": ["V1.2.5"],
        "location": { "file": "app.py", "line": 4 } })
}

fn set_aside(verdict: &str, finding: Value) -> Value {
    json!({ "finding": finding, "verdict": verdict, "why": "Only our own staff can reach it.", "by": "Sam Lee",
        "on": "2026-12-01", "sealed": { "how": "no" } })
}

/// A report of `app` in which `findings` count against V1.2.5, with rows for the other observers.
fn report(app: &str, findings: &[Value], set_aside: &[Value]) -> Value {
    let each = |key: &str| -> Vec<Value> { findings.iter().map(|f| f[key].clone()).collect() };
    let word = |whose: &str| json!([{ "check_id": "q", "scope": "app", "whose": whose }]);
    json!({
        "app_name": app,
        "sv": { "version": "0.4.0", "commit": "abc" },
        "run_record": { "started": "2026-12-30T12:00:00Z" },
        "requirements": [
            { "id": "V1.2.5", "status": "needs-attention", "findings": each("rule_id"),
              "finding_fingerprints": each("fingerprint") },
            { "id": "V6.2.1", "status": "checked", "checked_by": [{ "check_id": "c", "scope": "app" }] },
            { "id": "V8.2.1", "status": "app-tested", "tested_by": [{ "check_id": "t", "scope": "app" }] },
            { "id": "V8.3.1", "status": "attested", "attested_by": word("the owner") },
            { "id": "V8.2.2", "status": "stated", "attested_by": word("the AI coding tool") },
        ],
        "requirement_text": {},
        "findings": findings,
        "set_aside": set_aside,
    })
}

/// The same report as `cv` writes it.
fn as_cv(mut report: Value) -> Value {
    report["tool"] = json!("cv");
    report["version"] = json!("0.4.0");
    report["commit"] = json!("abc");
    report
}

fn two() -> Vec<Value> {
    vec![
        finding("ast.shell-command", "v2-a", "A command built from input"),
        finding("ast.shell-command", "v2-b", "Another command"),
    ]
}

/// Every uuid `document` gives something, in the order written; those that point at another are under other names.
fn given(document: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => o.iter().for_each(|(k, v)| match (k.as_str(), v.as_str()) {
                ("uuid", Some(uuid)) => out.push(uuid.to_owned()),
                _ => walk(v, out),
            }),
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(document, &mut out);
    out
}

fn result(document: &Value) -> &Value {
    &document["assessment-results"]["results"][0]
}

/// The finding and the observation of V1.2.5, which every report here has first.
fn about(document: &Value) -> (&Value, &Value) {
    let (f, o) = (
        &result(document)["findings"][0],
        &result(document)["observations"][0],
    );
    assert_eq!(f["target"]["target-id"], "v1.2.5_obj");
    assert_eq!(o["title"], "V1.2.5: needs-attention");
    (f, o)
}

fn properties<'a>(observation: &'a Value, name: &str) -> Vec<&'a str> {
    observation["props"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["name"] == name)
        .map(|p| p["value"].as_str().unwrap())
        .collect()
}

#[test]
fn two_reports_of_one_app_share_every_uuid_but_the_documents_and_the_results() {
    let aside = [set_aside("accepted-risk", two()[0].clone())];
    let this = export(&report("Shop", &two(), &aside), "0");
    let mut later = report("Shop", &two(), &aside);
    later["run_record"]["started"] = json!("2027-01-06T12:00:00Z");
    let next = export(&later, "1");

    let of_the_run = |d: &Value| {
        [
            d["assessment-results"]["uuid"].as_str().unwrap().to_owned(),
            result(d)["uuid"].as_str().unwrap().to_owned(),
        ]
    };
    for uuid in of_the_run(&this) {
        assert!(
            !given(&next).contains(&uuid),
            "a uuid of the run is in both reports"
        );
    }
    let lasting = |d: &Value| -> Vec<String> {
        given(d)
            .into_iter()
            .filter(|u| !of_the_run(d).contains(u))
            .collect()
    };
    // Two findings, six observations, three components, a platform, two people, and three resources.
    assert_eq!(lasting(&this).len(), 17);
    assert_eq!(lasting(&this), lasting(&next));
    assert_eq!(about(&this).0["origins"], about(&next).0["origins"]);
    // The same report still exports to the same bytes.
    assert_eq!(
        this.to_string(),
        export(&report("Shop", &two(), &aside), "0").to_string()
    );
}

#[test]
fn another_app_and_another_tool_share_no_uuid_with_this_one() {
    let shop = report("Shop", &two(), &[]);
    let all = [
        export(&shop, "0"),
        export(&report("Shop 2", &two(), &[]), "1"),
        export(&as_cv(shop), "0"),
    ];
    let mut seen = BTreeSet::new();
    for uuid in all.iter().flat_map(given) {
        assert!(seen.insert(uuid), "a uuid is given twice");
    }
}

#[test]
fn a_report_that_names_no_app_shares_no_uuid_with_the_next() {
    for name in [json!(null), json!(""), json!("  ")] {
        let mut unnamed = report("Shop", &two(), &[]);
        unnamed["app_name"] = name;
        let one: BTreeSet<String> = given(&export(&unnamed, "0")).into_iter().collect();
        let two: BTreeSet<String> = given(&export(&unnamed, "1")).into_iter().collect();
        assert!(one.is_disjoint(&two), "{}", unnamed["app_name"]);
    }
}

#[test]
fn one_flaw_exchanged_for_another_keeps_the_uuid_and_changes_the_words_of_both() {
    let mut after = two();
    after[1] = finding("ast.shell-command", "v2-c", "Another command");
    let (before, after) = (
        export(&report("Shop", &two(), &[]), "0"),
        export(&report("Shop", &after, &[]), "1"),
    );
    let ((f, o), (f2, o2)) = (about(&before), about(&after));
    assert_eq!((&f["uuid"], &o["uuid"]), (&f2["uuid"], &o2["uuid"]));
    for (one, two) in [(f, f2), (o, o2)] {
        let (one, two) = (
            one["description"].as_str().unwrap(),
            two["description"].as_str().unwrap(),
        );
        let listed = "Findings named against it in the report: 2. By rule and fingerprint: ast.shell-command (v2-a), \
                      ast.shell-command";
        assert!(one.contains(&format!("{listed} (v2-b).")), "{one}");
        assert!(two.contains(&format!("{listed} (v2-c).")), "{two}");
    }
    assert_eq!(properties(o2, "finding-fingerprint"), ["v2-a", "v2-c"]);
    let says = before["assessment-results"]["metadata"]["remarks"]
        .as_str()
        .unwrap();
    assert!(says.contains("does not say what was found"), "{says}");
}

#[test]
fn the_same_flaws_found_in_another_order_or_retitled_read_the_same() {
    let mut moved = two();
    moved.push(finding("ast.eval", "", "Input run as code"));
    let here = export(&report("Shop", &moved, &[]), "0");
    moved.reverse();
    let there = export(&report("Shop", &moved, &[]), "0");
    assert_eq!(about(&here), about(&there));
    let says = about(&here).0["description"].as_str().unwrap();
    assert!(
        says.contains("ast.eval (no fingerprint), ast.shell-command (v2-a), "),
        "{says}"
    );

    // A new sv may word a title another way: only the property for reading says so.
    for f in &mut moved {
        f["title"] = json!("Reworded");
    }
    let reworded = export(&report("Shop", &moved, &[]), "0");
    let ((f, o), (f2, o2)) = (about(&here), about(&reworded));
    assert_eq!(f, f2);
    assert_eq!(o["description"], o2["description"]);
    assert_eq!(properties(o2, "finding-title"), ["Reworded"; 3]);
}

#[test]
fn a_title_is_made_safe_and_is_left_out_where_it_may_be_another_findings() {
    let findings = [
        finding("ast.eval", "v2-a", "Input\nrun as \u{202e}code"),
        finding("semgrep.x", "", "One of two"),
        finding("semgrep.x", "", "The other"),
    ];
    let document = export(&report("Shop", &findings, &[]), "0");
    let (_, o) = about(&document);
    assert_eq!(
        properties(o, "finding-title"),
        ["Input run as \\u{202e}code"]
    );
    assert_eq!(properties(o, "finding-rule").len(), 3);
}

#[test]
fn a_finding_set_aside_is_known_by_what_it_is_and_not_by_its_place() {
    let aside = |rule: &str, fingerprint: &str| {
        set_aside("false-alarm", finding(rule, fingerprint, "A title"))
    };
    let uuids = |entries: &[Value]| -> Vec<String> {
        let document = export(&report("Shop", &two(), entries), "0");
        let all = given(&document);
        let once: BTreeSet<&String> = all.iter().collect();
        assert_eq!(once.len(), all.len(), "a uuid is given twice");
        result(&document)["observations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| !properties(o, "set-aside").is_empty())
            .map(|o| o["uuid"].as_str().unwrap().to_owned())
            .collect()
    };
    let alone = uuids(&[aside("ast.x", "v2-x")]);
    let second = uuids(&[aside("ast.a", "v2-y"), aside("ast.x", "v2-x")]);
    assert_eq!(alone[0], second[1]);
    assert_ne!(second[0], second[1]);
    // The same finding with another verdict is another word about it.
    let accepted = uuids(&[set_aside(
        "accepted-risk",
        finding("ast.x", "v2-x", "A title"),
    )]);
    assert_ne!(alone, accepted);
    // Alike in verdict, rule, and fingerprint: still one uuid each (`uuids` asserts it).
    assert_eq!(uuids(&[aside("ast.x", ""), aside("ast.x", "")]).len(), 2);
}

#[test]
fn cvs_findings_have_their_titles_from_its_own_checks_and_from_the_outside_tools() {
    let mut report = as_cv(report("Shop", &two(), &[]));
    let all = report
        .as_object_mut()
        .unwrap()
        .remove("findings")
        .expect("the setup: the findings were at the top");
    report["checked"] = json!({ "findings": [all[0]] });
    report["outside_tools"] = json!({ "findings": [all[1]] });
    let document = export(&report, "0");
    assert_eq!(
        properties(about(&document).1, "finding-title"),
        ["A command built from input", "Another command"]
    );
}
