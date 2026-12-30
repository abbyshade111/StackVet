//! The default branch's review is credited only when every ruleset was read and the review needs an approval
//! (backlog 0846): a ruleset not read may let someone bypass it, and a review that needs no approval lets whoever opens
//! the pull request merge it.

use super::*;
use crate::github::github_tests::{Fake, fine, whole_repository};
use crate::github::{Repo, read};

const R: &str = "/repos/o/r";

fn judged(fake: &mut Fake) -> Evidence {
    judge(&read(&Repo::parse("o/r").unwrap(), &fine(), fake))
}

fn credited(e: &Evidence) -> bool {
    e.verified
        .iter()
        .any(|v| v.check_id == DEFAULT_BRANCH_REVIEW.id)
}

fn not_assessed_why(e: &Evidence) -> Option<&str> {
    e.not_assessed
        .iter()
        .find(|n| n.rule_id == DEFAULT_BRANCH_REVIEW.id)
        .map(|n| n.why.as_str())
}

fn found(e: &Evidence) -> Option<&Finding> {
    e.findings
        .iter()
        .find(|f| f.rule_id == DEFAULT_BRANCH_REVIEW.id)
}

#[test]
fn the_fixture_credits_review() {
    // The setup the tests below change one part of.
    assert!(credited(&judged(&mut whole_repository())));
}

#[test]
fn a_ruleset_github_did_not_show_leaves_the_bypass_not_assessed() {
    for status in [403, 404, 500] {
        let mut fake = whole_repository().answer(
            &format!("{R}/rulesets/2"),
            status,
            &[],
            r#"{"message":"no"}"#,
        );
        let e = judged(&mut fake);
        assert!(!credited(&e), "{status}: {:?}", e.verified);
        let why = not_assessed_why(&e).unwrap_or_else(|| panic!("{status}: {:?}", e.not_assessed));
        assert!(
            why.contains("1 of the repository's rulesets could not be read"),
            "{why}"
        );
    }
}

#[test]
fn rulesets_past_the_first_ten_leave_the_bypass_not_assessed() {
    let ids: Vec<String> = (1..=11).map(|i| format!(r#"{{"id":{i}}}"#)).collect();
    let mut fake = whole_repository().ok(
        &format!("{R}/rulesets?includes_parents=true&per_page=30"),
        &format!("[{}]", ids.join(",")),
    );
    for i in 3..=11 {
        fake = fake.ok(
            &format!("{R}/rulesets/{i}"),
            r#"{"name":"Other","target":"tag","enforcement":"active","rules":[],"bypass_actors":[]}"#,
        );
    }
    let e = judged(&mut fake);
    assert!(!credited(&e), "{:?}", e.verified);
    let why = not_assessed_why(&e).expect("not assessed");
    assert!(why.contains("1 of the repository's rulesets"), "{why}");
}

#[test]
fn a_ruleset_review_that_needs_no_approval_is_a_finding() {
    let mut fake = whole_repository().ok(
        &format!("{R}/rules/branches/main"),
        r#"[{"type":"pull_request","parameters":{"required_approving_review_count":0}},{"type":"deletion"}]"#,
    );
    let e = judged(&mut fake);
    assert!(!credited(&e), "{:?}", e.verified);
    let f = found(&e).expect("a finding");
    assert!(
        f.description.contains("no approving review"),
        "{}",
        f.description
    );
}

#[test]
fn the_most_approvals_any_rule_asks_for_is_the_count() {
    let mut fake = whole_repository().ok(
        &format!("{R}/rules/branches/main"),
        r#"[{"type":"pull_request","parameters":{"required_approving_review_count":0}},{"type":"pull_request","parameters":{"required_approving_review_count":2}}]"#,
    );
    assert!(credited(&judged(&mut fake)));
}

#[test]
fn no_approval_but_the_code_owners_is_not_assessed() {
    let mut fake = whole_repository().ok(
        &format!("{R}/rules/branches/main"),
        r#"[{"type":"pull_request","parameters":{"required_approving_review_count":0,"require_code_owner_review":true}}]"#,
    );
    let e = judged(&mut fake);
    assert!(!credited(&e) && found(&e).is_none(), "{e:?}");
    assert!(
        not_assessed_why(&e)
            .expect("not assessed")
            .contains("code owners")
    );
}

#[test]
fn a_count_not_read_is_not_assessed() {
    for rules in [
        r#"[{"type":"pull_request"}]"#,
        r#"[{"type":"pull_request","parameters":{}}]"#,
        r#"[{"type":"pull_request","parameters":{"required_approving_review_count":0}},{"type":"pull_request"}]"#,
    ] {
        let mut fake = whole_repository().ok(&format!("{R}/rules/branches/main"), rules);
        let e = judged(&mut fake);
        assert!(!credited(&e), "{rules}: {:?}", e.verified);
        let why = not_assessed_why(&e).unwrap_or_else(|| panic!("{rules}: {:?}", e.not_assessed));
        assert!(why.contains("how many approvals"), "{why}");
    }
}

#[test]
fn classic_protection_that_needs_no_approval_is_a_finding() {
    let mut fake = whole_repository()
        .ok(&format!("{R}/rules/branches/main"), r#"[{"type":"deletion"}]"#)
        .ok(
            &format!("{R}/branches/main/protection"),
            r#"{"required_pull_request_reviews":{"required_approving_review_count":0},"enforce_admins":{"enabled":true}}"#,
        );
    let e = judged(&mut fake);
    assert!(!credited(&e), "{:?}", e.verified);
    assert!(
        found(&e)
            .expect("a finding")
            .description
            .contains("Classic branch protection")
    );
}

/// The same for classic protection, the older kind (backlog 1062). It binds administrators here, so with the count
/// taken as read the review would be credited.
#[test]
fn a_classic_count_not_read_is_not_assessed() {
    let with = |reviews: &str| {
        let mut fake = whole_repository()
            .ok(&format!("{R}/rules/branches/main"), r#"[{"type":"deletion"}]"#)
            .ok(
                &format!("{R}/branches/main/protection"),
                &format!(r#"{{"required_pull_request_reviews":{reviews},"enforce_admins":{{"enabled":true}}}}"#),
            );
        judged(&mut fake)
    };
    // The setup: with a count that was read, this protection is credited.
    let e = with(r#"{"required_approving_review_count":1}"#);
    assert!(credited(&e), "{:?}", e.not_assessed);
    for reviews in [
        "{}",
        r#"{"required_approving_review_count":null}"#,
        r#"{"required_approving_review_count":"1"}"#,
    ] {
        let e = with(reviews);
        assert!(!credited(&e), "{reviews}: {:?}", e.verified);
        assert!(found(&e).is_none(), "{reviews}: {:?}", e.findings);
        let why = not_assessed_why(&e).unwrap_or_else(|| panic!("{reviews}: {:?}", e.not_assessed));
        assert!(
            why.contains("how many approvals it needs was not read"),
            "{why}"
        );
    }
}
