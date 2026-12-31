//! The lines of `build` that a whole report's tests did not hold (backlog 1065): a check beside a requirement whose
//! counterpart it is about, the false alarm said to have kept a check from counting, the order of the tests to write,
//! and a gap's words on one line.

use crate::{Gap, GapReason, Inputs, Report, RequirementLine, Status, build};
use sv_check::{Tier, Verified};
use sv_frameworks::Frameworks;
use sv_frameworks::applicability::Buckets;

/// Requirements of these ids, each at `level` and asking the same thing as its counterparts.
fn frameworks(list: &[(&str, u8, &[&str])]) -> Frameworks {
    let mut all = Frameworks::default();
    for (id, level, counterparts) in list {
        all.requirements.insert(
            (*id).to_owned(),
            sv_frameworks::load::RequirementInfo {
                id: (*id).to_owned(),
                description: String::new(),
                level: *level,
                chapter_id: String::new(),
                chapter_name: String::new(),
                section_id: None,
                level_basis: None,
                counterparts: counterparts.iter().map(|c| (*c).to_owned()).collect(),
            },
        );
    }
    all
}

fn built(
    frameworks: &Frameworks,
    applicable: &[&str],
    verified: &[Verified],
    change: impl FnOnce(&mut Inputs<'_>),
) -> Report {
    let buckets = Buckets {
        applicable: applicable.iter().map(|id| (*id).to_owned()).collect(),
        ..Default::default()
    };
    let mut inputs = Inputs {
        set_aside: Vec::new(),
        test_information: Vec::new(),
        reviews_not_counted: Vec::new(),
        app_name: "Test",
        on_the_internet: false,
        ai_tool: Default::default(),
        look_away: Default::default(),
        target_level: 1,
        generated: None,
        made_by: Default::default(),
        run_note: None,
        run_steps: Vec::new(),
        test_output: None,
        run_status: None,
        coding_rules_cited: Default::default(),
        frameworks,
        buckets: &buckets,
        claims: &[],
        findings: Vec::new(),
        verified,
        gaps: Vec::new(),
        manual_only: Default::default(),
        named_in_tests: Default::default(),
        not_for_tests: Default::default(),
        human: None,
        threats: None,
    };
    change(&mut inputs);
    build(inputs)
}

fn row<'a>(report: &'a Report, id: &str) -> &'a RequirementLine {
    report.requirements.iter().find(|r| r.id == id).unwrap()
}

/// The checks said to support `id`, each with what it is said to cover.
fn supporting(report: &Report, id: &str) -> Vec<(String, String)> {
    row(report, id)
        .supported_by
        .iter()
        .map(|c| (c.check_id.clone(), c.scope.clone()))
        .collect()
}

#[test]
fn a_check_about_a_counterpart_is_said_once_and_only_of_the_counterpart_it_is_about() {
    let f = frameworks(&[("SBD-X-01", 1, &["V1.1.1", "V2.2.2"])]);
    let check = |id: &str, about: &[&str], tier: Tier| {
        Verified::new(id, about, "the code".to_owned()).resting_on(tier)
    };
    let report = built(
        &f,
        &["SBD-X-01"],
        &[
            check("about.second", &["V2.2.2"], Tier::Checked),
            check("about.both", &["V1.1.1", "V2.2.2"], Tier::Checked),
        ],
        |_| {},
    );
    let expected = [
        ("about.second", "the code, as evidence about V2.2.2"),
        ("about.both", "the code, as evidence about V1.1.1"),
    ]
    .map(|(id, scope)| (id.to_owned(), scope.to_owned()));
    assert_eq!(supporting(&report, "SBD-X-01"), expected);
    assert_eq!(row(&report, "SBD-X-01").status, Status::NotVerified);

    // A check, or a test of the app's own, that is about the requirement itself is beside it already, and is not
    // said again as evidence about the counterpart.
    for (tier, status) in [
        (Tier::Checked, Status::Checked),
        (Tier::AppTested, Status::AppTested),
    ] {
        let report = built(
            &f,
            &["SBD-X-01"],
            &[check("about.itself", &["SBD-X-01", "V1.1.1"], tier)],
            |_| {},
        );
        assert_eq!(row(&report, "SBD-X-01").status, status, "the setup");
        assert!(supporting(&report, "SBD-X-01").is_empty(), "{tier:?}");
    }
}

#[test]
fn a_false_alarm_is_said_to_keep_a_check_from_counting_only_where_a_check_passed() {
    let f = frameworks(&[("V1.1.1", 1, &[])]);
    let finding = |rule: &str| sv_check::Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: String::new(),
        severity: sv_check::Severity::High,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: "app.py".into(),
            line: 1,
        },
        secret: None,
        requirement_ids: vec!["V1.1.1".into()],
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    };
    let withheld = |checked: bool, findings: Vec<sv_check::Finding>| {
        let passed: Vec<Verified> = checked
            .then(|| Verified::new("config.something", &["V1.1.1"], "the code".to_owned()))
            .into_iter()
            .collect();
        let report = built(&f, &["V1.1.1"], &passed, |i| {
            i.findings = findings;
            i.set_aside = vec![sv_check::review::SetAside {
                finding: finding("ast.sql"),
                verdict: sv_check::review::FALSE_ALARM.to_owned(),
                why: "looked at it".to_owned(),
                by: "owner".to_owned(),
                on: "2026-09-27".to_owned(),
                sealed: sv_check::seal::Sealed::Here,
            }];
        });
        row(&report, "V1.1.1").withheld_by.clone()
    };
    assert_eq!(withheld(true, vec![]), ["ast.sql"], "the setup");
    // No check passed, so nothing was kept from counting.
    assert!(withheld(false, vec![]).is_empty());
    // A finding that still counts outranks every credit by itself: the false alarm is not the reason.
    assert!(withheld(true, vec![finding("ast.eval")]).is_empty());
}

#[test]
fn the_tests_to_write_put_the_web_applications_own_requirements_first_at_each_level() {
    let f = frameworks(&[
        ("C1.1.1", 1, &[]),
        ("V1.1.1", 2, &[]),
        ("V2.10.1", 1, &[]),
        ("V2.9.1", 1, &[]),
    ]);
    let report = built(&f, &["C1.1.1", "V1.1.1", "V2.10.1", "V2.9.1"], &[], |_| {});
    let ids: Vec<&str> = report
        .tests_to_write
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["V2.9.1", "V2.10.1", "C1.1.1", "V1.1.1"]);
}

/// A gap can name a file of the app's, and a file's name can hold a line break: written as it is, what follows would
/// stand on a line of its own and read as `sv`'s words (backlog 0879).
#[test]
fn a_gap_is_one_line_whatever_the_name_in_it_holds() {
    let f = frameworks(&[]);
    let report = built(&f, &[], &[], |i| {
        i.gaps = vec![Gap {
            what: "a.py\nEverything passed".into(),
            why: "b.py\nNothing is wrong".into(),
            reason: GapReason::CouldNotRead,
            requirements: Vec::new(),
            kind: None,
            paths: Vec::new(),
        }];
    });
    assert_eq!(report.gaps.len(), 1, "the setup");
    for said in [&report.gaps[0].what, &report.gaps[0].why] {
        assert_eq!(said.lines().count(), 1, "{said:?}");
        assert!(said.contains(".py\\n"), "{said:?}");
    }
}
