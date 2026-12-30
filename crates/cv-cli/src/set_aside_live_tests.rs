//! What `[[finding-review]]` comes to in `cv live` (backlog 1032), below the command: two findings alike in all but what
//! they say, and what is said of an entry whose setting was not read. `tests/live_set_aside.rs` runs the command.

use super::*;
use sv_check::review::FALSE_ALARM;
use sv_check::seal::{App, Key, as_strs, finding_review_fields};

const PLAN: &str = "plan.json";

struct Set {
    root: sv_frameworks::scratch::Scratch,
    evidence: Evidence,
}

impl Set {
    /// Two settings of one plan that differ from the repository's: one rule, one file, one line, and one title.
    fn new(test: &str) -> Set {
        let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
            "cv-live-aside-unit-{test}-{}",
            std::process::id()
        ));
        let mut evidence = Evidence::default();
        for setting in ["has_wiki", "delete_branch_on_merge"] {
            evidence.add(
                &cv_live::drift::GITHUB_DRIFT,
                &cv_rules::outcome::Assessed {
                    rule_id: cv_live::drift::GITHUB_DRIFT.id,
                    setting: "repository settings",
                    unit: "the repository o/r".to_owned(),
                    unit_at: at(),
                    outcome: cv_rules::outcome::Outcome::Joined {
                        found: format!("{setting} is true"),
                        at: at(),
                    },
                    reported_by: None,
                },
            );
        }
        assert_eq!(evidence.findings.len(), 2, "the setup");
        Set { root, evidence }
    }

    /// An entry of a person's, sealed, about what the finding that says `says` is named in `account`.
    fn entry(&self, account: &str, says: &str) -> FindingReview {
        let f = (self.evidence.findings.iter())
            .find(|f| f.description.contains(says))
            .expect("the setup");
        let mut entry = FindingReview {
            rule: f.rule_id.clone(),
            file: PLAN.into(),
            fingerprint: live_fingerprint(account, &f.rule_id, PLAN, &f.description),
            verdict: FALSE_ALARM.into(),
            why: "Switched on by hand for the move, and the plan is behind until it is done."
                .into(),
            by: Some("Sam Lee".into()),
            on: Some(Day::today().unwrap().show()),
            seal: None,
        };
        let (key, _) = Key::load_or_make_in(&self.root.join("keys")).unwrap();
        let key = key.for_app(&App::of(&self.root).unwrap());
        entry.seal = Some(key.seal(&as_strs(&finding_review_fields(&entry))));
        entry
    }

    fn settle(&mut self, entries: &[FindingReview], stopped: Option<&str>) -> Reviewed {
        let seals = Checker::in_folder(Some(&self.root.join("keys")), &self.root);
        let reading = Reading {
            account: "github.com/o/r".to_owned(),
            rules: cv_live::github_rules().collect(),
            stopped,
        };
        settle_by(&self.root, entries, &mut self.evidence, &reading, &seals)
    }
}

fn at() -> cv_rules::outcome::Place {
    cv_rules::outcome::Place {
        file: PLAN.to_owned(),
        line: 1,
        layer: cv_rules::unit::Layer::TerraformPlan,
    }
}

#[test]
fn one_of_two_findings_alike_but_for_what_they_say_is_set_aside_and_the_other_stands() {
    for (aside, left) in [
        ("has_wiki", "delete_branch_on_merge"),
        ("delete_branch_on_merge", "has_wiki"),
    ] {
        let mut set = Set::new(aside);
        let entry = set.entry("github.com/o/r", aside);
        let reviewed = set.settle(&[entry], None);
        assert_eq!(reviewed.false_alarms().count(), 1, "{reviewed:?}");
        let [f] = set.evidence.findings.as_slice() else {
            panic!("{:?}", set.evidence.findings)
        };
        assert!(f.description.contains(left), "{}", f.description);
    }
}

/// A plan's file name says nothing of which repository it was compared with, so only the fingerprint does.
#[test]
fn an_entry_about_the_same_plan_and_another_repository_does_not_count() {
    let mut set = Set::new("other-repository");
    let entry = set.entry("github.com/o/another", "has_wiki");
    let reviewed = set.settle(&[entry], None);
    assert_eq!(set.evidence.findings.len(), 2);
    assert!(
        reviewed.not_counted[0].contains("about another account"),
        "{:?}",
        reviewed.not_counted
    );
}

#[test]
fn an_entry_whose_setting_was_not_read_is_never_called_gone() {
    let mut set = Set::new("not-read");
    let entry = set.entry("github.com/o/r", "has_wiki");
    set.evidence.findings.clear();
    let gone = "The setting changed";
    let read = set.settle(std::slice::from_ref(&entry), None);
    assert!(read.not_counted[0].contains(gone), "the setup: {read:?}");

    let stopped = set.settle(
        std::slice::from_ref(&entry),
        Some("GitHub refused the token"),
    );
    assert!(
        stopped.not_counted[0].contains("not looked for this time (the reading stopped: GitHub"),
        "{stopped:?}"
    );
    assert!(!stopped.not_counted[0].contains(gone), "{stopped:?}");

    set.evidence
        .not_assessed
        .push(cv_rules::outcome::NotAssessed {
            rule_id: entry.rule.clone(),
            requirement_ids: Vec::new(),
            unit: "o/r".to_owned(),
            why: "the plan names no owner".to_owned(),
        });
    let unsettled = set.settle(&[entry], None);
    assert!(
        unsettled.not_counted[0].contains("not looked for this time (the plan names no owner)"),
        "{unsettled:?}"
    );
    assert_eq!(set.evidence.not_assessed.len(), 1, "kept in the report");
}

#[test]
fn an_entry_for_another_command_or_the_other_provider_is_left_to_it() {
    let mut set = Set::new("others");
    let ours = set.entry("github.com/o/r", "has_wiki");
    let of = |rule: &str| FindingReview {
        rule: rule.into(),
        ..ours.clone()
    };
    let reviewed = set.settle(
        &[
            of("ast.sql"),
            of("cv.container-root"),
            of("cv.cloudflare-drift"),
        ],
        None,
    );
    assert!(reviewed.not_counted.is_empty(), "{reviewed:?}");
    let [other, two] = reviewed.elsewhere.as_slice() else {
        panic!("{reviewed:?}")
    };
    assert!(other.contains("is about another account"), "{other}");
    assert!(two.starts_with("2 entries"), "{two}");
    assert_eq!(set.evidence.findings.len(), 2);
}
