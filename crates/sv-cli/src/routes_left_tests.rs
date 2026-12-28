//! `sv run` and `sv report` read what the running app showed knowing the routes in the code, so one that no question
//! reached leaves V8.2.1 in part in both (backlog 1002; ADR-173, Later).

use super::*;
use sv_check::route_guards::RouteLine;

fn plan() -> RunPlan {
    let text = "manifest-version = 1\n[app]\nname = \"Fixture\"\naudience = \"customers\"\n\
                deployment = \"internet\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
                image = \"python:3.12-slim\"\nstart = \"python app.py\"\nhealth = \"/\"\n";
    let manifest = sv_manifest::Manifest::parse(text, Path::new("stackvet.toml"))
        .expect("the manifest written here");
    RunPlan::from_manifest(&manifest, Path::new(".")).expect("it declares how to run")
}

/// A run whose signed-in checks credited V8.2.1 whole, and whose questions reached `/account`.
fn outcome() -> sv_run::RunOutcome {
    let mut outcome = named_routes_tests::outcome(Vec::new());
    outcome.signed_in = Some(sv_check::signed_in::Outcome {
        verified: vec![sv_check::Verified::new(
            "probe.private-page-anonymous",
            &["V8.2.1"],
            "2 pages".to_owned(),
        )],
        ..Default::default()
    });
    outcome.reached = vec![sv_check::unasked_routes::Reached {
        method: "GET".to_owned(),
        path: "/account".to_owned(),
        status: 200,
    }];
    outcome
}

/// Whether V8.2.1's credit is in part, and what is said of V8.2.1 as not assessed.
fn read(paths: &[&str]) -> (bool, Vec<String>) {
    let routes: Vec<RouteLine> = paths
        .iter()
        .map(|path| RouteLine {
            file: "app.py".to_owned(),
            line: 1,
            method: "GET".to_owned(),
            path: (*path).to_owned(),
            guards: Vec::new(),
        })
        .collect();
    let (_, verified, not_assessed) = running_app_evidence(&outcome(), &plan(), &[], &routes, &[]);
    let credits: Vec<bool> = verified
        .iter()
        .filter(|v| v.requirement_ids.iter().any(|id| id == "V8.2.1"))
        .map(|v| v.in_part)
        .collect();
    assert_eq!(credits.len(), 1, "the setup: one credit for V8.2.1");
    let why = not_assessed
        .into_iter()
        .filter(|(id, _)| id == "V8.2.1")
        .map(|(_, why)| why)
        .collect();
    (credits[0], why)
}

#[test]
fn a_route_no_question_reached_leaves_it_in_part() {
    assert_eq!(read(&["/account"]), (false, Vec::new()));
    let (in_part, why) = read(&["/account", "/export"]);
    assert!(in_part);
    assert!(
        why.len() == 1 && why[0].contains("1 of the 2 routes"),
        "{why:?}"
    );
}
