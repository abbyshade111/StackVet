//! What `sv compare --json` says, field by field, and what it says it does not know (backlog 0999).

use super::*;
use std::path::PathBuf;

fn report(requirements: Value) -> Value {
    json!({
        "app_name": "Booking", "target_level": 1,
        "sv": {"version": "0.1.0", "commit": "abcdef0123456789"},
        "run_record": {"started": "2026-10-10T10:00:00Z", "started_unix_ms": 1, "securevibe_toml_sha256": "t",
                       "inputs": {"sv_data_sha256": "d"}},
        "counts": {}, "findings": [], "requirements": requirements, "claims": [], "examined": [],
        "declared": {"data_categories": null, "outside_services": null, "outside_services_not_named": 0},
    })
}

fn compared(older: Value, newer: Value) -> Value {
    let side = |json| Side {
        folder: PathBuf::from("/reports/one"),
        json,
        sealed: Ok(()),
    };
    json(&side(older), &side(newer), &crosswalk().unwrap())
}

fn one(id: &str, status: &str) -> Value {
    json!({"id": id, "status": status})
}

#[test]
fn each_requirement_says_how_it_changed_and_what_to_read_again() {
    // V1.2.4 relates to SI-10(6), V1.1.1 was read and relates to none, and C2.1.1 is not in the crosswalk.
    let said = compared(
        report(json!([
            one("V1.1.2", "checked"),
            one("V1.1.1", "checked"),
            one("V1.2.3", "not-verified")
        ])),
        report(json!([
            one("V1.1.1", "not-verified"),
            one("V1.2.3", "not-verified"),
            one("V1.2.4", "not-verified"),
            one("C2.1.1", "not-verified"),
        ])),
    );
    let of = |id: &str| -> Value {
        let all = said["requirements"].as_array().unwrap();
        all.iter()
            .find(|r| r["id"] == id)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(of("V1.2.4")["change"], "began-to-apply");
    assert_eq!(of("V1.2.4")["then"], Value::Null);
    assert_eq!(of("V1.2.4")["now"], "not-verified");
    assert_eq!(of("V1.1.2")["change"], "stopped-applying");
    assert_eq!(of("V1.1.1")["change"], "moved");
    assert_eq!(of("V1.2.3"), Value::Null, "it did not move");
    assert_eq!(
        of("V1.1.1")["nist_800_53"],
        json!([]),
        "read, and none asks the same"
    );
    assert_eq!(
        of("C2.1.1")["nist_800_53"],
        Value::Null,
        "not in the crosswalk"
    );
    assert_eq!(
        said["read_again"],
        json!([{"control": "si-10.6", "label": "SI-10(6)", "title": "Injection Prevention", "because": ["V1.2.4"]}])
    );
    let not_known = said["not_known"].to_string();
    assert!(
        not_known.contains("controls 1 of the requirements"),
        "{not_known}"
    );
}

/// ADR-169: the file is read by a program that opens a review, so nothing in it may read as a control being met.
#[test]
fn no_control_is_called_met_or_unmet() {
    let said = compared(
        report(json!([one("V1.2.4", "not-verified")])),
        report(json!([one("V1.2.4", "checked")])),
    );
    let control = said["read_again"][0].as_object().unwrap();
    let fields: Vec<&String> = control.keys().collect();
    assert_eq!(fields, ["because", "control", "label", "title"]);
    assert!(
        said["what_this_is"]
            .as_str()
            .unwrap()
            .contains("not said to be met or unmet")
    );
}

#[test]
fn an_answer_that_changed_is_named_and_one_that_did_not_is_not() {
    let claim = |name: &str, claimed: Value, code: Value| json!({"name": name, "claimed": claimed, "found_in_code": code});
    let mut older = report(json!([one("V1.1.1", "checked")]));
    let mut newer = older.clone();
    older["claims"] = json!([
        claim("oauth", json!(false), json!(null)),
        claim("mcp", json!(null), json!(false)),
        claim("uploads", json!(true), json!(true))
    ]);
    newer["claims"] = json!([
        claim("oauth", json!(true), json!(null)),
        claim("mcp", json!(null), json!(true)),
        claim("uploads", json!(true), json!(true))
    ]);
    let said = compared(older.clone(), newer);
    assert_eq!(
        said["what_the_app_is"]["answers"],
        json!([
            {"name": "mcp", "then": {"stackvet_toml": null, "code": false}, "now": {"stackvet_toml": null, "code": true}},
            {"name": "oauth", "then": {"stackvet_toml": false, "code": null}, "now": {"stackvet_toml": true, "code": null}},
        ])
    );
    // A report that keeps no answers: not known, and said, never "nothing changed".
    let mut without = older.clone();
    without.as_object_mut().unwrap().remove("claims");
    let said = compared(without, older);
    assert_eq!(said["what_the_app_is"]["answers"], Value::Null);
    assert!(
        said["not_known"]
            .to_string()
            .contains("does not keep the answers")
    );
}

#[test]
fn a_new_kind_of_data_and_a_new_service_are_named() {
    let mut older = report(json!([one("V1.1.1", "checked")]));
    let mut newer = older.clone();
    older["declared"] = json!({"data_categories": ["contact", "location"], "outside_services": null, "outside_services_not_named": 0});
    newer["declared"] = json!({"data_categories": [" Contact", "health"], "outside_services": ["api.example.com"], "outside_services_not_named": 1});
    let said = compared(older, newer);
    let is = &said["what_the_app_is"];
    assert_eq!(is["data_categories"]["new"], json!(["health"]));
    assert_eq!(is["data_categories"]["gone"], json!(["location"]));
    // Nobody had answered: null on that side, and what is there now is new.
    assert_eq!(is["outside_services"]["then"], Value::Null);
    assert_eq!(is["outside_services"]["new"], json!(["api.example.com"]));
    assert!(
        said["not_known"]
            .to_string()
            .contains("1 of the entries under external-apis")
    );
}

#[test]
fn a_report_from_before_the_lists_were_kept_is_not_one_with_nothing_new() {
    let newer = report(json!([one("V1.1.1", "checked")]));
    let mut older = newer.clone();
    older.as_object_mut().unwrap().remove("declared");
    for (a, b) in [(older.clone(), newer.clone()), (newer, older)] {
        let said = compared(a, b);
        assert_eq!(said["what_the_app_is"]["data_categories"], Value::Null);
        assert_eq!(said["what_the_app_is"]["outside_services"], Value::Null);
        assert_eq!(said["not_known"].as_array().unwrap().len(), 2, "{said:#}");
    }
}

#[test]
fn which_requirements_moved_is_null_when_a_report_lists_none() {
    let said = compared(report(json!([])), report(json!([one("V1.2.4", "checked")])));
    assert_eq!(said["requirements"], Value::Null);
    assert_eq!(said["read_again"], Value::Null);
    assert!(
        said["not_known"]
            .to_string()
            .contains("which requirements moved")
    );
}

/// ADR-169: a finding that is gone since nothing looked for it must not read as one that was fixed.
#[test]
fn a_finding_that_is_gone_says_whether_it_was_looked_for() {
    let finding = |rule: &str| json!({"fingerprint": rule, "rule_id": rule, "severity": "high", "title": rule});
    let mut older = report(json!([one("V1.1.1", "checked")]));
    let mut newer = older.clone();
    older["findings"] = json!([
        finding("ast.a"),
        finding("ast.slow.b"),
        finding("bandit.c"),
        finding("other.d")
    ]);
    newer["findings"] = json!([finding("ast.new")]);
    newer["examined"] = json!([
        {"rules": "ast.slow.", "state": "partly"}, {"rules": "ast.", "state": "ran"},
        {"rules": "bandit.", "state": "not-run"}, {"rules": "", "state": "ran"},
    ]);
    let said = compared(older.clone(), newer.clone());
    let gone: Vec<(&str, &str)> = (said["findings"]["gone"].as_array().unwrap().iter())
        .map(|f| {
            (
                f["rule_id"].as_str().unwrap(),
                f["looked_for"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        gone,
        [
            ("ast.a", "ran"),
            ("ast.slow.b", "partly"),
            ("bandit.c", "not-run"),
            ("other.d", "not-run")
        ]
    );
    assert_eq!(said["findings"]["new"][0]["fingerprint"], "ast.new");
    newer.as_object_mut().unwrap().remove("examined");
    let said = compared(older, newer);
    assert_eq!(said["findings"]["gone"][0]["looked_for"], Value::Null);
}

#[test]
fn what_could_mislead_is_said_as_the_words_say_it() {
    let older = report(json!([one("V1.1.1", "checked")]));
    let mut newer = older.clone();
    assert_eq!(compared(older.clone(), older.clone())["alike"], true);
    assert_eq!(
        compared(older.clone(), older.clone())["cautions"],
        json!([])
    );
    newer["target_level"] = json!(2);
    let said = compared(older, newer);
    assert_eq!(said["alike"], false);
    assert_eq!(
        (&said["older"]["level"], &said["newer"]["level"]),
        (&json!(1), &json!(2))
    );
    assert!(
        said["cautions"][0]
            .as_str()
            .unwrap()
            .contains("held to a different level")
    );
}
