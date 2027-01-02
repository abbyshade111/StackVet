//! What the report says of a run whose database stopped partway (backlog 1050).

use super::*;
use sv_check::running::Liveness;
use sv_check::script::{DatabaseLost, Stopped};

fn lost(while_asking: bool) -> DatabaseLost {
    DatabaseLost {
        after: "the questions asked as the test users",
        while_asking,
        stopped: Stopped {
            said: "MySQL had stopped (its container is `exited`, exit code 137, and Docker ran out of memory for it)"
                .to_owned(),
            out_of_memory: true,
        },
    }
}

/// What is said for V16.5.4 of a run in which the app was seen as `status`, and lost its database as `database_lost` says.
fn stayed_up(status: &str, database_lost: Option<DatabaseLost>) -> (usize, usize, Vec<String>) {
    let text = "manifest-version = 1\n[app]\nname = \"Fixture\"\n[stack]\nlanguages = []\n[stack.run]\n\
                image = \"busybox:1.36\"\nstart = \"httpd -f -p $PORT\"\n";
    let manifest = sv_manifest::Manifest::parse(text, Path::new("stackvet.toml")).unwrap();
    let plan = RunPlan::from_manifest(&manifest, Path::new(".")).unwrap();
    let mut outcome = named_routes_tests::outcome(Vec::new());
    outcome.liveness = vec![Liveness {
        after: "the questions asked as somebody not signed in".to_owned(),
        status: status.to_owned(),
        restarts: 0,
        exit_code: 1,
        out_of_memory: false,
        answered: status == "running",
        turned_away: None,
        not_asked: None,
    }];
    outcome.database_lost = database_lost;
    let (findings, verified, not_assessed) = running_app_evidence(&outcome, &plan, &[], &[], &[]);
    // The finding, the credit, and the reason not to say either are each known by the check's own name.
    let check = sv_check::running::STAYED_UP;
    (
        findings.iter().filter(|f| f.rule_id == check).count(),
        verified.iter().filter(|v| v.check_id == check).count(),
        not_assessed
            .into_iter()
            .filter(|(ids, _)| ids == "V16.5.4" || ids == check)
            .map(|(_, why)| why)
            .collect(),
    )
}

#[test]
fn an_app_that_stopped_with_its_database_is_not_blamed_and_one_that_did_not_is_not_credited() {
    // The setup: without a lost database, the one is a finding and the other a credit.
    assert_eq!(stayed_up("exited", None), (1, 0, Vec::new()));
    assert_eq!(stayed_up("running", None), (0, 1, Vec::new()));
    for status in ["exited", "running"] {
        let (findings, verified, why) = stayed_up(status, Some(lost(true)));
        assert_eq!((findings, verified), (0, 0), "{status}");
        let [why] = &why[..] else { panic!("{why:?}") };
        assert!(
            why.starts_with("After the questions asked as the test users, MySQL had stopped ("),
            "{why}"
        );
    }
}

/// An app that turned `sv` away as its database went is given the one reason, not both (backlog 1090).
#[test]
fn an_app_that_turned_requests_away_as_its_database_went_is_given_one_reason() {
    let reading = Liveness {
        after: "the questions".to_owned(),
        status: "running".to_owned(),
        restarts: 0,
        exit_code: 0,
        out_of_memory: false,
        answered: false,
        turned_away: Some(429),
        not_asked: None,
    };
    let mut out = sv_check::running::evaluate(&[], &[], &[], &[reading]);
    assert!(
        out.not_assessed[0].1.contains("rate limiter"),
        "the setup: {:?}",
        out.not_assessed
    );
    sv_check::running::without_its_database(&lost(true), &mut out);
    let [(_, why)] = &out.not_assessed[..] else {
        panic!("{:?}", out.not_assessed)
    };
    assert!(why.contains("MySQL had stopped"), "{why}");
}

/// Lost once the questions were done, it takes nothing from what they showed.
#[test]
fn one_lost_in_the_app_s_own_tests_leaves_the_questions_as_they_were() {
    assert_eq!(stayed_up("exited", Some(lost(false))), (1, 0, Vec::new()));
    assert_eq!(stayed_up("running", Some(lost(false))), (0, 1, Vec::new()));
}

#[test]
fn the_gap_says_which_and_when_and_what_is_left_out_and_what_to_do() {
    assert!(database_lost_gap(None).is_none());
    let gap = database_lost_gap(Some(&lost(true))).unwrap();
    for part in [
        "After the questions asked as the test users, MySQL had stopped (its container is `exited`, exit code 137,",
        "`sv` started it for the run",
        "nothing is judged from that either way",
        "the questions left were not asked",
        "colima start --memory 4",
    ] {
        assert!(gap.why.contains(part), "missing {part:?} in {}", gap.why);
    }
    assert_eq!(gap.reason, sv_report::GapReason::Stopped);
    let after = database_lost_gap(Some(&lost(false))).unwrap();
    assert!(
        after
            .why
            .contains("Every question before that is used as usual"),
        "{}",
        after.why
    );
}
