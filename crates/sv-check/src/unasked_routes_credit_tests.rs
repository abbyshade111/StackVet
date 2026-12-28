//! A route no question reached leaves V8.2.1 checked in part, whatever else was right (backlog 1002; ADR-173, Later).

use super::tests::having;
use super::*;

fn route(method: &str, path: &str) -> RouteLine {
    RouteLine {
        file: "app.py".to_owned(),
        line: 1,
        method: method.to_owned(),
        path: path.to_owned(),
        guards: Vec::new(),
    }
}

fn asked(path: &str, status: u16) -> Reached {
    Reached {
        method: "GET".to_owned(),
        path: path.to_owned(),
        status,
    }
}

fn credit(check: &str, ids: &[&str]) -> Verified {
    Verified::new(check, ids, "2 pages, refused to a stranger".to_owned())
        .with_evidence(vec!["private-anon-0".to_owned()])
}

/// Each credit as its check, its requirements, and whether it is in part.
fn said(verified: &[Verified]) -> Vec<(&str, String, bool)> {
    let one = |v: &'_ Verified| (v.requirement_ids.join(", "), v.in_part);
    verified
        .iter()
        .map(|v| (v.check_id.as_str(), one(v).0, one(v).1))
        .collect()
}

#[test]
fn a_route_left_makes_the_credit_in_part_and_says_how_many() {
    let routes = [route("GET", "/account"), route("GET", "/export")];
    let mut verified = vec![credit("probe.private-page-anonymous", &["V8.2.1"])];
    let why = credit_in_part(&routes, having(&[asked("/account", 200)]), &mut verified);
    assert_eq!(
        said(&verified),
        [("probe.private-page-anonymous", "V8.2.1".to_owned(), true)]
    );
    assert_eq!(
        verified[0].scope,
        "2 pages, refused to a stranger; 1 of the 2 routes StackVet read in the code had no question sent to them"
    );
    assert_eq!(verified[0].evidence, ["private-anon-0"]);
    let (requirement, why) = why.expect("the report says why");
    assert_eq!(requirement, "V8.2.1");
    assert!(why.contains("1 of the 2 routes"), "{why}");
}

#[test]
fn every_route_asked_about_leaves_the_credit_whole() {
    let routes = [route("GET", "/account"), route("GET", "/notes/<id>")];
    let mut verified = vec![credit("probe.private-page-anonymous", &["V8.2.1"])];
    let reached = [asked("/account", 200), asked("/notes/7", 403)];
    assert_eq!(
        credit_in_part(&routes, having(&reached), &mut verified),
        None
    );
    assert!(!verified[0].in_part);
    // No route could be read in the code: nothing is known to be left, and the credit is as it was.
    assert_eq!(credit_in_part(&[], having(&[]), &mut verified), None);
    assert!(!verified[0].in_part);
}

/// What could make every route look asked about when one was not: a request the app never answered as that route, a
/// limiter's answer, and a page asked for by a method that is not the one left.
#[test]
fn an_answer_that_is_no_answer_from_the_route_does_not_make_the_credit_whole() {
    let private = route("GET", "/account");
    for (left, answer) in [
        (route("GET", "/export"), asked("/export", 404)),
        (route("GET", "/export"), asked("/export", 429)),
        (route("DELETE", "/export"), asked("/export", 200)),
        (route("GET, POST", "/export"), asked("/export", 200)),
    ] {
        let mut verified = vec![credit("probe.private-page-anonymous", &["V8.2.1"])];
        let reached = [asked("/account", 200), answer];
        let why = credit_in_part(
            &[private.clone(), left.clone()],
            having(&reached),
            &mut verified,
        );
        assert!(why.is_some() && verified[0].in_part, "{left:?}");
    }
}

#[test]
fn only_the_credit_for_who_may_use_each_part_is_touched() {
    let mut verified = vec![
        credit("probe.admin-action-ordinary-user", &["V8.2.1", "V8.3.1"]),
        credit("probe.other-users-data", &["V8.2.2"]),
        // The app's own tests are a tier of their own, and say what they tried by name.
        credit("tests.named", &["V8.2.1"]).resting_on(Tier::AppTested),
    ];
    assert!(credit_in_part(&[route("GET", "/export")], having(&[]), &mut verified).is_some());
    assert_eq!(
        said(&verified),
        [
            (
                "probe.admin-action-ordinary-user",
                "V8.2.1".to_owned(),
                true
            ),
            (
                "probe.admin-action-ordinary-user",
                "V8.3.1".to_owned(),
                false
            ),
            ("probe.other-users-data", "V8.2.2".to_owned(), false),
            ("tests.named", "V8.2.1".to_owned(), false),
        ]
    );
    // With no such credit there is nothing to hold back, and nothing is said.
    let mut other = vec![credit("probe.other-users-data", &["V8.2.2"])];
    assert_eq!(
        credit_in_part(&[route("GET", "/export")], having(&[]), &mut other),
        None
    );
    assert_eq!(said(&other).len(), 1);
}
