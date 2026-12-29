//! Backlog 0888: a Firebase rule that asks only that somebody has signed in is a finding, however it is written, and one
//! that goes on to ask whose record it is draws nothing.

use super::unread_tests::{found, report_of};
use super::*;

const NOTES: &str = "/notes/{id}";

fn firestore(allow: &str, functions: &str) -> ConfigReport {
    let text = format!(
        "rules_version = '2';\nservice cloud.firestore {{\n  match /databases/{{db}}/documents {{\n{functions}\n    \
         match {NOTES} {{\n      {allow}\n    }}\n  }}\n}}\n"
    );
    report_of(&[("firestore.rules", &text)])
}

#[test]
fn a_rule_that_asks_only_for_a_sign_in_is_found_in_each_way_it_is_written() {
    for condition in [
        "request.auth != null",
        "request.auth!=null",
        "(request.auth != null)",
        "(request.auth != null) || (request.auth.uid == id)",
        "null != request.auth",
        "request.auth.uid != null",
        "request.auth != null && request.auth.uid != null",
        "request.auth != null && request.auth.token.email_verified",
        "request.auth != null && request.auth.token.email_verified == true",
        "request.auth != null &&\n        true",
        // One way in that anybody signed in has is enough, whatever the other asks.
        "request.auth.uid == resource.data.owner || request.auth != null",
        // Signed in, until a day.
        "request.auth != null && request.time < timestamp.date(2027, 1, 1)",
    ] {
        let report = firestore(&format!("allow read, write: if {condition};"), "");
        assert_eq!(found(&report), [FIREBASE_ANY_SIGNED_IN], "{condition}");
        let f = &report.findings[0];
        assert_eq!(f.requirement_ids, ["V8.2.2"]);
        assert_eq!(f.severity, Severity::High);
        assert!(f.title.contains(NOTES), "{}", f.title);
        assert!(
            f.description.contains("change or delete"),
            "{}",
            f.description
        );
        assert!(report.passed.is_empty() && report.not_assessed.is_empty());
    }
}

#[test]
fn a_rule_that_asks_more_than_a_sign_in_draws_nothing() {
    for condition in [
        "request.auth != null && request.auth.uid == resource.data.owner",
        "request.auth.uid == id",
        "request.auth != null && request.auth.token.admin == true",
        "request.auth != null && (request.auth.uid == id || isAdmin())",
        "(request.auth != null) && (request.auth.uid == id)",
        "request.auth != null && get(/databases/$(db)/documents/members/$(request.auth.uid)).data.role == 'admin'",
        "request.auth == null",
        "resource.data.kind == 'request.auth != null'",
        "resource.data.kind == '|| request.auth != null ||'",
        "false",
    ] {
        let report = firestore(&format!("allow read, write: if {condition};"), "");
        assert!(
            found(&report).is_empty(),
            "{condition}: {:#?}",
            report.findings
        );
    }
}

#[test]
fn a_function_the_rules_name_is_followed_to_what_it_asks() {
    let named = |body: &str| format!("    function allowed() {{ return {body}; }}");
    let ids = |allow: &str, functions: &str| {
        found(&firestore(allow, functions))
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let allow = "allow read: if allowed();";
    assert_eq!(
        ids(allow, &named("request.auth != null")),
        [FIREBASE_ANY_SIGNED_IN]
    );
    assert_eq!(ids(allow, &named("true")), [FIREBASE_OPEN]);
    // The words say how the rule is written.
    let said = |condition: &str| {
        firestore(&format!("allow read: if {condition};"), "").findings[0]
            .description
            .clone()
    };
    assert!(said("true").contains("with `if true`"), "{}", said("true"));
    assert!(
        said("allowed_or_not() || true").contains("(`if allowed_or_not() || true`)"),
        "{}",
        said("allowed_or_not() || true")
    );
    assert!(ids(allow, &named("request.auth.uid == resource.data.owner")).is_empty());
    // One function through another.
    let two = format!(
        "{}\n    function signedIn() {{ return request.auth != null; }}",
        named("signedIn()")
    );
    assert_eq!(ids(allow, &two), [FIREBASE_ANY_SIGNED_IN]);
    // Not known, or not certain which: nothing is said.
    assert!(ids(allow, "").is_empty());
    assert!(
        ids(
            allow,
            "    function allowed(who) { return request.auth != null; }"
        )
        .is_empty()
    );
    // Two of one name, whichever is written first.
    let (open, narrow) = (named("request.auth != null"), named("isOwner()"));
    for twice in [format!("{open}\n{narrow}"), format!("{narrow}\n{open}")] {
        assert!(ids(allow, &twice).is_empty(), "{twice}");
    }
    // Two that call each other come to an end.
    let round = format!(
        "{}\n    function other() {{ return allowed(); }}",
        named("other()")
    );
    assert!(ids(allow, &round).is_empty());
}

#[test]
fn reading_is_said_more_softly_than_changing_and_adding_alone_is_not_said() {
    let read = firestore("allow get, list: if request.auth != null;", "");
    assert_eq!(found(&read), [FIREBASE_ANY_SIGNED_IN]);
    assert_eq!(read.findings[0].severity, Severity::Medium);
    assert_eq!(read.findings[0].confidence, Confidence::Medium);
    assert!(
        read.findings[0]
            .description
            .contains("can read every record")
    );
    let change = firestore("allow read, update: if request.auth != null;", "");
    assert_eq!(change.findings[0].severity, Severity::High);
    // Adding a record reaches nobody else's.
    assert!(found(&firestore("allow create: if request.auth != null;", "")).is_empty());
}

#[test]
fn a_realtime_rule_that_asks_only_for_a_sign_in_is_found() {
    let report = |read: &str, write: &str| {
        report_of(&[(
            "database.rules.json",
            &format!(
                "{{\n  \"rules\": {{\n    \"notes\": {{\n      \".read\": \"{read}\",\n      \".write\": \"{write}\"\n    }}\n  }}\n}}\n"
            ),
        )])
    };
    let open = report("auth != null", "auth.uid !== null");
    assert_eq!(found(&open), [FIREBASE_ANY_SIGNED_IN; 2]);
    assert!(
        open.findings[0].title.contains("`/notes`"),
        "{}",
        open.findings[0].title
    );
    assert_eq!(
        open.findings
            .iter()
            .map(|f| (f.severity, f.location.line))
            .collect::<Vec<_>>(),
        [(Severity::Medium, 4), (Severity::High, 5)]
    );
    let own = report("auth != null && auth.uid === $uid", "$uid === auth.uid");
    assert!(found(&own).is_empty(), "{:#?}", own.findings);
}

#[test]
fn no_fix_offers_signing_in_as_enough() {
    for allow in [
        "allow read, write;",
        "allow read, write: if request.auth != null;",
    ] {
        let fix = firestore(allow, "").findings[0].fix.clone();
        assert!(
            fix.contains("request.auth.uid == resource.data.owner"),
            "{fix}"
        );
        assert!(fix.contains("is not enough"), "{fix}");
    }
}

#[test]
fn brackets_without_end_are_not_followed_without_end() {
    let deep = format!(
        "{}request.auth != null{}",
        "(true && ".repeat(200_000),
        ")".repeat(200_000)
    );
    assert!(found(&firestore(&format!("allow read: if {deep};"), "")).is_empty());
}
