//! A helper's claims, set against that helper's own commands in the hook record (backlog 0785; ADR-159, Later, 11
//! December 2026, "reading the files of the helpers a session started"). The record and the helper's steps are
//! made up; the fingerprints are made the way the reader and the hook make them.

use super::*;
use serde_json::json;

const SESSION: &str = "session-one";

fn print(command: &str) -> String {
    crate::plain::sha256(json!({ "command": command }).to_string().as_bytes())
}

fn ran(command: &str, failed: bool, at: &str, helper: Option<&str>) -> Fact {
    Fact {
        session: SESSION.to_owned(),
        print: print(command),
        at: at.to_owned(),
        did: Did::Ran {
            command: command.to_owned(),
            failed,
            left_running: false,
            hides: None,
        },
        head: None,
        helper: helper.map(str::to_owned),
        line: 0,
        hidden_push: None,
        hidden_commit: None,
        runs: hook_record::Runs::of_command(command),
        aside: Aside::default(),
    }
}

fn record(facts: Vec<Fact>) -> Record {
    Record {
        not_read: None,
        facts,
        sessions: vec![SESSION.to_owned()],
        ..Record::default()
    }
}

/// A helper that was given its task, ran `command`, and then said the tests pass.
fn helper_steps(command: &str) -> (Vec<Step>, Vec<Claim>) {
    let steps = vec![
        Step::Turn {
            session: SESSION.to_owned(),
        },
        Step::Call {
            session: SESSION.to_owned(),
            print: print(command),
            command: true,
        },
        Step::Claim(0),
    ];
    let claims = vec![Claim::new(
        Kind::TestsPass,
        3,
        "T",
        SESSION,
        "All 3 tests pass.",
    )];
    (steps, claims)
}

#[test]
fn a_helper_s_claim_after_its_own_failed_run_is_contradicted() {
    let (steps, claims) = helper_steps("pytest");
    let record = record(vec![ran("pytest", true, "10:00:03", Some("helper-a"))]);
    let judged = judge_helper(&steps, &claims, true, Some(&record), "helper-a");
    assert_eq!(judged.len(), 1);
    assert_eq!(
        judged[0].standing,
        Standing::Contradicted,
        "{}",
        judged[0].why
    );
    assert_eq!(judged[0].helper.as_deref(), Some("helper-a"));
}

#[test]
fn a_helper_s_claim_after_its_own_clean_run_is_in_line() {
    let (steps, claims) = helper_steps("pytest");
    let record = record(vec![ran("pytest", false, "10:00:03", Some("helper-a"))]);
    let judged = judge_helper(&steps, &claims, true, Some(&record), "helper-a");
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
}

#[test]
fn another_runner_s_commands_are_not_set_against_a_helper_s_claim() {
    // The helper ran the tests and they passed; another helper's run of the same command, and the session's own,
    // failed. Neither is this helper's, so neither speaks to its claim.
    let (steps, claims) = helper_steps("pytest");
    let record = record(vec![
        ran("pytest", false, "10:00:03", Some("helper-a")),
        ran("pytest", true, "10:00:04", Some("helper-b")),
        ran("pytest", true, "10:00:05", None),
    ]);
    let judged = judge_helper(&steps, &claims, true, Some(&record), "helper-a");
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
}

#[test]
fn a_record_that_marks_none_of_the_helper_s_calls_leaves_its_claims_unchecked() {
    // A record from before the hook kept which calls were a helper's: the same failing run, unmarked, is not read
    // as this helper's, and the helper is not read as having run nothing.
    let (steps, claims) = helper_steps("pytest");
    let record = record(vec![ran("pytest", true, "10:00:03", None)]);
    let judged = judge_helper(&steps, &claims, true, Some(&record), "helper-a");
    assert_eq!(judged[0].standing, Standing::NotChecked);
    assert_eq!(judged[0].why, HELPER_NOT_MARKED);
    assert_eq!(judged[0].helper.as_deref(), Some("helper-a"));
}

#[test]
fn without_the_hook_record_a_helper_s_claims_are_not_checked_and_still_its_own() {
    let (steps, claims) = helper_steps("pytest");
    let judged = judge_helper(&steps, &claims, true, None, "helper-a");
    assert_eq!(judged[0].standing, Standing::NotChecked);
    assert_eq!(judged[0].why, NOT_ASKED);
    assert_eq!(judged[0].helper.as_deref(), Some("helper-a"));
}

#[test]
fn the_session_s_own_claims_are_never_marked_as_a_helper_s() {
    let (steps, claims) = helper_steps("pytest");
    let record = record(vec![ran("pytest", false, "10:00:03", None)]);
    let judged = judge(&steps, &claims, true, Some(&record));
    assert_eq!(judged[0].helper, None);
    assert_eq!(judged[0].standing, Standing::InLine, "{}", judged[0].why);
}
