//! Backlog 0993 (ADR-175, decision 1): before it asks anything, `sv review` says what waits, by kind and count, which
//! findings it will not ask about, and what the last report did not look for.

use super::super::tests::{LINE, Scratch, WHY, proposal};
use super::*;

/// An app with two findings that count, and a sealed report that found them with no advisories and no outside tools.
fn two_findings(name: &str) -> Scratch {
    let (s, _) = ticks::tests::with_report(name);
    std::fs::write(
        s.app().join("app.py"),
        format!("import hashlib\nfrom flask import request, redirect\n\ndef go():\n    {LINE}\n\ndef h(p):\n    return hashlib.md5(p).hexdigest()\n"),
    )
    .unwrap();
    ticks::tests::write_report(&s);
    s
}

fn report(s: &Scratch) -> serde_json::Value {
    sealed_report(&s.app().join(sv_frameworks::names::REPORT_DIR)).expect("the setup: a report")
}

#[test]
fn what_waits_and_what_is_never_asked_about_are_said_first() {
    let s = two_findings("opening");
    let found = report(&s)["findings"].as_array().unwrap().clone();
    let redirect = found
        .iter()
        .find(|f| f["rule_id"] == "ast.open-redirect")
        .expect("the setup: the redirect is found");
    assert!(found.len() >= 2, "the setup: another finding: {found:?}");
    // One of them has an entry, not signed yet.
    let entry = proposal(WHY).replace(
        &sv_check::review::named("ast.open-redirect", "app.py", LINE),
        redirect["fingerprint"].as_str().unwrap(),
    );
    std::fs::write(s.app().join("stackvet.toml"), s.manifest() + &entry).unwrap();
    let (result, out) = s.run("");
    result.unwrap();
    let first = out
        .find("[1 of 1]")
        .expect("the setup: the entry is asked about");
    let opening = &out[..first];
    assert!(
        opening.contains("What there is to go through:\n  1 finding set aside in stackvet.toml\n"),
        "{out}"
    );
    let left = found.len() - 1;
    assert!(
        opening.contains(&format!("Not asked about here: {left} finding")),
        "{left} without an entry:\n{out}"
    );
    assert!(
        opening.contains("known vulnerabilities in the app's packages: "),
        "{out}"
    );
    assert!(opening.contains("checks only you can make"), "{out}");
    assert!(
        opening.contains("to go through") && opening.contains("before going live, to tick"),
        "{out}"
    );
}

#[test]
fn what_a_report_did_not_look_for_is_named_with_why_those_with_one_reason_together() {
    let report = serde_json::json!({ "examined": [
        { "rules": "sbom.", "state": "ran" },
        { "rules": "advisory.", "state": "partly", "why": "two lockfiles were not read" },
        { "rules": "bandit.", "outside_tool": "Bandit", "state": "not-run", "why": "left out" },
        { "rules": "semgrep.", "outside_tool": "Semgrep", "state": "not-run", "why": "left out" },
        { "rules": "gosec.", "outside_tool": "gosec", "state": "nothing-to-examine", "why": "no Go" },
        { "rules": "secrets.", "state": "not-run" },
    ]});
    assert_eq!(
        not_looked_for(&report),
        [
            "known vulnerabilities in the app's packages (in part): two lockfiles were not read",
            "Bandit, Semgrep: left out",
            "keys and passwords in the code: the report does not say why",
        ]
    );
}
