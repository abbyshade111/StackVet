//! A database that stops partway through a real run (backlog 1050). The app stops its own, so when it happens is not left to
//! chance.

use super::{app, backend};
use sv_check::probes::ProbeRequest;
use sv_run::{Backend, CannotRun, RunFailed, RunOutcome, services::Service};

/// The app run with `more` in its `[stack.run]`, asked for each of `paths` as somebody not signed in.
fn run(more: &str, paths: &[&str]) -> Option<Result<RunOutcome, RunFailed>> {
    started("sh server.sh", more, paths, &[])
}

/// The same, started with `start`, and with `routes` read in its code.
fn started(
    start: &str,
    more: &str,
    paths: &[&str],
    routes: &[&str],
) -> Option<Result<RunOutcome, RunFailed>> {
    let backend = backend()?;
    let mut plan = app(
        "stops-its-database-app",
        Service::Redis.image(),
        start,
        &format!("services = [\"redis\"]\n{more}"),
    );
    plan.routes = routes
        .iter()
        .map(|path| sv_check::route_guards::RouteLine {
            file: "answer.sh".to_owned(),
            line: 1,
            method: "GET".to_owned(),
            path: (*path).to_owned(),
            guards: Vec::new(),
        })
        .collect();
    let ask: Vec<ProbeRequest> = paths
        .iter()
        .enumerate()
        .map(|(i, path)| ProbeRequest {
            id: format!("q{i}"),
            method: "GET".into(),
            path: (*path).into(),
            headers: Vec::new(),
            body: None,
        })
        .collect();
    Some(backend.run(&plan, &ask))
}

const MCP: &str = "[stack.run.mcp-server]\npath = \"/mcp\"\npublic = true\n";

#[test]
fn one_that_lasts_the_run_takes_nothing_away() {
    let Some(ran) = run("test = \"exit 0\"\n", &["/", "/"]) else {
        return;
    };
    let out = ran.unwrap_or_else(|e| panic!("{}", e.reason.explain()));
    assert_eq!(out.database_lost, None);
    assert_eq!(out.probe_responses.len(), 2);
    assert!(out.liveness.iter().all(|l| l.answered));
    assert_eq!(out.reached.len(), 1, "{:?}", out.reached);
    let tests = out.tests.expect("they ran");
    assert_eq!((tests.exit_code, tests.database_lost), (0, None));
}

#[test]
fn one_that_stops_in_the_first_questions_ends_the_run_and_blames_nothing_on_the_app() {
    let Some(ran) = run("", &["/", "/stop", "/"]) else {
        return;
    };
    let failed = ran.expect_err("nothing it answered can be used");
    assert!(
        matches!(failed.reason, CannotRun::ServiceStopped { .. }),
        "{:?}",
        failed.reason
    );
    let said = failed.reason.explain();
    for part in [
        "After the questions asked as somebody not signed in, Redis had stopped (its container is `exited`, exit code 0)",
        "everything that needs it running is reported as not assessed",
        "Nothing was learned about the app",
    ] {
        assert!(said.contains(part), "missing {part:?} in {said}");
    }
}

#[test]
fn one_that_stops_in_a_later_group_keeps_the_first_questions_and_nothing_after_them() {
    let Some(ran) = run(&format!("test = \"exit 0\"\n{MCP}"), &["/", "/"]) else {
        return;
    };
    let out = ran.unwrap_or_else(|e| panic!("{}", e.reason.explain()));
    let lost = out.database_lost.expect("the setup: the app stopped it");
    assert_eq!(lost.after, "asking the app as an MCP server");
    assert_eq!(out.probe_responses.len(), 2, "asked while it was there");
    assert!(out.probe_responses.iter().all(|r| r.status == 200));
    let mcp = out.mcp_server.expect("said, and not left out");
    assert!(mcp.findings.is_empty() && mcp.verified.is_empty());
    assert!(
        mcp.not_assessed
            .iter()
            .all(|(_, why)| why.contains("Redis had stopped")),
        "{:?}",
        mcp.not_assessed
    );
    assert!(!mcp.not_assessed.is_empty());
    // The address only that group asked for does not count as one that was asked about.
    let reached = format!("{:?}", out.reached);
    assert!(!reached.contains("/mcp"), "{reached}");
    assert_eq!(out.reached.len(), 1, "{reached}");
    let tests = out.tests.expect("declared, and said not to have run");
    assert!(
        tests
            .database_lost
            .expect("said")
            .ends_with("so they were not run"),
    );
}

#[test]
fn one_that_stops_in_the_app_s_own_tests_costs_only_them() {
    let stop = "test = 'redis-cli -h \"$REDIS_HOST\" shutdown nosave; exit 1'\n";
    let Some(ran) = run(stop, &["/"]) else { return };
    let out = ran.unwrap_or_else(|e| panic!("{}", e.reason.explain()));
    let lost = out.database_lost.expect("the setup: the tests stopped it");
    assert_eq!(
        (lost.after, lost.while_asking),
        ("the app's own tests", false)
    );
    let tests = out.tests.expect("they ran");
    assert_eq!(tests.exit_code, 1, "the setup: they failed");
    assert!(
        tests
            .database_lost
            .expect("said")
            .contains("what they printed is not used"),
    );
    assert_eq!(out.probe_responses.len(), 1);
    assert_eq!(out.reached.len(), 1, "{:?}", out.reached);
}

/// An app that stops as it starts, because its database did, is not one that "started and never answered".
#[test]
fn one_that_stops_before_the_app_answers_is_the_reason_given() {
    let start = "redis-cli -h \"$REDIS_HOST\" shutdown nosave; false && sh server.sh";
    let Some(ran) = started(start, "", &["/"], &[]) else {
        return;
    };
    let failed = ran.expect_err("the app stopped");
    let said = failed.reason.explain();
    assert!(
        said.contains("After the start of the app, Redis had stopped (its container is `exited`"),
        "{said}"
    );
}

#[test]
fn one_that_stops_in_the_last_requests_costs_only_those() {
    let Some(ran) = started("sh server.sh", "", &["/"], &["/about", "/stop"]) else {
        return;
    };
    let out = ran.unwrap_or_else(|e| panic!("{}", e.reason.explain()));
    let lost = out
        .database_lost
        .expect("the setup: the last request stopped it");
    assert_eq!(
        (lost.after, lost.while_asking),
        ("the routes in the code that nothing else asked for", false)
    );
    assert!(out.answered_last.is_empty(), "{:?}", out.answered_last);
    assert_eq!(out.reached.len(), 1, "{:?}", out.reached);
}
