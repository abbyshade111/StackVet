//! The four citations the ninth weekly review asked to be read again (backlog 0745; ADR-157, Later, 9 December 2026).

use super::*;
use crate::github::github_tests::{Fake, fine, whole_repository};
use crate::github::{Repo, read};

const R: &str = "/repos/o/r";

fn judged(fake: &mut Fake) -> cv_rules::outcome::Evidence {
    judge(&read(&Repo::parse("o/r").unwrap(), &fine(), fake))
}

fn credit<'e>(e: &'e cv_rules::outcome::Evidence, rule: &Rule) -> Option<&'e Verified> {
    e.verified.iter().find(|v| v.check_id == rule.id)
}

fn finding<'e>(e: &'e cv_rules::outcome::Evidence, rule: &Rule) -> Option<&'e Finding> {
    e.findings.iter().find(|f| f.rule_id == rule.id)
}

#[test]
fn secret_scanning_on_credits_ac_4_2_alone_and_off_is_a_finding_against_v13_3_1_too() {
    let e = judged(&mut whole_repository());
    for rule in [&SECRET_SCANNING, &PUSH_PROTECTION] {
        let c = credit(&e, rule).unwrap_or_else(|| panic!("the setup: {} credited", rule.id));
        assert_eq!(
            c.requirement_ids,
            ["AC.4.2"],
            "{} credits a vault it cannot see",
            rule.id
        );
    }
    let mut off = whole_repository().ok(
        R,
        r#"{"default_branch":"main","security_and_analysis":{"secret_scanning":{"status":"disabled"},"secret_scanning_push_protection":{"status":"disabled"}}}"#,
    );
    let e = judged(&mut off);
    for rule in [&SECRET_SCANNING, &PUSH_PROTECTION] {
        let f = finding(&e, rule).unwrap_or_else(|| panic!("the setup: {} found", rule.id));
        assert_eq!(f.requirement_ids, ["V13.3.1", "AC.4.2"], "{}", rule.id);
    }
}

#[test]
fn requiring_pinned_actions_cites_nothing_and_which_actions_may_run_keeps_v15_2_4() {
    let e = judged(&mut whole_repository());
    let pinned =
        finding(&e, &ACTIONS_UNPINNED).expect("the setup: pinning not required is a finding");
    assert!(
        pinned.requirement_ids.is_empty(),
        "{:?}",
        pinned.requirement_ids
    );
    let anywhere =
        finding(&e, &ACTIONS_ANYWHERE).expect("the setup: any action may run is a finding");
    assert_eq!(anywhere.requirement_ids, ["V15.2.4"]);
}

#[test]
fn a_bypass_list_that_names_someone_is_not_assessed_and_names_the_ruleset() {
    let mut fake = whole_repository().ok(
        &format!("{R}/rulesets/1"),
        r#"{"name":"Main","target":"branch","enforcement":"active","rules":[{"type":"pull_request"}],"bypass_actors":[{"actor_type":"RepositoryRole","actor_id":5}]}"#,
    );
    let e = judged(&mut fake);
    assert!(
        credit(&e, &DEFAULT_BRANCH_REVIEW).is_none(),
        "credited while someone may bypass: {:?}",
        e.verified
    );
    assert!(
        e.not_assessed
            .iter()
            .any(|n| n.rule_id == DEFAULT_BRANCH_REVIEW.id && n.why.contains("may bypass Main")),
        "{:?}",
        e.not_assessed
    );
}

#[test]
fn classic_protection_is_credited_only_when_it_binds_administrators() {
    for (enforce, credited) in [("true", true), ("false", false)] {
        let mut fake = whole_repository()
            .ok(&format!("{R}/rules/branches/main"), r#"[{"type":"deletion"}]"#)
            .ok(
                &format!("{R}/branches/main/protection"),
                &format!(
                    r#"{{"required_pull_request_reviews":{{"required_approving_review_count":1}},"enforce_admins":{{"enabled":{enforce}}}}}"#
                ),
            );
        let e = judged(&mut fake);
        assert_eq!(
            credit(&e, &DEFAULT_BRANCH_REVIEW).is_some(),
            credited,
            "enforce_admins {enforce}: {:?}",
            e.verified
        );
        if credited {
            let c = credit(&e, &DEFAULT_BRANCH_REVIEW).unwrap();
            assert!(
                c.scope.contains("binds administrators") && !c.scope.contains("rulesets"),
                "{}",
                c.scope
            );
        } else {
            assert!(
                e.not_assessed
                    .iter()
                    .any(|n| n.rule_id == DEFAULT_BRANCH_REVIEW.id
                        && n.why.contains("administrators")),
                "{:?}",
                e.not_assessed
            );
        }
    }
}

#[test]
fn an_environment_s_reviewers_are_credited_in_words_that_do_not_overstate_them() {
    let mut fake = whole_repository().ok(
        &format!("{R}/environments?per_page=30"),
        r#"{"environments":[{"name":"publish","protection_rules":[{"type":"required_reviewers","reviewers":[{"type":"User"}],"prevent_self_review":true}],"deployment_branch_policy":{"protected_branches":true}}]}"#,
    );
    let e = judged(&mut fake);
    let c =
        credit(&e, &ENVIRONMENT_UNREVIEWED).expect("the setup: a reviewed environment is credited");
    assert_eq!(c.requirement_ids, ["AC.7.2"]);
    assert!(
        c.scope.contains("not a review of the configuration"),
        "{}",
        c.scope
    );
}
