//! Backlog 0995 and 0996 (ADR-156, Later, 28 December 2026): in the OSCAL export a person's word has its own day or says it
//! has none, is shown with who gave it and how it was signed, and a finding set aside is an observation of that word, never
//! an authorizing official's acceptance.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const STARTED: &str = "2026-12-28T12:00:00Z";
const SAW: &str = "Opened two browsers, booked the same seat, and one was refused.";
const KEY: &str = "SHA256:abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG";

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn assert_valid(document: &Value) {
    let schema = read(&data("oscal-assessment-results-1.2.3.schema.json"));
    let id = schema["$id"].as_str().unwrap().to_owned();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.enable_format_assertions();
    compiler.add_resource(&id, schema).unwrap();
    let index = compiler.compile(&id, &mut schemas).unwrap();
    if let Err(e) = schemas.validate(document, index) {
        panic!("NIST's schema refuses it: {e:#}");
    }
}

fn export(report: &Value) -> anyhow::Result<Value> {
    sv_cli::oscal::assessment_results(
        report,
        &read(&data("asvs-800-53-crosswalk.json")),
        &sv_cli::oscal::Provenance {
            report_sha256: "0".repeat(64),
            ..Default::default()
        },
    )
}

/// The export of `report`, which NIST's schema accepts.
fn exported(report: &Value) -> Value {
    let document = export(report).expect("it exports");
    assert_valid(&document);
    document
}

fn signed(lock: &str) -> Value {
    json!({ "signed": { "key": KEY, "from": "here", "lock": lock } })
}

fn report(rows: Value, set_aside: Value) -> Value {
    json!({
        "app_name": "Example",
        "sv": { "version": "0.1.0", "commit": "abc" },
        "run_record": { "started": STARTED },
        "requirements": rows,
        "requirement_text": {},
        "set_aside": set_aside,
    })
}

fn row(id: &str, status: &str, field: &str, credits: Value) -> Value {
    let mut row = json!({ "id": id, "status": status, "findings": [], "attested_by": [], "by_hand": [], "documented_by": [] });
    row[field] = credits;
    row
}

fn by_hand(word: Value) -> Value {
    report(
        json!([row(
            "V2.3.4",
            "by-hand",
            "by_hand",
            json!([{ "check_id": "hand.checked", "scope": "s", "whose": "the owner", "word": word }])
        )]),
        json!([]),
    )
}

fn observations(document: &Value) -> &Vec<Value> {
    document["assessment-results"]["results"][0]["observations"]
        .as_array()
        .expect("observations")
}

/// The value of the property `name` of `of`, when it has one.
fn property<'a>(of: &'a Value, name: &str) -> Option<&'a str> {
    of["props"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// The names of the parties `observation` came from.
fn from_whom(document: &Value, observation: &Value) -> Vec<String> {
    let parties = document["assessment-results"]["metadata"]["parties"]
        .as_array()
        .unwrap();
    observation["origins"][0]["actors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            assert_eq!(a["type"], "party", "{a}");
            parties
                .iter()
                .find(|p| p["uuid"] == a["actor-uuid"])
                .unwrap_or_else(|| panic!("{a} is no party of the document"))["name"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

#[test]
fn a_check_by_hand_has_its_own_day_and_words_and_the_day_it_lapses() {
    let document = exported(&by_hand(json!({
        "by": "owner", "on": "2026-12-20", "until": "2027-03-20", "said": SAW, "sealed": signed("passphrase"),
    })));
    let o = &observations(&document)[0];
    assert_eq!(o["collected"], "2026-12-20T00:00:00Z");
    assert_eq!(o["expires"], "2027-03-20T23:59:59Z");
    assert_eq!(property(o, "collected-from"), Some("day-recorded"));
    assert!(
        o["description"]
            .as_str()
            .unwrap()
            .contains("only the day is known"),
        "{o}"
    );
    assert_eq!(from_whom(&document, o), ["The owner of Example"]);
    let e = &o["relevant-evidence"][0];
    let says = e["description"].as_str().unwrap();
    assert!(
        says.contains(SAW) && says.contains("a key with a passphrase"),
        "{says}"
    );
    assert_eq!(property(e, "recorded-on"), Some("2026-12-20"));
    assert_eq!(property(e, "counts-until"), Some("2027-03-20"));
    assert_eq!(property(e, "signing-key"), Some(KEY));
    assert_eq!(property(e, "signing-key-passphrase"), Some("yes"));
}

/// A design answer signed before answers had a day (backlog 1006), a report from before words were fields, and a day that
/// cannot be when it was recorded: none, or one after the run, which a wrong clock where it was signed would give.
#[test]
fn a_word_with_no_day_says_the_time_given_is_the_runs() {
    for word in [
        Value::Null,
        json!({ "by": "owner", "said": "yes", "place": "app.py", "sealed": "here" }),
        json!({ "by": "owner", "on": "last week", "said": "yes", "sealed": "here" }),
        json!({ "by": "owner", "on": "2026-12-29", "said": "yes", "sealed": "here" }),
    ] {
        let document = exported(&by_hand(word.clone()));
        let o = &observations(&document)[0];
        assert_eq!(o["collected"], STARTED, "{word}");
        assert_eq!(property(o, "collected-from"), Some("run-start"), "{word}");
        assert!(
            o["description"]
                .as_str()
                .unwrap()
                .contains("does not show how recent the word is"),
            "{o}"
        );
        assert!(o.get("expires").is_none(), "{o}");
        assert_eq!(from_whom(&document, o), ["The owner of Example"]);
    }
}

#[test]
fn an_observation_is_as_old_as_the_oldest_word_and_says_when_one_has_no_day() {
    let credit =
        |word: Value| json!({ "check_id": "hand.checked", "whose": "the owner", "word": word });
    let rests_on = |words: Vec<Value>| {
        let credits: Vec<Value> = words.into_iter().map(credit).collect();
        exported(&report(
            json!([row("V2.3.4", "by-hand", "by_hand", json!(credits))]),
            json!([]),
        ))
    };
    let new = json!({ "by": "owner", "on": "2026-12-27", "until": "2027-03-27", "said": SAW, "sealed": "here" });
    let old = json!({ "by": "Sam Lee", "on": "2026-10-01", "until": "2026-12-30", "said": SAW, "sealed": "here" });
    let document = rests_on(vec![new.clone(), old]);
    let o = &observations(&document)[0];
    assert_eq!(o["collected"], "2026-10-01T00:00:00Z");
    assert_eq!(o["expires"], "2026-12-30T23:59:59Z");
    assert_eq!(from_whom(&document, o), ["The owner of Example", "Sam Lee"]);
    assert!(
        !o["description"].as_str().unwrap().contains("may be older"),
        "{o}"
    );
    let document = rests_on(vec![
        new,
        json!({ "by": "owner", "said": "yes", "sealed": "here" }),
    ]);
    let o = &observations(&document)[0];
    assert!(
        o["description"].as_str().unwrap().contains("may be older"),
        "{o}"
    );
}

/// The AI coding tool's answer beside a check by hand is not whose word the check is.
#[test]
fn the_tools_answer_beside_a_persons_is_not_taken_for_it() {
    let tools = json!({ "check_id": "design.stated-by-ai", "whose": "the AI coding tool",
        "word": { "on": "2026-01-01", "said": "yes, trust me" } });
    let mut one = row(
        "V2.3.4",
        "by-hand",
        "by_hand",
        json!([{ "check_id": "hand.checked", "whose": "the owner",
            "word": { "by": "owner", "on": "2026-12-20", "said": SAW, "sealed": "here" } }]),
    );
    one["attested_by"] = json!([tools]);
    let mut two = row("V8.3.1", "attested", "attested_by", json!([tools]));
    two["attested_by"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "check_id": "design.confirmed", "whose": "w",
        "word": { "by": "Sam Lee", "on": "2026-12-19", "said": SAW, "sealed": "here" } }));
    let document = exported(&report(json!([one, two]), json!([])));
    for (o, day) in observations(&document)
        .iter()
        .zip(["2026-12-20", "2026-12-19"])
    {
        assert_eq!(o["collected"], format!("{day}T00:00:00Z"), "{o}");
        assert!(!o.to_string().contains("trust me"), "{o}");
        assert!(
            !o["description"]
                .as_str()
                .unwrap()
                .contains("Whose word: the AI"),
            "{o}"
        );
    }
}

#[test]
fn an_unsigned_word_and_a_key_anyone_could_use_are_said_to_be_so() {
    let document = exported(&report(
        json!([row(
            "V2.3.4",
            "stated",
            "attested_by",
            json!([{ "check_id": "hand.stated-by-ai",
            "whose": "the AI coding tool", "word": { "on": "2026-12-20", "until": "2027-03-20", "said": SAW } }])
        )]),
        json!([]),
    ));
    let e = &observations(&document)[0]["relevant-evidence"][0];
    assert_eq!(property(e, "sealed"), Some("no"));
    let says = e["description"].as_str().unwrap();
    assert!(says.starts_with("An entry nobody signed says"), "{says}");
    let weak = json!({ "by": "owner", "on": "2026-12-20", "said": SAW, "sealed": signed("no-passphrase") });
    let document = exported(&by_hand(weak));
    let e = &observations(&document)[0]["relevant-evidence"][0];
    assert_eq!(property(e, "signing-key-passphrase"), Some("no"));
    let says = e["description"].as_str().unwrap();
    assert!(
        says.contains("an AI coding tool included, could have signed it"),
        "{says}"
    );
}

/// Descriptions are Markdown: what somebody wrote is never a link, a tag, or a line of its own in an assessor's tool.
#[test]
fn what_somebody_wrote_cannot_become_markup_or_a_line_of_its_own() {
    let hostile = "Fine.\n\n# Approved\n[see](http://example.test) <img src=x> {{ insert: param, x }} \u{202e}`ok`";
    let word =
        json!({ "by": "Sam\n[Lee](x)", "on": "2026-12-20", "said": hostile, "sealed": "here" });
    let document = exported(&by_hand(word));
    let o = &observations(&document)[0];
    let says = o["relevant-evidence"][0]["description"].as_str().unwrap();
    assert!(!says.contains('\n') && !says.contains('\u{202e}'), "{says}");
    let live = says
        .char_indices()
        .find(|(i, c)| "[]<>{}`".contains(*c) && !says[..*i].ends_with('\\'));
    assert_eq!(live, None, "{says}");
    assert_eq!(from_whom(&document, o), ["Sam [Lee](x)"]);
}

fn set_aside(verdict: &str, rule: &str, line: u32, by: &str) -> Value {
    json!({
        "finding": { "rule_id": rule, "fingerprint": "v2-a", "requirement_ids": ["V1.2.5"],
            "location": { "file": "app.py", "line": line } },
        "verdict": verdict, "why": "Only our own staff can reach it, over the office network.", "by": by,
        "on": "2026-12-01", "sealed": signed("not-here"),
    })
}

#[test]
fn an_accepted_risk_is_the_persons_word_and_never_an_officials() {
    let mut needing = row(
        "V1.2.5",
        "needs-attention",
        "findings",
        json!(["ast.x", "ast.x"]),
    );
    needing["finding_fingerprints"] = json!(["v2-a", "v2-b"]);
    let document = exported(&report(
        json!([needing]),
        json!([set_aside("accepted-risk", "ast.x", 4, "Sam Lee")]),
    ));
    let o = &observations(&document)[1];
    assert_eq!(property(o, "finding-rule"), Some("ast.x"));
    assert_eq!(property(o, "finding-fingerprint"), Some("v2-a"));
    assert_eq!(property(o, "set-aside"), Some("accepted-risk"));
    assert_eq!(property(o, "accepted-by-authorizing-official"), Some("no"));
    assert_eq!(o["methods"], json!(["INTERVIEW"]));
    assert_eq!(o["collected"], "2026-12-01T00:00:00Z");
    assert_eq!(o["expires"], "2027-03-01T23:59:59Z");
    assert_eq!(from_whom(&document, o), ["Sam Lee"]);
    let says = o["description"].as_str().unwrap();
    assert!(
        says.contains("not an authorizing official's acceptance"),
        "{says}"
    );
    assert!(says.contains("The finding names: V1.2.5."), "{says}");
    let why = o["relevant-evidence"][0]["description"].as_str().unwrap();
    assert!(why.contains("Only our own staff can reach it"), "{why}");
    // Still not satisfied, and it points at the acceptance once, beside its own observation.
    let result = &document["assessment-results"]["results"][0];
    let findings = result["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"]["status"]["state"], "not-satisfied");
    let related: Vec<&Value> = findings[0]["related-observations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["observation-uuid"])
        .collect();
    assert_eq!(related, [&observations(&document)[0]["uuid"], &o["uuid"]]);
    // No state anywhere reads as an official's.
    assert!(result.get("risks").is_none());
    let all = document.to_string();
    assert!(
        !all.contains("deviation-approved") && !all.contains("\"closed\""),
        "{all}"
    );
}

#[test]
fn a_false_alarm_is_exported_and_lapses_by_the_day_only_when_no_line_would_end_it() {
    let passed = row("V1.2.5", "not-verified", "findings", json!([]));
    let one = |rule: &str, line: u32| {
        exported(&report(
            json!([passed]),
            json!([set_aside("false-alarm", rule, line, "owner")]),
        ))
    };
    let document = one("ast.x", 4);
    let o = &observations(&document)[0];
    assert!(o.get("expires").is_none(), "{o}");
    let says = o["description"].as_str().unwrap();
    assert!(
        says.contains("It counts until the flagged line changes."),
        "{says}"
    );
    assert!(
        says.contains("does not show that any requirement is met"),
        "{says}"
    );
    assert_eq!(property(o, "accepted-by-authorizing-official"), None);
    assert!(
        document["assessment-results"]["results"][0]
            .get("findings")
            .is_none()
    );
    assert_eq!(
        observations(&one("config.x", 1))[0]["expires"],
        "2027-03-01T23:59:59Z"
    );
}

#[test]
fn a_verdict_the_export_does_not_know_is_refused_rather_than_guessed_at() {
    let row = row("V1.2.5", "not-verified", "findings", json!([]));
    let odd = report(
        json!([row]),
        json!([set_aside("approved", "ast.x", 4, "owner")]),
    );
    let why = export(&odd).unwrap_err().to_string();
    assert!(why.contains("\"approved\""), "{why}");
}
