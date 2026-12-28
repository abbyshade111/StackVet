//! Backlog 0995 and 0996 (ADR-156, Later, 28 December 2026), from one end to the other: what is signed in `sv review` is in
//! the OSCAL export of the next report with its own day, its words, and whose they are.

use super::signed::tests::{one_of_each, signs_all, sit};
use super::tests::{LINE, WHY};
use super::ticks::tests::{report_json, trust_review_key, write_report};
use serde_json::Value;

fn property<'a>(of: &'a Value, name: &str) -> Option<&'a str> {
    of["props"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

#[test]
fn what_was_signed_is_exported_as_the_persons_word_with_its_day() {
    let s = one_of_each("exported");
    std::fs::write(
        s.app().join("app.py"),
        format!("from flask import request, redirect\n\ndef go():\n    {LINE}\n"),
    )
    .unwrap();
    write_report(&s);
    let found = report_json(&s);
    let fingerprint = found["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "ast.open-redirect")
        .expect("the setup: the redirect is found")["fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();
    let accepted = s
        .manifest()
        .replace("\"false-alarm\"", "\"accepted-risk\"")
        // One that applies at this app's level.
        .replace("V8.3.3", "V2.2.2")
        .replace(
            &sv_check::review::named("ast.open-redirect", "app.py", LINE),
            &fingerprint,
        );
    std::fs::write(s.app().join("stackvet.toml"), accepted).unwrap();
    sit(&s, false, signs_all(&[""]));
    trust_review_key(&s);
    write_report(&s);

    let folder = s.app().join(sv_frameworks::names::REPORT_DIR);
    let document: Value =
        serde_json::from_str(&sv_cli::oscal::export(&folder, None).unwrap()).unwrap();
    let result = &document["assessment-results"]["results"][0];
    let observations = result["observations"].as_array().unwrap();
    let of = |title: &str| {
        observations
            .iter()
            .find(|o| o["title"].as_str().unwrap().starts_with(title))
            .unwrap_or_else(|| panic!("no observation {title}: {document:#}"))
    };
    let today = sv_check::advisories::Day::today().unwrap();
    let lapses = |on: sv_check::advisories::Day| {
        format!(
            "{}T23:59:59Z",
            on.plus(sv_check::review::CURRENT_FOR_DAYS).show()
        )
    };

    // The check by hand, made on the day its entry gives, not the day of the run.
    let hand = of("V2.3.4: by-hand");
    assert_eq!(hand["collected"], "2026-12-20T00:00:00Z");
    let made = sv_check::advisories::Day::parse("2026-12-20").unwrap();
    assert_eq!(hand["expires"], lapses(made).as_str());
    let says = hand["relevant-evidence"][0]["description"]
        .as_str()
        .unwrap();
    assert!(says.contains("booked the same seat"), "{says}");
    assert_eq!(
        property(&hand["relevant-evidence"][0], "sealed"),
        Some("signature")
    );

    // The confirmation and the time frames, on the day they were signed, as an answer to a design question and one in the notes are.
    let confirmed = of("V2.2.2: attested");
    assert_eq!(
        confirmed["collected"],
        format!("{}T00:00:00Z", today.show()).as_str()
    );
    assert_eq!(
        property(of("V15.1.1: documented"), "collected-from"),
        Some("day-recorded")
    );
    let signed = format!("{}T00:00:00Z", today.show());
    let design = of("V8.3.1: attested");
    assert_eq!(design["collected"], signed.as_str());
    assert!(design.get("expires").is_none(), "{design}");
    assert_eq!(property(design, "collected-from"), Some("day-recorded"));
    let says = design["relevant-evidence"][0]["description"]
        .as_str()
        .unwrap();
    assert!(says.contains("\"yes\" (app.py). Signed with"), "{says}");
    let notes = of("V6.1.1: documented");
    assert_eq!(notes["collected"], signed.as_str());
    assert_eq!(property(notes, "collected-from"), Some("day-recorded"));
    let says = notes["relevant-evidence"][0]["description"]
        .as_str()
        .unwrap();
    assert!(
        says.contains("security-notes.md") && says.contains("Its text is not in the report"),
        "{says}"
    );

    // The accepted risk, tied to its finding, whose requirement is still not satisfied.
    let risk = of("Risk accepted by a person for the app, not by an authorizing official");
    assert_eq!(
        property(risk, "finding-fingerprint"),
        Some(fingerprint.as_str())
    );
    assert_eq!(risk["expires"], lapses(today).as_str());
    let why = risk["relevant-evidence"][0]["description"]
        .as_str()
        .unwrap();
    assert!(why.contains(&WHY.replace('_', "\\_")), "{why}");
    let still = result["findings"].as_array().unwrap().iter().filter(|f| {
        f["related-observations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["observation-uuid"] == risk["uuid"])
    });
    let states: Vec<&Value> = still.map(|f| &f["target"]["status"]["state"]).collect();
    assert!(
        !states.is_empty() && states.iter().all(|s| *s == "not-satisfied"),
        "{states:?}"
    );
}
