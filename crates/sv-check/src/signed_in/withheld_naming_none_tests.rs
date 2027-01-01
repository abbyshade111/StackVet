//! A credit or a finding that names no requirement, taken back because the app crashed, is said under the check's own
//! name: a line in the report that begins with nothing tells nobody what was not assessed (backlog 0871).

use super::rules::EMAIL_ROLE_FIELD;
use super::*;

const SENT: &str = "email-role-admin-0-before";

#[test]
fn a_credit_that_names_no_requirement_is_taken_back_under_its_own_name() {
    let rule = EMAIL_ROLE_FIELD.rule_id;
    let mut out = Outcome {
        verified: vec![
            crate::Verified::new(rule, &[], "still refused 1 admin page".to_owned()),
            crate::Verified::new(rule, &["V8.2.1"], "still refused 1 admin page".to_owned()),
        ],
        ..Outcome::default()
    };
    withhold_what_rests_on_a_crash(&[(SENT.to_owned(), "500".to_owned())], &mut out);
    assert!(out.verified.is_empty(), "the setup: {:?}", out.verified);
    let about: Vec<&str> = out
        .not_assessed
        .iter()
        .map(|(what, _)| what.as_str())
        .collect();
    assert_eq!(
        about,
        ["the check `probe.email-change-role-trusted`", "V8.2.1"]
    );
}
