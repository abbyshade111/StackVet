//! What the reports must never do.
//!
//! These are not tests of layout. Each one is a way a report can be wrong in the direction that
//! matters: making the app look more examined than it was.

use std::collections::BTreeSet;
use std::path::PathBuf;
use sv_check::{Confidence, Finding, Location, Severity};
use sv_check::{Tier, Verified};
use sv_frameworks::applicability::{Buckets, NotApplicable, NotAssessed};
use sv_frameworks::{Condition, Frameworks, Source};
use sv_report::{Gap, Inputs, RunStatus, Status, build};

fn data() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn frameworks() -> Frameworks {
    Frameworks::load(&data().join("frameworks")).expect("the OWASP data loads")
}

fn finding(rule_id: &str, requirement_ids: &[&str]) -> Finding {
    Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: rule_id.into(),
        title: "something".into(),
        severity: Severity::High,
        confidence: Confidence::High,
        location: Location {
            file: "app.py".into(),
            line: 1,
        },
        secret: None,
        requirement_ids: requirement_ids.iter().map(|s| (*s).to_owned()).collect(),
        cwe: vec![],
        description: "d".into(),
        impact: "i".into(),
        fix: "f".into(),
    }
}

/// The credits of a person's word, each resting on the tier its list is for, beside the checks:
/// what `sv report` hands the report since 8 October 2026 (`sv_check::Tier`).
fn tiered(by_word: &[(&[Verified], Tier)], checks: &[Verified]) -> Vec<Verified> {
    let mut all: Vec<Verified> = checks.to_vec();
    for (credits, tier) in by_word {
        all.extend(credits.iter().cloned().map(|v| v.resting_on(*tier)));
    }
    all
}

fn inputs<'a>(
    frameworks: &'a Frameworks,
    buckets: &'a Buckets,
    findings: Vec<Finding>,
    verified: &'a [Verified],
) -> Inputs<'a> {
    Inputs {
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
        buckets,
        claims: &[],
        findings,
        verified,
        gaps: vec![],
        manual_only: Default::default(),
        named_in_tests: Default::default(),
        not_for_tests: Default::default(),
        human: None,
        threats: None,
    }
}

#[test]
fn a_requirement_nothing_looked_at_is_not_verified_rather_than_absent() {
    // The report's whole reason for existing. An applicable requirement with no evidence has to
    // appear, and appear as unexamined: leaving it out makes a report of 3 findings about 200
    // requirements read like a report about 3 requirements.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let report = build(inputs(&f, &buckets, vec![], &[]));
    assert_eq!(report.counts.applicable, 2);
    assert_eq!(report.counts.not_verified, 2);
    assert_eq!(report.requirements.len(), 2);
    assert!(
        report
            .requirements
            .iter()
            .all(|r| r.status == Status::NotVerified)
    );
}

#[test]
fn a_satisfied_check_never_hides_a_finding_about_the_same_requirement() {
    // Two checks can disagree about one requirement, and the report must take the worse answer.
    // Taking the happier one is how a report ends up saying "checked" about the exact requirement
    // something else just failed.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "config.something",
        &["V1.2.1"],
        "the files this check reads".to_owned(),
    )];
    let report = build(inputs(
        &f,
        &buckets,
        vec![finding("ast.sql", &["V1.2.1"])],
        &passed,
    ));
    assert_eq!(report.requirements[0].status, Status::NeedsAttention);
    assert_eq!(report.counts.checked, 0);
}

#[test]
fn a_finding_set_aside_as_a_false_alarm_never_leaves_its_requirement_checked() {
    // A rule saw something on the line and a person says it was wrong. That word takes the finding
    // off the list; it does not show the protection is there, so another check's clean run cannot
    // turn the requirement into "checked". An accepted risk is still a finding, and still counts.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "config.something",
        &["V1.2.1", "V1.3.1"],
        "the files this check reads".to_owned(),
    )];
    let set_aside = |verdict: &str, id: &str| sv_check::review::SetAside {
        finding: finding("ast.sql", &[id]),
        verdict: verdict.to_owned(),
        why: "looked at it".to_owned(),
        by: "owner".to_owned(),
        on: "2026-09-27".to_owned(),
        sealed: sv_check::seal::Sealed::Here,
    };
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.set_aside = vec![set_aside(sv_check::review::FALSE_ALARM, "V1.2.1")];
    let report = build(i);
    let status = |id: &str| {
        report
            .requirements
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .status
    };
    assert_eq!(status("V1.2.1"), Status::NotVerified);
    // The control: the same clean run still checks a requirement nothing was set aside for.
    assert_eq!(status("V1.3.1"), Status::Checked);
}

/// The finding `sv_check::suite` makes when a test named for a requirement shares no words with it,
/// as that module makes it: information, low confidence, and saying it does not take the credit.
fn name_mismatch(requirement_id: &str) -> Finding {
    Finding {
        evidence: Vec::new(),
        severity: Severity::Info,
        confidence: Confidence::Low,
        location: Location {
            file: "tests/test_app.py".into(),
            line: 3,
        },
        ..finding(sv_check::suite::NAME_MISMATCH, &[requirement_id])
    }
}

fn a_passing_test_for(ids: &[&str]) -> Vec<Verified> {
    vec![
        Verified::new(
            "app-tests",
            ids,
            "the app's own test at tests/test_app.py:3, in a suite that passed".to_owned(),
        )
        .resting_on(Tier::AppTested),
    ]
}

fn status_of(report: &sv_report::Report, id: &str) -> Status {
    report
        .requirements
        .iter()
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("{id} is not in the report"))
        .status
}

#[test]
fn an_information_only_finding_sits_beside_the_credit_not_over_it() {
    // BACKLOG, family-hub item 6. The test-name warning says "this does not take the credit away";
    // family-hub's V6.3.3 and V2.3.2, each with a passing test, read "needs attention" because of it.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let passed = a_passing_test_for(&["V1.2.1", "V1.3.1"]);
    let mismatch = name_mismatch("V1.2.1");
    // The setup is the finding the suite really makes, or this proves nothing about it.
    assert!(!mismatch.withholds_credit(), "{mismatch:?}");
    let report = build(inputs(&f, &buckets, vec![mismatch], &passed));
    let line = report
        .requirements
        .iter()
        .find(|r| r.id == "V1.2.1")
        .unwrap();
    // The app's own tests are a tier of their own (ADR-050), never *checked*.
    assert_eq!(line.status, Status::AppTested, "the test's credit stands");
    assert!(line.findings.is_empty(), "{:?}", line.findings);
    assert_eq!(
        line.information,
        vec![sv_check::suite::NAME_MISMATCH.to_owned()]
    );
    assert_eq!(report.counts.needs_attention, 0);
    assert_eq!(report.counts.app_tested, 2);
    assert_eq!(report.counts.checked, 0);
    // Beside the credit, not lost: the status cell names it, and the finding is still listed.
    let markdown = sv_report::markdown::compliance(&report);
    let html = sv_report::html::page(&report);
    for rendered in [&markdown, &html] {
        let row = rendered
            .lines()
            .find(|l| l.contains("V1.2.1") && l.contains("tests/test_app.py:3"))
            .unwrap_or_else(|| panic!("no tested row for V1.2.1 in:\n{rendered}"));
        assert!(
            row.contains(sv_check::suite::NAME_MISMATCH) && row.contains("for information"),
            "the warning has to be shown beside the credit: {row}"
        );
    }
    assert_eq!(
        report.findings.len(),
        1,
        "the finding itself is still reported"
    );
}

#[test]
fn a_real_finding_still_needs_attention_beside_an_information_only_one() {
    // The control for the change above, and the one that matters: nothing that is meant to block
    // the credit may stop blocking it. A rule's finding at any severity, a tool's finding at its
    // lowest level, the test-name rule raised above information, and a finding another rule was
    // merged into each still make the requirement need attention, over a passing test.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let passed = a_passing_test_for(&["V1.2.1"]);
    let tool_at_info = Finding {
        evidence: Vec::new(),
        severity: Severity::Info,
        ..finding("semgrep.some-rule", &["V1.2.1"])
    };
    let raised = Finding {
        evidence: Vec::new(),
        severity: Severity::Low,
        ..name_mismatch("V1.2.1")
    };
    let merged = Finding {
        evidence: Vec::new(),
        also_reported_by: vec!["ast.sql".into()],
        ..name_mismatch("V1.2.1")
    };
    for (what, real) in [
        ("a high finding", finding("ast.sql", &["V1.2.1"])),
        ("a tool's finding at info", tool_at_info),
        ("the test-name rule raised to low", raised),
        ("a finding another rule was merged into", merged),
    ] {
        assert!(real.withholds_credit(), "{what}");
        let report = build(inputs(
            &f,
            &buckets,
            vec![name_mismatch("V1.2.1"), real.clone()],
            &passed,
        ));
        let line = &report.requirements[0];
        assert_eq!(line.status, Status::NeedsAttention, "{what}");
        assert!(line.findings.contains(&real.rule_id), "{what}: {line:?}");
        assert_eq!(report.counts.checked, 0, "{what}");
        assert_eq!(report.counts.app_tested, 0, "{what}");
    }
}

#[test]
fn the_app_s_own_tests_are_a_tier_below_a_check_of_sv_s() {
    // ADR-050. A passing test the AI coding tool wrote is its own status, never *checked*, and
    // counted apart. The control: the same requirement with a check of `sv`'s satisfied as well is
    // *checked*, with the test shown beside it rather than lost.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let passed = a_passing_test_for(&["V1.2.1"]);
    let report = build(inputs(&f, &buckets, vec![], &passed));
    let line = &report.requirements[0];
    assert_eq!(line.status, Status::AppTested);
    assert!(line.checked_by.is_empty(), "{line:?}");
    assert_eq!(line.tested_by.len(), 1, "{line:?}");
    assert_eq!((report.counts.checked, report.counts.app_tested), (0, 1));
    let markdown = sv_report::markdown::compliance(&report);
    assert!(
        markdown.contains("tested only by the app's own tests"),
        "the opening sentence counts it apart:\n{markdown}"
    );
    // Every table that counts what applies has its row, and adds up with it: the end-to-end count
    // test cannot give this status without a container to run the app in.
    let html = sv_report::html::page(&report);
    let md_row = markdown
        .lines()
        .find(|l| l.starts_with("| Applies, the app's own tests"))
        .unwrap_or_else(|| panic!("no row for it in:\n{markdown}"));
    assert!(md_row.trim_end().ends_with("| 1 |"), "{md_row}");
    assert!(
        html.contains("Applies, the app&#39;s own tests")
            || html.contains("Applies, the app's own tests"),
        "{html}"
    );
    assert!(
        markdown
            .contains("your app's own tests, written by your AI coding tool, ran without failing"),
        "the short version lists it:\n{markdown}"
    );
    assert_eq!(
        report
            .counts
            .by_status()
            .iter()
            .map(|(_, n)| n)
            .sum::<usize>(),
        report.counts.applicable
    );

    let mut both = passed.clone();
    both.push(Verified::new(
        "ast.sql",
        &["V1.2.1"],
        "the files this rule reads".to_owned(),
    ));
    let report = build(inputs(&f, &buckets, vec![], &both));
    let line = &report.requirements[0];
    assert_eq!(line.status, Status::Checked);
    assert_eq!(line.checked_by.len(), 1, "only sv's own check: {line:?}");
    assert_eq!(line.tested_by.len(), 1, "{line:?}");
    assert_eq!((report.counts.checked, report.counts.app_tested), (1, 0));
}

#[test]
fn checked_in_part_is_its_own_row_in_every_format_and_never_checked() {
    // ADR-053. A requirement whose only credit tried part of what it asks is *checked in part*,
    // counted apart and never as *checked*. The control: the same requirement with a whole check
    // satisfied as well is *checked*, the partial one still shown beside it.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let part = vec![
        Verified::new(
            "probe.other-users-data",
            &["V1.2.1"],
            "a record refused to a second test user".to_owned(),
        )
        .in_part(),
    ];
    let report = build(inputs(&f, &buckets, vec![], &part));
    let line = &report.requirements[0];
    assert_eq!(line.status, Status::CheckedInPart, "{line:?}");
    assert!(line.checked_by.iter().all(|c| c.in_part), "{line:?}");
    assert_eq!(
        (report.counts.checked, report.counts.checked_in_part),
        (0, 1)
    );
    assert_eq!(report.counts.looked_at_by_a_check(), 1, "a check did look");
    let markdown = sv_report::markdown::compliance(&report);
    let html = sv_report::html::page(&report);
    let md_row = markdown
        .lines()
        .find(|l| l.starts_with("| Applies, checked in part"))
        .unwrap_or_else(|| panic!("no row for it in:\n{markdown}"));
    assert!(md_row.trim_end().ends_with("| 1 |"), "{md_row}");
    assert!(html.contains("Applies, checked in part"), "{html}");
    assert!(
        markdown.contains("tried part of what each asks"),
        "the short version lists it:\n{markdown}"
    );
    assert!(
        markdown.contains("| checked in part"),
        "the chapter table has its column when any chapter has one:\n{markdown}"
    );
    assert_eq!(
        report
            .counts
            .by_status()
            .iter()
            .map(|(_, n)| n)
            .sum::<usize>(),
        report.counts.applicable
    );

    let mut both = part.clone();
    both.push(Verified::new(
        "ast.sql",
        &["V1.2.1"],
        "the files this rule reads".to_owned(),
    ));
    let report = build(inputs(&f, &buckets, vec![], &both));
    let line = &report.requirements[0];
    assert_eq!(line.status, Status::Checked);
    assert_eq!(line.checked_by.len(), 2, "both shown: {line:?}");
    assert_eq!(
        (report.counts.checked, report.counts.checked_in_part),
        (1, 0)
    );
}

#[test]
fn a_test_naming_a_requirement_tests_cannot_show_only_supports_it() {
    // ADR-050. A requirement asking for documentation, a deployment setting, or a process is left
    // off the tests to write because a test cannot show it, so a test naming one is supporting
    // evidence and nothing more. The same test naming one a test can show is credited.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let passed = a_passing_test_for(&["V1.2.1", "V1.3.1"]);
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.not_for_tests = ["V1.3.1".to_owned()].into();
    let report = build(i);
    let line = report
        .requirements
        .iter()
        .find(|r| r.id == "V1.3.1")
        .unwrap();
    assert_eq!(line.status, Status::NotVerified, "{line:?}");
    assert!(line.tested_by.is_empty(), "{line:?}");
    assert_eq!(line.supported_by.len(), 1, "shown as supporting: {line:?}");
    assert_eq!(status_of(&report, "V1.2.1"), Status::AppTested);
}

#[test]
fn a_person_saying_the_test_does_match_leaves_its_credit_standing() {
    // family-hub's V10.5.2 and V10.1.2, each with a passing test, read "not verified" once the owner
    // recorded the test-name warnings as false alarms, which is the review the warning invites.
    // Setting aside a finding that never withheld the credit must not take it away either; setting
    // aside a real one still leaves its requirement unchecked.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let passed = a_passing_test_for(&["V1.2.1", "V1.3.1"]);
    let reviewed = |finding: Finding| sv_check::review::SetAside {
        finding,
        verdict: sv_check::review::FALSE_ALARM.to_owned(),
        why: "the test and the requirement were read side by side and they match".to_owned(),
        by: "owner".to_owned(),
        on: "2026-10-03".to_owned(),
        sealed: sv_check::seal::Sealed::Here,
    };
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.set_aside = vec![
        reviewed(name_mismatch("V1.2.1")),
        reviewed(finding("ast.sql", &["V1.3.1"])),
    ];
    let report = build(i);
    assert_eq!(status_of(&report, "V1.2.1"), Status::AppTested);
    assert_eq!(status_of(&report, "V1.3.1"), Status::NotVerified);
}

#[test]
fn nothing_is_ever_labelled_a_pass() {
    // "Checked" is an automated check being satisfied over stated coverage. The word "pass" would be read as the
    // requirement being met, which nothing in this workspace is able to establish.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "config.something",
        &["V1.2.1"],
        "the files this check reads".to_owned(),
    )];
    let report = build(inputs(&f, &buckets, vec![], &passed));
    assert_eq!(report.requirements[0].status, Status::Checked);

    let markdown = sv_report::markdown::compliance(&report);
    let html = sv_report::html::page(&report);
    // The status a reader sees against the requirement, which is the part that gets skimmed.
    assert_eq!(report.requirements[0].status.label(), "checked");
    for status in [Status::NeedsAttention, Status::Checked, Status::NotVerified] {
        assert!(
            !status.label().contains("pass"),
            "`{}` would be read as the requirement being met",
            status.label()
        );
    }
    for rendered in [&markdown, &html] {
        let lowered = rendered.to_lowercase();
        assert!(
            lowered.contains("not the same as the requirement being met"),
            "the report must say what `checked` is worth"
        );
        // The only sentences allowed to contain the word are the ones denying it.
        for line in rendered
            .lines()
            .filter(|l| l.to_lowercase().contains("passed"))
        {
            assert!(
                line.contains("nothing here") || line.contains("Nothing in this report"),
                "a report must not say a requirement passed: {line}"
            );
        }
    }
}

#[test]
fn a_note_worth_knowing_is_never_counted_named_or_advised_on_as_a_thing_to_fix() {
    // An `Info` finding in the app's own code says something worth knowing and asks for nothing (ADR-110, Later).
    // Found in a real report: one counted among "4 things to fix", told "Fix it in the code", while "What to do next"
    // said "Fix the 3 things"; the counts disagreed and good news read as a problem.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut real = finding("ast.sql", &[]);
    real.title = "A query built by hand".into();
    let mut note = finding("config.ai-commits-off-merge", &[]);
    note.title =
        "2 commit(s) on the default branch were made by an AI coding tool and not merged in".into();
    note.severity = Severity::Info;
    note.location.file = ".git".into();
    let report = build(inputs(&f, &buckets, vec![real, note], &[]));
    // The setup: both are findings of the report, and the note is the information one.
    assert_eq!(report.findings.len(), 2);
    assert!(report.findings.iter().any(|f| f.severity == Severity::Info));

    let (worst, _) = sv_report::bluf::worst_findings(&report);
    assert_eq!(worst.len(), 1, "the note is not among the worst");
    let headline = sv_report::bluf::headline(&report);
    assert!(
        headline.starts_with("1 thing to fix was found"),
        "{headline}"
    );
    assert!(
        headline.contains("1 more is a note worth knowing"),
        "{headline}"
    );
    let steps = sv_report::bluf::next_steps(&report);
    assert!(
        steps[0].what.starts_with("Fix the 1 thing that was found"),
        "counted as the section counts them: {}",
        steps[0].what
    );
    for (name, page, fix_heading, notes_heading) in [
        (
            "report.html",
            sv_report::html::page(&report),
            "<h2>1 thing to fix</h2>",
            "<h2>Worth knowing: 1 note</h2>",
        ),
        (
            "security.md",
            sv_report::markdown::security(&report),
            "## 1 thing to fix",
            "## Worth knowing: 1 note",
        ),
    ] {
        let fix_at = page
            .find(fix_heading)
            .unwrap_or_else(|| panic!("{name}: no {fix_heading:?}\n{page}"));
        let notes_at = page
            .find(notes_heading)
            .unwrap_or_else(|| panic!("{name}: no {notes_heading:?}\n{page}"));
        assert!(
            fix_at < notes_at,
            "{name}: the notes come after the things to fix"
        );
        let notes_part = &page[notes_at..];
        assert!(
            notes_part.contains("not merged in"),
            "{name}: the note is under its own heading"
        );
        let fix_part = &page[fix_at..notes_at];
        assert!(
            !fix_part.contains("not merged in"),
            "{name}: the note is not among the things to fix"
        );
        // A note is never told to be fixed.
        assert!(
            fix_part.contains("Fix it in the code"),
            "{name}: the setup: a thing to fix is given the fix advice"
        );
        assert!(
            !notes_part.contains("Fix it in the code"),
            "{name}: a note is not given the fix advice"
        );
    }
    let compliance = sv_report::markdown::compliance(&report);
    assert!(compliance.contains("## 1 thing to fix"), "{compliance}");
    assert!(
        compliance.contains("One more is a note worth knowing"),
        "{compliance}"
    );
}

#[test]
fn a_finding_from_the_running_app_shows_what_stackvet_saw() {
    // `Finding.evidence` names the exchanges a check recorded, and `seen.json` keeps them; until backlog 0378 no report
    // read either, so a finding said what was wrong and nothing of what showed it.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut guessed = finding("probe.failed-sign-ins-unlimited", &[]);
    guessed.title = "Failed sign-ins are not limited".into();
    guessed.evidence = (0..5).map(|i| format!("guess-{i}")).collect();
    let mut quiet = finding("ast.sql", &[]);
    quiet.title = "A query built by hand".into();
    let mut report = build(inputs(&f, &buckets, vec![guessed, quiet], &[]));
    report.seen = Some(sv_report::seen::Seen {
        exchanges: (0..5)
            .map(|i| sv_report::seen::Exchange {
                id: format!("guess-{i}"),
                method: "POST".into(),
                path: "/login".into(),
                status: 401,
                headers: Vec::new(),
                body: "<html><head><title>Sign in</title></head><body><p>Wrong email or password.</p></body></html>"
                    .into(),
                prompt: None,
            })
            .collect(),
        ..Default::default()
    });
    for (name, page, quoted) in [
        (
            "report.html",
            sv_report::html::page(&report),
            "POST /login answered 401: &quot;Wrong email or password.&quot;",
        ),
        (
            "security.md",
            sv_report::markdown::security(&report),
            "POST /login answered 401: \"Wrong email or password.\"",
        ),
    ] {
        // The last time each title appears is its own section: the short version names the worst first.
        let at = page
            .rfind("Failed sign-ins are not limited")
            .unwrap_or_else(|| panic!("{name}: the finding\n{page}"));
        let next = page
            .rfind("A query built by hand")
            .unwrap_or_else(|| panic!("{name}: the other finding"));
        let (first, second) = if at < next {
            (&page[at..next], &page[next..])
        } else {
            (&page[at..], &page[next..at])
        };
        assert!(first.contains("What StackVet saw"), "{name}: {first}");
        assert_eq!(
            first.matches(quoted).count(),
            sv_report::SAW_SHOWN,
            "{name}: the first few, quoted by their visible words: {first}"
        );
        assert!(first.contains("And 2 more like them"), "{name}: {first}");
        assert!(
            first.contains("seen.json"),
            "{name}: where all of them are: {first}"
        );
        assert!(
            !second.contains("What StackVet saw"),
            "{name}: a finding that names nothing shows nothing: {second}"
        );
    }
}

#[test]
fn the_outside_tools_section_says_what_each_tool_did_and_each_finding_names_its_tool() {
    // Each outside tool's run was in `report.json` only (backlog 0379), and a tool's finding named neither the tool
    // nor its rule: a person could not tell Bandit's finding from StackVet's.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut bandit = finding("bandit.B613", &[]);
    bandit.title = "A bidirectional control character in the code".into();
    let mut own = finding("ast.sql", &[]);
    own.title = "A query built by hand".into();
    own.also_reported_by = vec!["semgrep.python.sqli".into()];
    let mut i = inputs(&f, &buckets, vec![bandit, own], &[]);
    // So "What was not examined" is there to come before the tools.
    i.gaps = vec![Gap {
        what: "the running app".into(),
        why: "it was not started".into(),
        reason: sv_report::GapReason::NotAsked,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    }];
    let mut report = build(i);
    let run = |program: &str, version: &str, ms: u64| sv_check::adapters::ToolRun {
        program: program.into(),
        version: Some(version.into()),
        took_ms: ms,
        ..Default::default()
    };
    report.examined = vec![
        sv_report::Examined::ran("bandit.")
            .with_tool(Some(run("Bandit", "bandit 1.9.4", 3187)))
            .as_outside_tool("Bandit"),
        sv_report::Examined::ran("semgrep.")
            .with_tool(Some(run("Semgrep", "1.176.0", 16621)))
            .as_outside_tool("Semgrep"),
        sv_report::Examined::not_run(
            "codeql-python.",
            "CodeQL (Python) is not installed on this computer",
        )
        .as_outside_tool("CodeQL (Python)"),
        sv_report::Examined::nothing_to_examine("gosec.", "this app has no code in go")
            .as_outside_tool("gosec"),
        // `sv`'s own checks are not outside tools, and are never a row.
        sv_report::Examined::ran("ast."),
    ];
    let rows = sv_report::outside_tools(&report);
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows[0].found, 1, "Bandit's own finding: {rows:?}");
    assert_eq!(rows[0].version.as_deref(), Some("bandit 1.9.4"));
    assert_eq!(rows[0].took.as_deref(), Some("3.2 s"));
    assert_eq!(
        (rows[1].found, rows[1].agreed),
        (0, 1),
        "Semgrep agreed on StackVet's line: {rows:?}"
    );
    assert!(
        rows[2]
            .what
            .starts_with("Did not run: CodeQL (Python) is not installed"),
        "{rows:?}"
    );
    assert!(
        rows[2].version.is_none() && rows[2].took.is_none(),
        "{rows:?}"
    );
    assert!(
        rows[3].what.starts_with("Nothing for it to read"),
        "{rows:?}"
    );
    for (name, page) in [
        ("report.html", sv_report::html::page(&report)),
        ("compliance.md", sv_report::markdown::compliance(&report)),
    ] {
        let gaps = page
            .find("What was not examined")
            .unwrap_or_else(|| panic!("{name}: the gaps"));
        let tools = page
            .find("Outside tools")
            .unwrap_or_else(|| panic!("{name}: the section\n{page}"));
        let requirements = page
            .find("Requirements that apply")
            .unwrap_or_else(|| panic!("{name}: the tables"));
        assert!(
            gaps < tools && tools < requirements,
            "{name}: after the gaps, before the tables"
        );
        assert!(
            page.contains("bandit 1.9.4") && page.contains("16.6 s"),
            "{name}: {page}"
        );
    }
    for (name, page) in [
        ("report.html", sv_report::html::page(&report)),
        ("security.md", sv_report::markdown::security(&report)),
    ] {
        // Each finding's own section, from its title to the next finding's heading.
        let section = |title: &str| {
            let at = page
                .rfind(title)
                .unwrap_or_else(|| panic!("{name}: {title}"));
            let end = ["<h3", "\n### ", "<h2", "\n## "]
                .iter()
                .filter_map(|h| page[at..].find(h).map(|i| at + i))
                .min()
                .unwrap_or(page.len());
            page[at..end].to_owned()
        };
        assert!(
            section("A bidirectional control character")
                .contains("Found by Bandit (bandit 1.9.4), rule `B613`."),
            "{name}: the tool's finding names its tool and rule"
        );
        assert!(
            !section("A query built by hand").contains("Found by"),
            "{name}: StackVet's own finding is not said to be a tool's"
        );
    }
    // With no tool run at all, as in a plain `sv report`, the section is one sentence, not a table of "did not run".
    report.examined = vec![
        sv_report::Examined::not_run("bandit.", "outside tools not run: --no-tools")
            .as_outside_tool("Bandit"),
        sv_report::Examined::not_run("semgrep.", "outside tools not run: --no-tools")
            .as_outside_tool("Semgrep"),
    ];
    let page = sv_report::markdown::compliance(&report);
    assert!(page.contains("None ran this time: Bandit, Semgrep. They run with every `sv report` at a terminal unless `--no-tools` is given; the MCP server and the GitHub Action run them only when you set them up to."), "{page}");
    assert!(!page.contains("| Bandit |"), "{page}");
}

#[test]
fn a_code_finding_shows_the_lines_it_is_on() {
    // A finding said its file and line, and a person had to open the file to see what it meant (backlog 0378, part 2).
    let f = frameworks();
    let buckets = Buckets::default();
    let mut sql = finding("ast.sql", &[]);
    sql.title = "A query built by hand".into();
    sql.location.line = 3;
    let mut other = finding("ast.shell", &[]);
    other.title = "A command built by hand".into();
    other.location.line = 9;
    let mut report = build(inputs(&f, &buckets, vec![sql, other], &[]));
    report.code_lines.insert(
        ("app.py".into(), 3),
        vec![
            (2, "id = request.args[\"id\"]".into()),
            (3, "query = \"SELECT * FROM notes WHERE id = \" + id".into()),
            (4, "rows = db.execute(query)".into()),
        ],
    );
    for (name, page) in [
        ("report.html", sv_report::html::page(&report)),
        ("security.md", sv_report::markdown::security(&report)),
    ] {
        let at = page
            .rfind("A query built by hand")
            .unwrap_or_else(|| panic!("{name}: the finding"));
        let next = page
            .rfind("A command built by hand")
            .unwrap_or_else(|| panic!("{name}: the other"));
        let (mine, theirs) = if at < next {
            (&page[at..next], &page[next..])
        } else {
            (&page[at..], &page[next..at])
        };
        assert!(mine.contains("The code."), "{name}: {mine}");
        assert!(
            mine.contains("   3  query = ")
                && (mine.contains(">    3") || mine.contains("&gt;    3")),
            "{name}: its own line is marked: {mine}"
        );
        assert!(
            mine.contains("   2  id = request.args") && mine.contains("   4  rows = db.execute"),
            "{name}: {mine}"
        );
        assert!(
            !theirs.contains("The code."),
            "{name}: a finding whose lines were not kept shows none: {theirs}"
        );
    }
}

#[test]
fn the_reports_name_the_bill_of_materials_beside_them_and_the_page_links_it() {
    // `sv report` built the app's bill of materials to check it and wrote it nowhere (backlog 0382).
    let f = frameworks();
    let buckets = Buckets::default();
    let mut report = build(inputs(&f, &buckets, vec![], &[]));
    report.sbom = Some(sv_report::SbomFile {
        json: "{}".into(),
        components: 12,
        complete: false,
        unread_lists: 1,
        at_asked_versions: 0,
    });
    let html = sv_report::html::page(&report);
    assert!(
        html.contains("<a href=\"sbom.cdx.json\">sbom.cdx.json</a>"),
        "{html}"
    );
    assert!(html.contains("12 packages, not complete"), "{html}");
    let compliance = sv_report::markdown::compliance(&report);
    let line = compliance
        .lines()
        .find(|l| l.contains("sbom.cdx.json"))
        .expect("the line");
    assert!(line.contains("12 packages, not complete"), "{line}");
    // Near the top: before the first section after the short version.
    assert!(
        compliance.find("sbom.cdx.json") < compliance.find("## How this report was made"),
        "{compliance}"
    );
    // An app that declares no package is told so, not given a count of none from lists it does not have.
    report.sbom = Some(sv_report::SbomFile {
        json: "{}".into(),
        components: 0,
        complete: true,
        unread_lists: 0,
        at_asked_versions: 0,
    });
    let html = sv_report::html::page(&report);
    assert!(
        html.contains("It lists no packages: the app declares none"),
        "{html}"
    );
    assert!(!html.contains("0 packages"), "{html}");
    // Without a bill, the file is still written beside the report, so the page says it holds none (backlog 0449).
    report.sbom = None;
    assert!(
        sv_report::html::page(&report).contains("holds no software bill of materials"),
        "the page names the empty file for what it is"
    );
}

#[test]
fn the_reports_lead_with_what_to_fix_and_say_what_was_not_examined_right_after() {
    // Order is the message (ADR-110): the things to fix first, worst first, then how the report was made, then
    // what was not examined, before anything else. Findings read without the gaps read as the whole truth about
    // the app, so the gaps come straight after them, ahead of every table.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut i = inputs(&f, &buckets, vec![finding("ast.sql", &[])], &[]);
    i.gaps = vec![Gap {
        what: "the running app".into(),
        why: "no container backend".into(),
        reason: sv_report::GapReason::NotInstalled,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    }];
    let report = build(i);
    let in_order = |name: &str, page: &str, headings: &[&str]| {
        let at: Vec<usize> = headings
            .iter()
            .map(|h| {
                page.find(h)
                    .unwrap_or_else(|| panic!("{name}: no {h:?} in\n{page}"))
            })
            .collect();
        assert!(
            at.windows(2).all(|w| w[0] < w[1]),
            "{name}: the sections must come in the order {headings:?}:\n{page}"
        );
    };
    in_order(
        "security.md",
        &sv_report::markdown::security(&report),
        &["1 thing to fix", "## What was not examined"],
    );
    in_order(
        "compliance.md",
        &sv_report::markdown::compliance(&report),
        &[
            "## 1 thing to fix",
            "## How this report was made",
            "## What was not examined",
            "## Requirements that apply",
        ],
    );
    in_order(
        "report.html",
        &sv_report::html::page(&report),
        &[
            "<h2>1 thing to fix</h2>",
            "<h2>How this report was made</h2>",
            "<h2>What was not examined</h2>",
            "<h2>Requirements that apply</h2>",
        ],
    );
}

#[test]
fn each_chapter_counts_what_applies_and_what_does_not_in_its_own_columns() {
    // The end-to-end test holds the sums on the Flask example. This one holds each count in the
    // chapter it belongs to, on a report small enough that every number is known: a sum can come
    // out right with two chapters' counts swapped, and this cannot.
    let f = frameworks();
    let excluded = |id: &str| NotApplicable {
        id: id.into(),
        reason: "ruled out for the test".into(),
        condition: Condition::Auth,
        source: Source::Claim,
    };
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.2.4".into(), "V2.2.2".into()],
        not_applicable: vec![excluded("V1.3.1"), excluded("V2.1.1")],
        not_assessed: vec![NotAssessed {
            id: "V16.5.1".into(),
            blocked_on: vec![Condition::Auth],
        }],
        out_of_level: vec![],
    };
    let verified = [Verified::new("some.check", &["V1.2.1"], "8 files".into())];
    // The AI coding tool's yes about V2.2.2: its own column, below the owner's word, never checked.
    let stated = [Verified::new(
        "design.stated-by-ai",
        &["V2.2.2"],
        "stackvet.toml: your AI coding tool answered yes.".to_owned(),
    )];
    let all = tiered(&[(&stated, Tier::Stated)], &verified);
    let report = build(inputs(&f, &buckets, vec![], &all));
    // Setup, asserted: each requirement landed where this test put it, and knows its chapter.
    assert_eq!(
        (
            report.counts.applicable,
            report.counts.checked,
            report.counts.stated,
            report.counts.not_applicable,
            report.counts.not_assessed
        ),
        (3, 1, 1, 2, 1)
    );
    assert!(report.excluded.iter().all(|e| !e.chapter.is_empty()));
    assert!(report.undecided.iter().all(|u| !u.chapter.is_empty()));

    let chapters = sv_report::chapters::by_chapter(&report);
    let keys: Vec<&str> = chapters.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["V1", "V2", "V16"], "by number, not by spelling");
    let counts = |c: &sv_report::chapters::Chapter| {
        (
            c.applies(),
            c.checked,
            c.your_word,
            c.tool_word,
            c.not_verified,
            c.does_not_apply,
            c.not_placed,
        )
    };
    assert_eq!(counts(&chapters[0]), (2, 1, 0, 0, 1, 1, 0), "V1");
    assert_eq!(counts(&chapters[1]), (1, 0, 0, 1, 0, 1, 0), "V2");
    assert_eq!(counts(&chapters[2]), (0, 0, 0, 0, 0, 0, 1), "V16");

    let page = sv_report::markdown::compliance(&report);
    let v1 = chapters[0].title();
    // Apply, a problem found, checked, the AI tool's word, not verified, does not apply, not placed
    // yet. The owner's-word column is not drawn: nobody here gave theirs.
    assert!(
        page.contains("| checked | your AI tool's word | not verified |"),
        "{page}"
    );
    assert!(!page.contains("your word, not a check"), "{page}");
    assert!(
        page.contains(&format!("| {v1} | **2** | 0 | 1 | 0 | 1 | 1 | 0 |")),
        "{page}"
    );
    let v2 = chapters[1].title();
    assert!(
        page.contains(&format!("| {v2} | **1** | 0 | 0 | 1 | 0 | 1 | 0 |")),
        "{page}"
    );
    assert!(
        page.contains(&format!("### {v1} — **2 apply**, 1 do not")),
        "{page}"
    );
    // V16 has a row in the table and no list: nothing in it applies.
    assert!(
        page.contains(&format!("| {} |", chapters[2].title())),
        "{page}"
    );
    assert!(
        !page.contains(&format!("### {}", chapters[2].title())),
        "{page}"
    );
    // Every requirement that applies has its words in the appendix, and the chapter lists do not.
    // (The tests worth writing still show a level 1 requirement's words beside it, on purpose.)
    let appendix = &page[page
        .find("## Appendix: what each requirement asks for")
        .expect("the appendix")..];
    let lists = &page[page.find("## Requirements that apply").unwrap()..];
    let lists = &lists[..lists[3..].find("\n## ").map_or(lists.len(), |i| i + 3)];
    for line in &report.requirements {
        let words: String = line.description.chars().take(30).collect();
        assert!(
            appendix.contains(&format!("| {} | {words}", line.id)),
            "{appendix}"
        );
        assert!(
            !lists.contains(&words),
            "{}'s words are in the chapter lists",
            line.id
        );
    }
}

#[test]
fn a_finding_about_an_excluded_requirement_is_shown_rather_than_dropped() {
    // A check found something and named a requirement the engine excluded. Dropping the line hides
    // a possibly-wrong exclusion behind a clean count.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec![],
        not_applicable: vec![NotApplicable {
            id: "V1.2.1".into(),
            reason: "claimed no sign-in".into(),
            condition: Condition::Auth,
            source: Source::Claim,
        }],
        not_assessed: vec![NotAssessed {
            id: "V1.3.1".into(),
            blocked_on: vec![Condition::Auth],
        }],
        out_of_level: vec![],
    };
    let report = build(inputs(
        &f,
        &buckets,
        vec![finding("ast.sql", &["V1.2.1", "V1.3.1"])],
        &[],
    ));
    assert_eq!(report.out_of_scope.len(), 2, "{:?}", report.out_of_scope);
    assert!(
        report.out_of_scope[0].landed_in.contains("excluded"),
        "{:?}",
        report.out_of_scope[0]
    );
    let markdown = sv_report::markdown::compliance(&report);
    assert!(
        markdown.contains("not being assessed against"),
        "{markdown}"
    );
}

#[test]
fn every_requirement_a_check_cites_is_a_requirement_that_exists() {
    // The guard that found the fault this test was written after. Five checkers cited `AC-05`,
    // `AC-08`, `AC-09`, `AC-10` and `AC-13`: Appendix C *family* ids, written with a hyphen and a
    // leading zero instead of a dot, so they matched no requirement at all. A citation that
    // resolves to nothing is invisible — the report simply has one fewer line — and had the
    // spelling been right it would have been worse, because `config.secrets-file-committed`
    // passing would have marked an AI-explainability family as looked-at on the strength of a
    // .gitignore.
    let f = frameworks();
    let known: BTreeSet<&str> = f.requirements.keys().map(String::as_str).collect();

    let mut cited: BTreeSet<String> = BTreeSet::new();
    let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Both, and the second one is not obvious: the rules that read code and the credential formats
    // live in `data/*.json`, outside `crates/`. The first version of this test walked `crates/`
    // alone, collected fourteen ids, and passed — while every id in `ast-rules.json` and
    // `secret-rules.json` went unchecked. A guard that silently covers half of what it names is
    // worse than none, because the half it misses now looks guarded.
    collect_cited(&workspace.join("crates"), &mut cited);
    let mut from_data: BTreeSet<String> = BTreeSet::new();
    collect_cited(&workspace.join("data"), &mut from_data);
    // The credential formats cite only ids the Rust code cites too, since V11.1.1 left them (backlog 0305), so
    // the walk of `data/` is held to every id the formats cite, read on its own.
    let mut credential_formats: BTreeSet<String> = BTreeSet::new();
    let formats = std::fs::read_to_string(workspace.join("data/secret-rules.json")).unwrap();
    collect_json(
        &serde_json::from_str(&formats).unwrap(),
        &mut credential_formats,
    );
    assert!(
        !credential_formats.is_empty(),
        "the credential formats cite nothing"
    );
    assert!(
        credential_formats.is_subset(&from_data),
        "the collector never reached the credential formats, in JSON: {credential_formats:?} against {from_data:?}"
    );
    cited.extend(from_data);

    // The sanity check is that both sources were really reached, rather than a count that says
    // nothing about which files it came from.
    for (id, whose) in [
        ("V13.4.4", "the probes, in Rust"),
        ("V1.5.2", "the rules that read code, in JSON"),
    ] {
        assert!(
            cited.contains(id),
            "the collector never reached {whose}; it found {cited:?}"
        );
    }

    let unknown: Vec<&String> = cited
        .iter()
        .filter(|id| !known.contains(id.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "checks cite requirements that are in no loaded framework, so the citation does nothing: \
         {unknown:?}"
    );
}

/// Pulls every id out of the checkers' `requirement_ids` lists.
///
/// Only those lists, and not every id-shaped string in the files: the probes also name whole ASVS
/// chapters in prose, when saying which ones they *cannot* reach, and a chapter is not a
/// requirement. Reading those as citations would make this test fail on text that is already
/// correct — a guard that cries wolf is a guard that gets deleted.
fn collect_cited(dir: &std::path::Path, out: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            collect_cited(&path, out);
            continue;
        }
        let Some(extension) = path.extension() else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if extension == "json" {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            collect_json(&value, out);
        } else if extension == "rs" {
            // Only `requirement_ids: vec![…]` and `requirement_ids: &[…]`, and only up to the
            // closing bracket. Splitting on the name alone also matches it in prose — the field's
            // own doc comment, for one — and then runs to some unrelated `]` far below, dragging
            // in every string literal in between. The first version of this did exactly that and
            // reported ninety "bad citations", none of which were citations.
            for tail in text.split("requirement_ids").skip(1) {
                let Some(open) = tail.find('[') else { continue };
                let between = &tail[..open];
                if !between
                    .trim_start_matches(':')
                    .trim()
                    .trim_end_matches('&')
                    .trim_end_matches("vec!")
                    .trim()
                    .is_empty()
                {
                    continue;
                }
                let Some(end) = tail[open..].find(']') else {
                    continue;
                };
                for quoted in tail[open..open + end].split('"').skip(1).step_by(2) {
                    out.insert(quoted.to_owned());
                }
            }
        }
    }
}

fn collect_json(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "requirementIds" {
                    if let Some(ids) = child.as_array() {
                        out.extend(ids.iter().filter_map(|v| v.as_str()).map(str::to_owned));
                    }
                } else {
                    collect_json(child, out);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect_json(v, out)),
        _ => {}
    }
}

#[test]
fn the_rendered_pages_tell_the_same_story_as_the_model() {
    // A second witness for the rules above, of a different shape: what a reader actually sees,
    // rather than what the struct holds. A renderer that quietly omits the contested requirement,
    // or puts the gaps below the findings, is wrong in exactly the way that matters and none of
    // the model-level tests would notice.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into(), "V13.3.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        // The same requirement something else found a problem in.
        "config.contested",
        &["V1.2.1"],
        "the files this check reads".to_owned(),
    )];
    let mut i = inputs(&f, &buckets, vec![finding("ast.sql", &["V1.2.1"])], &passed);
    i.gaps = vec![Gap {
        what: "the running app".into(),
        why: "no container backend".into(),
        reason: sv_report::GapReason::NotInstalled,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    }];
    let report = build(i);

    let html = sv_report::html::page(&report);
    let compliance = sv_report::markdown::compliance(&report);

    for rendered in [&html, &compliance] {
        // Every applicable requirement appears, including the two nothing looked at.
        for id in ["V1.2.1", "V1.3.1", "V13.3.1"] {
            assert!(rendered.contains(id), "{id} is missing from the page");
        }
        // The contested one is shown as needing attention, not as checked. Anchored on the table
        // row rather than on the first mention anywhere: the id appears in prose above the table
        // too, and a window measured from the first match reads whatever happens to follow it.
        let marker = if rendered.starts_with("# ") {
            "| V1.2.1 |"
        } else {
            "<code>V1.2.1</code>"
        };
        let at = rendered
            .find(marker)
            .unwrap_or_else(|| panic!("no table row for V1.2.1 in:\n{rendered}"));
        let row = &rendered[at..(at + 200).min(rendered.len())];
        assert!(
            row.contains("needs attention"),
            "the contested requirement reads as checked: {row}"
        );
        // And what was not examined comes before the tables of what was.
        let gaps_at = rendered
            .find("What was not examined")
            .expect("the gaps section");
        let table_at = rendered
            .find("Requirements that apply")
            .expect("the requirements table");
        assert!(gaps_at < table_at, "the gaps must come first");
    }
}

#[test]
fn a_satisfied_check_outside_the_tables_is_shown_rather_than_vanishing() {
    // Found by running it: the probes verified three requirements that are above the app's target
    // level, the count said "0 checked", and a reader would have concluded the probes never ran.
    // A vanishing positive claim is safer than a vanishing finding and still says something untrue.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        out_of_level: vec!["V13.4.4".into()],
        not_assessed: vec![NotAssessed {
            id: "V16.5.1".into(),
            blocked_on: vec![Condition::Auth],
        }],
        ..Default::default()
    };
    let verified = vec![
        Verified::new(
            "probe.trace-enabled",
            &["V13.4.4"],
            "a TRACE request".to_owned(),
        ),
        Verified::new("config.security-contact", &[], "SECURITY.md".to_owned()),
    ];
    let report = build(inputs(&f, &buckets, vec![], &verified));

    assert_eq!(report.counts.checked, 0, "neither is in scope");
    assert_eq!(
        report.satisfied_elsewhere.len(),
        2,
        "{:?}",
        report.satisfied_elsewhere
    );

    let trace = &report.satisfied_elsewhere[0];
    assert!(
        trace.why.contains("above this app's target level"),
        "{}",
        trace.why
    );
    let contact = &report.satisfied_elsewhere[1];
    assert!(contact.why.contains("no requirement"), "{}", contact.why);

    for rendered in [
        sv_report::markdown::compliance(&report),
        sv_report::html::page(&report),
    ] {
        assert!(
            rendered.contains("probe.trace-enabled"),
            "a check that ran must appear somewhere:\n{rendered}"
        );
    }
}

#[test]
fn a_check_whose_requirements_landed_in_different_places_says_so_for_each() {
    // Second witness, of a different shape: one check, three requirements, three fates. Reporting
    // the first one's fate as though it were all of theirs is a small untruth a reader cannot catch.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec![],
        out_of_level: vec!["V13.4.4".into()],
        not_assessed: vec![NotAssessed {
            id: "V16.5.1".into(),
            blocked_on: vec![Condition::Auth],
        }],
        not_applicable: vec![NotApplicable {
            id: "V13.4.2".into(),
            reason: "claimed no sign-in".into(),
            condition: Condition::Auth,
            source: Source::Claim,
        }],
    };
    let verified = vec![Verified::new(
        "probe.several",
        &["V13.4.4", "V16.5.1", "V13.4.2"],
        "one request".to_owned(),
    )];
    let report = build(inputs(&f, &buckets, vec![], &verified));
    let why = &report.satisfied_elsewhere[0].why;
    assert!(why.contains("above this app's target level"), "{why}");
    assert!(why.contains("not assessed"), "{why}");
    assert!(why.contains("excluded"), "{why}");
}

#[test]
fn a_report_from_a_run_says_it_was_a_run() {
    // A report whose evidence came from a running app is a different kind of document from one that
    // only read files, and the reader should not have to work that out from which sections happen
    // to be populated.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.run_note = Some("This app was started with busybox:1.36 and asked 4 questions.".to_owned());
    let report = build(i);
    for rendered in [
        sv_report::markdown::compliance(&report),
        sv_report::html::page(&report),
    ] {
        let at = rendered
            .find("asked 4 questions")
            .expect("the run note must appear");
        let table_at = rendered
            .find("Requirements that apply")
            .unwrap_or(rendered.len());
        assert!(at < table_at, "the run note belongs near the top");
    }
}

#[test]
fn a_clean_check_about_a_design_review_requirement_supports_it_and_does_not_check_it() {
    // SBD-AC-05 asks for a secret manager, automatic rotation and no secrets in the code. A clean
    // credential scan speaks to the last of those only. Filed as "checked" it would claim the other
    // two, which is how V13.3.1 (use a key vault) was reported as checked by a scan of source files.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["SBD-AC-05".into(), "V1.2.4".into()],
        ..Default::default()
    };
    let passed = vec![
        Verified::new("secrets.scan", &["SBD-AC-05"], "12 files".into()),
        Verified::new(
            "ast.sql-built-by-hand",
            &["V1.2.4"],
            "3 python files".into(),
        ),
    ];
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.manual_only = BTreeSet::from(["SBD-AC-05".to_owned()]);
    let report = build(i);
    let line = |id: &str| report.requirements.iter().find(|l| l.id == id).unwrap();

    let sbd = line("SBD-AC-05");
    assert_eq!(sbd.status, Status::NotVerified);
    assert!(sbd.checked_by.is_empty(), "{:?}", sbd.checked_by);
    assert_eq!(sbd.supported_by.len(), 1);
    assert_eq!(sbd.supported_by[0].check_id, "secrets.scan");

    // A requirement a check can settle is still settled by one.
    assert_eq!(line("V1.2.4").status, Status::Checked);
    assert_eq!(
        report.counts.checked, 1,
        "only the settled one counts as checked"
    );

    // And both renderings say whose answer it still needs, and what was looked at.
    for (what, text) in [
        ("markdown", sv_report::markdown::compliance(&report)),
        ("html", sv_report::html::page(&report)),
    ] {
        assert!(
            text.contains("a person has to answer it; supporting: 12 files (secrets.scan)"),
            "{what} does not show the supporting evidence"
        );
    }
}

#[test]
fn a_finding_against_a_design_review_requirement_still_needs_attention() {
    // The other direction. A committed credential is a plain failure of "no secrets in code/logs",
    // and being design review does not soften that.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["SBD-AC-05".into()],
        ..Default::default()
    };
    let mut i = inputs(
        &f,
        &buckets,
        vec![finding("secrets.stripe-key", &["V13.3.1", "SBD-AC-05"])],
        &[],
    );
    i.manual_only = BTreeSet::from(["SBD-AC-05".to_owned()]);
    let report = build(i);
    assert_eq!(report.requirements[0].status, Status::NeedsAttention);
}

/// The whole chain the CLI runs, on real data: the OWASP files, the v2 applicability rules, the
/// credential scan over a real folder, and the report built from what those produce.
fn report_for_folder(files: &[(&str, &str)]) -> sv_report::Report {
    use sv_frameworks::applicability::{ApplicabilityConfig, ConditionContext, bucket};
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-report-chain-{}-{}",
        std::process::id(),
        files[0].0.replace('.', "-")
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    let agnostic = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rules =
        sv_check::secrets::SecretRules::load(&agnostic.join("data/secret-rules.json")).unwrap();
    let scan = sv_check::secrets::scan_dir(&rules, &dir);
    std::fs::remove_dir_all(&dir).ok();

    let f = frameworks();
    let config = ApplicabilityConfig::load_v2(
        &data().join("knowledge"),
        &agnostic.join("data/applicability-v2.json"),
    )
    .unwrap();
    let buckets = bucket(&f, &config, &ConditionContext::default(), 3);
    let manual_only = buckets.manual_only(&config);
    build(Inputs {
        set_aside: Vec::new(),
        test_information: Vec::new(),
        reviews_not_counted: Vec::new(),
        app_name: "Chain",
        on_the_internet: false,
        ai_tool: Default::default(),
        look_away: Default::default(),
        target_level: 3,
        generated: None,
        made_by: Default::default(),
        run_note: None,
        run_steps: Vec::new(),
        test_output: None,
        run_status: None,
        coding_rules_cited: Default::default(),
        frameworks: &f,
        buckets: &buckets,
        claims: &[],
        findings: scan.findings.clone(),
        verified: &scan.verified,
        gaps: vec![],
        manual_only,
        named_in_tests: Default::default(),
        not_for_tests: Default::default(),
        human: None,
        threats: None,
    })
}

#[test]
fn end_to_end_a_clean_scan_supports_the_secrets_controls_and_checks_none_of_them() {
    let report = report_for_folder(&[("app.py", "import os\nKEY = os.environ['STRIPE_KEY']\n")]);
    // V11.1.1 asks for a documented key-management policy, which no file scan can speak to, so the scan does not
    // cite it, even in support (backlog 0305).
    let policy = report
        .requirements
        .iter()
        .find(|l| l.id == "V11.1.1")
        .expect("V11.1.1 should apply");
    assert!(
        !policy
            .supported_by
            .iter()
            .any(|c| c.check_id == "secrets.scan"),
        "{:?}",
        policy.supported_by
    );
    for id in ["SBD-AC-05", "V13.3.1"] {
        let line = report
            .requirements
            .iter()
            .find(|l| l.id == id)
            .unwrap_or_else(|| panic!("{id} should apply"));
        assert_eq!(line.status, Status::NotVerified, "{id}");
        assert!(
            line.supported_by
                .iter()
                .any(|c| c.check_id == "secrets.scan"),
            "{id}: {:?}",
            line.supported_by
        );
    }
}

#[test]
fn text_from_the_app_cannot_put_a_link_an_image_or_html_into_the_markdown_reports() {
    // R13 of the deep review. A file named to carry a link out of its code span, holding a
    // password the scan finds, and an app name that is a link and an image.
    // Windows refuses a `:` in a file name, so there the link points at a page rather than a
    // scheme; it is a link out of the span either way (backlog 0120).
    let name = if cfg!(windows) {
        "x`[click](evil.example)`.py"
    } else {
        "x`[click](javascript:alert)`.py"
    };
    let mut report = report_for_folder(&[(name, "DB_PASSWORD = 'q8#Vz!pL2@xR9$mK4&tW'\n")]);
    assert!(
        report.findings.iter().any(|f| f.location.file == name),
        "the setup: a finding names the file"
    );
    report.app_name = "[Open](https://evil.example) <img src=https://evil.example/t.png>".into();
    for (which, md) in [
        ("security.md", sv_report::markdown::security(&report)),
        ("compliance.md", sv_report::markdown::compliance(&report)),
    ] {
        assert!(!md.contains("<img"), "{which}: raw HTML from the app");
        assert!(
            !md.contains("[Open](https"),
            "{which}: a live link from the app's name"
        );
        assert!(
            md.contains("\\[Open\\]"),
            "{which}: the name is shown, escaped"
        );
    }
    // The file name is code, whole, in a span its own backticks cannot close.
    let security = sv_report::markdown::security(&report);
    assert!(security.contains(&format!("``{name}``")), "{security}");
}

#[test]
fn end_to_end_a_committed_secret_is_against_no_secrets_in_code() {
    // Both routes: a key in a known shape, and a value assigned to a name that says password. The
    // key is put together at run time, as the credential scanner's own tests do: a literal that looks
    // like a real key is one GitHub's push protection blocks, and it blocked this test once.
    let stripe = format!(
        "stripe.api_key = '{}'\n",
        ["sk", "live", "4eC39HqLyjWDarjtT1zdp7dc"].join("_")
    );
    for (name, contents) in [
        ("billing.py", stripe.as_str()),
        ("db.py", "DB_PASSWORD = 'q8#Vz!pL2@xR9$mK4&tW'\n"),
    ] {
        let report = report_for_folder(&[(name, contents)]);
        let line = report
            .requirements
            .iter()
            .find(|l| l.id == "SBD-AC-05")
            .unwrap();
        assert_eq!(
            line.status,
            Status::NeedsAttention,
            "{name}: {:?}",
            line.findings
        );
    }
}

fn frameworks_with_crosswalk() -> Frameworks {
    let mut f = frameworks();
    f.apply_crosswalk(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/sbd-asvs-crosswalk.json"),
    )
    .expect("the crosswalk applies");
    f
}

#[test]
fn a_checklist_control_above_the_target_says_where_its_level_came_from() {
    // "Above the ASVS level this app targets" was said of checklist controls whose level ASVS never
    // gave. Each is now listed with its basis, in the table and wherever a check lands on one.
    let f = frameworks_with_crosswalk();
    let buckets = Buckets {
        out_of_level: vec!["SBD-DM-01".into(), "V13.3.1".into()],
        ..Default::default()
    };
    let report = build(inputs(
        &f,
        &buckets,
        vec![finding("some.rule", &["SBD-DM-01"])],
        &[],
    ));
    assert_eq!(
        report.checklist_above_level.len(),
        1,
        "ASVS's own are not listed"
    );
    assert_eq!(report.checklist_above_level[0].id, "SBD-DM-01");
    assert_eq!(report.checklist_above_level[0].basis, "level 2, as V14.1.1");
    let landed = &report.out_of_scope[0].landed_in;
    assert!(
        landed.starts_with("above this app's target level") && landed.contains("as V14.1.1"),
        "{landed}"
    );
    for (what, text) in [
        ("markdown", sv_report::markdown::compliance(&report)),
        ("html", sv_report::html::page(&report)),
    ] {
        assert!(!text.contains("Above ASVS level"), "{what} still says it");
        assert!(
            text.contains("level 2, as V14.1.1"),
            "{what} does not show the basis"
        );
    }
}

#[test]
fn evidence_about_an_asvs_counterpart_supports_the_control_and_checks_nothing() {
    // A satisfied check about V16.5.2 (operate securely when a dependency fails) is evidence about
    // part of what SBD-RR-02 asks; it is shown beside it, and the control stays not verified.
    let f = frameworks_with_crosswalk();
    let buckets = Buckets {
        applicable: vec!["SBD-RR-02".into(), "V16.5.2".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "probe.dependency-down",
        &["V16.5.2"],
        "one probe".into(),
    )];
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.manual_only = BTreeSet::from(["SBD-RR-02".to_owned()]);
    let report = build(i);
    let line = |id: &str| report.requirements.iter().find(|l| l.id == id).unwrap();
    assert_eq!(
        line("V16.5.2").status,
        Status::Checked,
        "the counterpart itself is checked"
    );
    let control = line("SBD-RR-02");
    assert_eq!(control.status, Status::NotVerified);
    assert!(control.checked_by.is_empty());
    assert_eq!(control.supported_by.len(), 1);
    assert!(
        control.supported_by[0]
            .scope
            .ends_with("as evidence about V16.5.2"),
        "{}",
        control.supported_by[0].scope
    );
}

#[test]
fn a_satisfied_check_on_a_checklist_control_above_the_target_names_the_basis_too() {
    // Second witness for the basis, through the other place a requirement's fate is reported: a
    // satisfied check whose requirement is not in the tables.
    let f = frameworks_with_crosswalk();
    let buckets = Buckets {
        out_of_level: vec!["SBD-DM-01".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new("some.check", &["SBD-DM-01"], "x".into())];
    let report = build(inputs(&f, &buckets, vec![], &passed));
    let why = &report.satisfied_elsewhere[0].why;
    assert!(why.contains("as V14.1.1"), "{why}");
}

#[test]
fn counterpart_evidence_supports_a_control_even_when_nothing_marked_it_manual() {
    // Second witness for the crosswalk's evidence, by the other route: the control is not in the
    // manual-only set handed in, and evidence about its counterpart still only supports it.
    let f = frameworks_with_crosswalk();
    let buckets = Buckets {
        applicable: vec!["SBD-AC-01".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new("probe.tls", &["V12.3.1"], "one probe".into())];
    let report = build(inputs(&f, &buckets, vec![], &passed));
    let line = &report.requirements[0];
    assert_eq!(line.status, Status::NotVerified);
    assert_eq!(line.supported_by.len(), 1, "{:?}", line.supported_by);
}

#[test]
fn tests_to_write_are_what_nothing_answered_and_no_test_names_lowest_level_first() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: [
            "V1.3.10", "V1.3.7", "V1.2.2", "V1.3.2", "V1.2.1", "V1.2.4", "V11.1.1", "V2.1.1",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect(),
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "ast.sql-built-by-hand",
        &["V1.2.4"],
        "the code".to_owned(),
    )];
    let mut i = inputs(&f, &buckets, vec![finding("x", &["V1.2.1"])], &passed);
    i.manual_only = BTreeSet::from(["V11.1.1".to_owned()]);
    i.named_in_tests = BTreeSet::from(["V2.1.1".to_owned()]);
    let report = build(i);
    let ids: Vec<(&str, u8)> = report
        .tests_to_write
        .iter()
        .map(|t| (t.id.as_str(), t.level))
        .collect();
    // Found (V1.2.1), checked (V1.2.4), a person's to answer (V11.1.1), and named in a test that
    // did not run (V2.1.1) are all left out; the rest by level, then in the order a reader counts.
    assert_eq!(
        ids,
        [("V1.2.2", 1), ("V1.3.2", 1), ("V1.3.7", 2), ("V1.3.10", 2)]
    );
    assert_eq!(report.named_not_credited, ["V2.1.1"]);
}

#[test]
fn the_tests_to_write_are_in_the_written_report() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.2".into(), "V2.1.1".into()],
        ..Default::default()
    };
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.named_in_tests = BTreeSet::from(["V2.1.1".to_owned()]);
    let report = build(i);
    let md = sv_report::markdown::compliance(&report);
    assert!(md.contains("## Tests worth writing first"), "{md}");
    // V1.2.2 is level 1, so it is one of the ones a person is handed.
    assert!(md.contains("| V1.2.2 |"), "{md}");
    assert!(md.contains("still without evidence") && md.contains("V2.1.1"));
    let html = sv_report::html::page(&report);
    assert!(html.contains("<h2>Tests worth writing first</h2>"));
}

#[test]
fn what_a_test_cannot_show_is_counted_and_not_listed() {
    // A test of the application cannot show a policy was written or a process followed. Listing
    // those as tests to write would send somebody to write tests that prove nothing.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.2".into(), "V2.1.1".into(), "V11.1.1".into()],
        ..Default::default()
    };
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.not_for_tests = BTreeSet::from(["V2.1.1".to_owned()]);
    i.manual_only = BTreeSet::from(["V11.1.1".to_owned()]);
    let report = build(i);
    let ids: Vec<&str> = report
        .tests_to_write
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(ids, ["V1.2.2"]);
    assert_eq!(report.not_for_tests, 2);
    let md = sv_report::markdown::compliance(&report);
    assert!(
        md.contains("2 more have no evidence and are not listed"),
        "{md}"
    );
}

/// The security notes tier: the owner's written answer, and everything it must not become.
mod documented {
    use super::*;
    use sv_report::Report;

    fn answered(id: &str) -> Verified {
        Verified::new(
            "notes.documented",
            &[id],
            format!("security-notes.md, under \"{id} — a question\""),
        )
    }

    fn report_with(
        documented: &[Verified],
        verified: &[Verified],
        findings: Vec<Finding>,
    ) -> Report {
        let f = Frameworks::load(&data().join("frameworks")).unwrap();
        let buckets = Buckets {
            applicable: vec!["V6.1.1".into(), "V8.1.1".into()],
            ..Default::default()
        };
        let all = tiered(&[(documented, Tier::Documented)], verified);
        build(inputs(&f, &buckets, findings, &all))
    }

    fn status_of(report: &Report, id: &str) -> Status {
        report
            .requirements
            .iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("{id} is missing from the report"))
            .status
    }

    #[test]
    fn an_answer_in_the_notes_is_its_own_tier_and_not_checked() {
        let report = report_with(&[answered("V6.1.1")], &[], vec![]);
        assert_eq!(status_of(&report, "V6.1.1"), Status::Documented);
        assert_eq!(status_of(&report, "V8.1.1"), Status::NotVerified);
        assert_eq!(report.counts.documented, 1);
        assert_eq!(
            report.counts.checked, 0,
            "a written answer is never counted as a check that ran"
        );
    }

    #[test]
    fn the_report_says_where_the_answer_is() {
        // "Documented" with nowhere to look is a line a reader has to take on trust.
        let report = report_with(&[answered("V6.1.1")], &[], vec![]);
        let line = report
            .requirements
            .iter()
            .find(|r| r.id == "V6.1.1")
            .unwrap();
        assert!(
            line.documented_by
                .iter()
                .any(|d| d.scope.contains("security-notes.md")),
            "got {:?}",
            line.documented_by
        );
        let markdown = sv_report::markdown::compliance(&report);
        assert!(markdown.contains("security-notes.md"), "{markdown}");
        let html = sv_report::html::page(&report);
        assert!(html.contains("security-notes.md"), "{html}");
    }

    #[test]
    fn a_finding_beats_an_answer_in_the_notes() {
        // The owner writing "we rate limit sign-in" must never bury a check that found otherwise.
        let report = report_with(
            &[answered("V6.1.1")],
            &[],
            vec![finding("some.rule", &["V6.1.1"])],
        );
        assert_eq!(status_of(&report, "V6.1.1"), Status::NeedsAttention);
    }

    #[test]
    fn a_check_that_ran_beats_an_answer_in_the_notes() {
        let report = report_with(
            &[answered("V6.1.1")],
            &[Verified::new("some.check", &["V6.1.1"], "8 files".into())],
            vec![],
        );
        assert_eq!(
            status_of(&report, "V6.1.1"),
            Status::Checked,
            "evidence read from the app outranks the owner's word about it"
        );
    }

    #[test]
    fn a_documented_requirement_is_not_listed_as_a_test_to_write() {
        let report = report_with(&[answered("V6.1.1")], &[], vec![]);
        assert!(
            !report.tests_to_write.iter().any(|t| t.id == "V6.1.1"),
            "got {:?}",
            report.tests_to_write
        );
    }

    #[test]
    fn the_row_calls_it_documented_and_never_a_pass() {
        // Both reports carry a line saying nothing here is a pass, so the whole-document search
        // that first stood here matched its own disclaimer. The claim worth making is narrower:
        // the requirement's own row says documented, and says it in those words.
        let report = report_with(&[answered("V6.1.1")], &[], vec![]);
        let markdown = sv_report::markdown::compliance(&report);
        let row = markdown
            .lines()
            .find(|l| l.starts_with("| `V6.1.1`") || l.starts_with("| V6.1.1"))
            .unwrap_or_else(|| panic!("no row for V6.1.1 in:\n{markdown}"));
        // The status cell alone. The requirement's own wording is in the same row and says
        // "password", which is what a whole-row search for "pass" finds.
        let status = row.split('|').nth(2).unwrap_or_default();
        assert!(status.contains("documented by the owner"), "got {row}");
        assert!(
            !status.to_lowercase().contains("pass") && !status.contains("checked"),
            "got {status}"
        );
    }
}

/// The attested tier: the weakest claim in the report, and what keeps it weak.
mod attested {
    use super::*;
    use sv_report::Report;

    fn said_yes(id: &str) -> Verified {
        Verified::new(
            "design.attested",
            &[id],
            "stackvet.toml: you answered yes. This is your word about the app, not a check of it."
                .to_owned(),
        )
    }

    fn report_with(
        attested: &[Verified],
        documented: &[Verified],
        verified: &[Verified],
    ) -> Report {
        let f = Frameworks::load(&data().join("frameworks")).unwrap();
        let buckets = Buckets {
            applicable: vec!["V8.3.1".into(), "V2.2.2".into()],
            ..Default::default()
        };
        let all = tiered(
            &[(attested, Tier::Attested), (documented, Tier::Documented)],
            verified,
        );
        build(inputs(&f, &buckets, vec![], &all))
    }

    fn status_of(report: &Report, id: &str) -> Status {
        report
            .requirements
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .status
    }

    #[test]
    fn an_answer_of_yes_is_the_weakest_tier_and_not_documented_or_checked() {
        let report = report_with(&[said_yes("V8.3.1")], &[], &[]);
        assert_eq!(status_of(&report, "V8.3.1"), Status::Attested);
        assert_eq!(report.counts.attested, 1);
        assert_eq!(report.counts.documented, 0);
        assert_eq!(report.counts.checked, 0);
    }

    #[test]
    fn an_attested_requirement_is_still_a_test_to_write() {
        // The honest half of the tier. An attestation is the owner's word that a control exists,
        // and a test naming the requirement is how that word would be made good. If an attestation
        // took the requirement off this list, "attested" would have quietly become "checked"
        // without anyone deciding to make it so.
        let report = report_with(&[said_yes("V8.3.1")], &[], &[]);
        assert!(
            report.tests_to_write.iter().any(|t| t.id == "V8.3.1"),
            "an attested requirement still wants a test: {:?}",
            report.tests_to_write
        );
        // And a checked one does not, which is what makes the line above mean something.
        let checked = report_with(
            &[],
            &[],
            &[Verified::new("some.check", &["V8.3.1"], "8 files".into())],
        );
        assert!(!checked.tests_to_write.iter().any(|t| t.id == "V8.3.1"));
    }

    #[test]
    fn a_document_outranks_an_attestation_and_a_check_outranks_both() {
        let documented = report_with(&[said_yes("V8.3.1")], &[said_yes("V8.3.1")], &[]);
        assert_eq!(status_of(&documented, "V8.3.1"), Status::Documented);
        let checked = report_with(
            &[said_yes("V8.3.1")],
            &[said_yes("V8.3.1")],
            &[Verified::new("some.check", &["V8.3.1"], "8 files".into())],
        );
        assert_eq!(status_of(&checked, "V8.3.1"), Status::Checked);
    }

    #[test]
    fn the_row_says_it_is_the_owners_word_rather_than_a_check() {
        let report = report_with(&[said_yes("V8.3.1")], &[], &[]);
        let markdown = sv_report::markdown::compliance(&report);
        let row = markdown
            .lines()
            .find(|l| l.starts_with("| V8.3.1"))
            .unwrap_or_else(|| panic!("no row for V8.3.1 in:\n{markdown}"));
        let status = row.split('|').nth(2).unwrap_or_default();
        assert!(status.contains("attested by the owner"), "got {row}");
        assert!(
            status.contains("your word") && !status.contains("checked"),
            "a reader must not take this for a check: {status}"
        );
        assert!(sv_report::html::page(&report).contains("attested by the owner"));
    }

    fn tool_said_yes(id: &str) -> Verified {
        Verified::new(
            "design.stated-by-ai",
            &[id],
            "stackvet.toml: your AI coding tool answered yes. This is the word of the tool that \
             wrote the code, not a check of it."
                .to_owned(),
        )
    }

    fn report_with_stated(stated: &[Verified], attested: &[Verified]) -> Report {
        let f = Frameworks::load(&data().join("frameworks")).unwrap();
        let buckets = Buckets {
            applicable: vec!["V8.3.1".into(), "V2.2.2".into()],
            ..Default::default()
        };
        let all = tiered(&[(stated, Tier::Stated), (attested, Tier::Attested)], &[]);
        build(inputs(&f, &buckets, vec![], &all))
    }

    #[test]
    fn the_chapter_table_keeps_the_owners_word_and_the_tools_word_apart_from_checked() {
        // The Flask example has neither, so the end-to-end test never sees these two columns. Each
        // is its own column and neither is ever counted as checked: the owner's yes and the AI
        // tool's yes are words, not checks, and at different ranks.
        let report = report_with_stated(&[tool_said_yes("V8.3.1")], &[said_yes("V2.2.2")]);
        assert_eq!(status_of(&report, "V8.3.1"), Status::Stated);
        assert_eq!(status_of(&report, "V2.2.2"), Status::Attested);
        let chapters = sv_report::chapters::by_chapter(&report);
        let v8 = chapters
            .iter()
            .find(|c| c.key == "V8")
            .expect("a V8 chapter");
        let v2 = chapters
            .iter()
            .find(|c| c.key == "V2")
            .expect("a V2 chapter");
        assert_eq!((v8.tool_word, v8.your_word, v8.checked), (1, 0, 0));
        assert_eq!((v2.your_word, v2.tool_word, v2.checked), (1, 0, 0));
        let page = sv_report::markdown::compliance(&report);
        assert!(page.contains("| your word, not a check |"), "{page}");
        assert!(page.contains("| your AI tool's word |"), "{page}");
        // With neither, neither column is drawn: a column of zeros is noise.
        let plain = sv_report::markdown::compliance(&report_with_stated(&[], &[]));
        assert!(plain.contains("| chapter | apply |"), "the table is drawn");
        assert!(!plain.contains("your word, not a check"), "{plain}");
        assert!(!plain.contains("your AI tool's word"), "{plain}");
    }

    #[test]
    fn the_ai_tools_yes_is_its_own_tier_below_the_owners() {
        let report = report_with_stated(&[tool_said_yes("V8.3.1")], &[]);
        assert_eq!(status_of(&report, "V8.3.1"), Status::Stated);
        assert_eq!(report.counts.stated, 1);
        assert_eq!(
            report.counts.attested, 0,
            "the tool's word is not the owner's"
        );
        assert!(Status::Stated < Status::Attested && Status::NotVerified < Status::Stated);
        // Both answering: the owner's word is the stronger one and is what the row shows.
        let both = report_with_stated(&[tool_said_yes("V8.3.1")], &[said_yes("V8.3.1")]);
        assert_eq!(status_of(&both, "V8.3.1"), Status::Attested);
    }

    #[test]
    fn a_requirement_the_ai_tool_answered_is_still_a_test_to_write() {
        let report = report_with_stated(&[tool_said_yes("V8.3.1")], &[]);
        assert!(
            report.tests_to_write.iter().any(|t| t.id == "V8.3.1"),
            "{:?}",
            report.tests_to_write
        );
    }

    fn checked_by_hand(id: &str) -> Verified {
        Verified::new(
            "hand.checked",
            &[id],
            "stackvet.toml: checked by hand by you on 2026-09-26: \"The padlock shows a trusted \
             certificate.\" Nothing here repeated it."
                .to_owned(),
        )
    }

    fn report_by_hand(
        by_hand: &[Verified],
        attested: &[Verified],
        documented: &[Verified],
        verified: &[Verified],
    ) -> Report {
        let f = Frameworks::load(&data().join("frameworks")).unwrap();
        let buckets = Buckets {
            applicable: vec!["V8.3.1".into(), "V2.2.2".into()],
            ..Default::default()
        };
        let all = tiered(
            &[
                (by_hand, Tier::ByHand),
                (attested, Tier::Attested),
                (documented, Tier::Documented),
            ],
            verified,
        );
        build(inputs(&f, &buckets, vec![], &all))
    }

    #[test]
    fn a_check_by_hand_ranks_just_above_the_owners_answer_and_below_a_document() {
        let hand = [checked_by_hand("V8.3.1")];
        let report = report_by_hand(&hand, &[said_yes("V8.3.1")], &[], &[]);
        assert_eq!(status_of(&report, "V8.3.1"), Status::ByHand);
        assert_eq!(report.counts.by_hand, 1);
        assert_eq!(
            report.counts.checked, 0,
            "never checked: nothing automated looked"
        );
        assert!(Status::Attested < Status::ByHand && Status::ByHand < Status::Documented);
        let documented = report_by_hand(&hand, &[], &[said_yes("V8.3.1")], &[]);
        assert_eq!(status_of(&documented, "V8.3.1"), Status::Documented);
        // An automated check, or a finding, always wins over what somebody saw.
        let checked = report_by_hand(
            &hand,
            &[],
            &[],
            &[Verified::new("some.check", &["V8.3.1"], "8 files".into())],
        );
        assert_eq!(status_of(&checked, "V8.3.1"), Status::Checked);
    }

    #[test]
    fn a_check_by_hand_is_still_a_test_to_write_and_shows_what_was_seen() {
        let report = report_by_hand(&[checked_by_hand("V8.3.1")], &[], &[], &[]);
        assert!(report.tests_to_write.iter().any(|t| t.id == "V8.3.1"));
        let markdown = sv_report::markdown::compliance(&report);
        let row = markdown
            .lines()
            .find(|l| l.starts_with("| V8.3.1"))
            .unwrap_or_else(|| panic!("no row for V8.3.1 in:\n{markdown}"));
        assert!(
            row.contains("checked by hand by the owner") && row.contains("The padlock shows"),
            "{row}"
        );
        assert!(sv_report::html::page(&report).contains("checked by hand by the owner"));
    }

    #[test]
    fn the_row_says_it_is_the_ai_tools_word_rather_than_a_check() {
        let report = report_with_stated(&[tool_said_yes("V8.3.1")], &[]);
        let markdown = sv_report::markdown::compliance(&report);
        let row = markdown
            .lines()
            .find(|l| l.starts_with("| V8.3.1"))
            .unwrap_or_else(|| panic!("no row for V8.3.1 in:\n{markdown}"));
        let status = row.split('|').nth(2).unwrap_or_default();
        assert!(status.contains("stated by the AI coding tool"), "got {row}");
        assert!(
            status.contains("your AI coding tool's word")
                && !status.contains("attested by the owner"),
            "{status}"
        );
        let html = sv_report::html::page(&report);
        assert!(html.contains("stated by the AI coding tool"));
        assert!(
            !html.contains("attested by the owner"),
            "nothing here is the owner's word"
        );
    }
}

/// The two renderings of one report, held to the same shape.
mod same_story {
    use super::*;

    /// Section headings in the order each renderer emits them, folded and unfolded alike.
    ///
    /// One pass over the document, taking whichever marker comes next. The first version collected
    /// headings and `<summary>` labels into two separate lists and chained them, which loses the
    /// order *between* an open section and a folded one — so swapping an open section with a
    /// folded one changed nothing either list could see, and was caught by nothing.
    fn order(text: &str, pairs: &[(&str, &str)]) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = 0usize;
        loop {
            let next = pairs
                .iter()
                .filter_map(|(open, close)| text[at..].find(open).map(|i| (at + i, *open, *close)))
                .min_by_key(|(i, _, _)| *i);
            let Some((i, open, close)) = next else { break };
            let from = i + open.len();
            let Some(j) = text[from..].find(close) else {
                break;
            };
            out.push(
                text[from..from + j]
                    .replace("<strong>", "")
                    .replace("</strong>", "")
                    .split('\u{2014}')
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned(),
            );
            at = from + j;
        }
        out
    }

    /// A report rich enough that every optional section is emitted.
    ///
    /// The first version of this used a minimal report, so most sections appeared in neither
    /// renderer, the shared list was four headings long, and swapping two of the absent ones was
    /// caught by nothing. A guard over sections that happen to exist is a guard over nothing.
    fn full_report() -> sv_report::Report {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec![
                "V1.2.2".into(),
                "V2.1.1".into(),
                "V13.3.1".into(),
                "V6.2.1".into(),
            ],
            not_applicable: vec![sv_frameworks::applicability::NotApplicable {
                id: "V17.1.1".into(),
                reason: "no WebRTC".into(),
                condition: sv_frameworks::Condition::Webrtc,
                source: sv_frameworks::Source::Claim,
            }],
            not_assessed: vec![sv_frameworks::applicability::NotAssessed {
                id: "V5.1.1".into(),
                blocked_on: vec![sv_frameworks::Condition::Uploads],
            }],
            out_of_level: vec!["SBD-AC-01".into()],
        };
        // A finding naming a requirement outside the applicable set, so the out-of-scope section
        // exists; and a claim, so the "what the app says about itself" section does.
        let mut i = inputs(&f, &buckets, vec![finding("some.rule", &["V17.1.1"])], &[]);
        // So "What was not examined" is emitted too: it is one of the sections whose order matters
        // most, being the one that follows the things to fix (ADR-110).
        i.gaps = vec![sv_report::Gap {
            what: "the app while it was running".into(),
            why: "it was not started".into(),
            reason: sv_report::GapReason::NotAsked,
            requirements: Vec::new(),
            kind: None,
            paths: Vec::new(),
        }];
        i.claims = CLAIMS.get_or_init(|| {
            vec![sv_manifest::ResolvedClaim {
                shown_by_run: false,
                condition: sv_frameworks::Condition::Uploads,
                claimed: Some(false),
                found_in_code: Some(true),
                effective: Some(true),
                state: sv_manifest::ClaimState::Contradicted,
            }]
        });
        build(i)
    }

    static CLAIMS: std::sync::OnceLock<Vec<sv_manifest::ResolvedClaim>> =
        std::sync::OnceLock::new();

    fn both() -> (Vec<String>, Vec<String>) {
        let report = full_report();
        let md = sv_report::markdown::compliance(&report);
        let html = sv_report::html::page(&report);
        (
            order(&md, &[("\n## ", "\n"), ("<summary>", "</summary>")]),
            order(&html, &[("<h2>", "</h2>"), ("<summary>", "</summary>")]),
        )
    }

    #[test]
    fn the_two_reports_order_their_sections_the_same_way() {
        // They did not. "Requirements that do not apply" came before "Requirements nobody has
        // placed" in the Markdown and last in the HTML, and nothing noticed, because every test
        // asked whether a section was present and none asked where. Two renderings of one report
        // disagreeing about what matters most is the kind of thing a reader half-notices and
        // stops trusting.
        let (md, html) = both();
        let shared: Vec<&String> = md.iter().filter(|h| html.contains(h)).collect();
        let html_shared: Vec<&String> = html.iter().filter(|h| md.contains(h)).collect();
        assert_eq!(
            shared, html_shared,
            "the Markdown and HTML reports list their shared sections in different orders"
        );
        // Enough of them to mean something. With four, swapping two sections the fixture never
        // emitted was caught by nothing.
        assert!(
            shared.len() >= 8,
            "too few shared sections for this to be a real check: {shared:?}"
        );
    }

    #[test]
    fn the_bulk_reference_sections_are_folded_away_in_both() {
        // These are hundreds of rows of reference. Left open they are most of the document, and
        // the reader scrolls past everything that mattered to get out of them.
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec!["V1.2.2".into()],
            not_applicable: vec![sv_frameworks::applicability::NotApplicable {
                id: "V17.1.1".into(),
                reason: "no WebRTC".into(),
                condition: sv_frameworks::Condition::Webrtc,
                source: sv_frameworks::Source::Claim,
            }],
            ..Default::default()
        };
        let report = build(inputs(&f, &buckets, vec![], &[]));
        for text in [
            sv_report::markdown::compliance(&report),
            sv_report::html::page(&report),
        ] {
            let at = text
                .find("Requirements that do not apply")
                .unwrap_or_else(|| panic!("the section is missing:\n{text}"));
            let before = &text[at.saturating_sub(200)..at];
            assert!(
                before.contains("<summary>"),
                "it must be foldable, not a plain heading: {before}"
            );
        }
    }
}

/// The checklist of what only a person can check.
mod only_you {
    use super::*;

    /// The questions the AI coding tool is given to ask the owner.
    fn interview_report(stated: &[Verified], attested: &[Verified]) -> sv_report::Report {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec![
                "V6.1.1".into(),
                "V12.2.2".into(),
                "V8.3.1".into(),
                "V2.2.2".into(),
            ],
            ..Default::default()
        };
        let (notes, design, human) = catalogs();
        let all = tiered(&[(stated, Tier::Stated), (attested, Tier::Attested)], &[]);
        let mut i = inputs(&f, &buckets, vec![], &all);
        i.human = Some((&notes, &design, &human));
        build(i)
    }

    fn by(check: &str, id: &str) -> Verified {
        Verified::new(check, &[id], "stackvet.toml".to_owned())
    }

    #[test]
    fn every_open_question_is_given_to_the_tool_and_none_the_owner_answered() {
        let report = interview_report(
            &[by("design.stated-by-ai", "V2.2.2")],
            &[by("design.attested", "V8.3.1")],
        );
        let asked: Vec<&str> = report
            .questions_for_you
            .iter()
            .map(|i| i.id.as_str())
            .collect();
        // All three routes, and a design question a test could also settle: the interview is wider
        // than the checklist, which leaves those out.
        assert!(asked.contains(&"V6.1.1"), "a written decision: {asked:?}");
        assert!(asked.contains(&"V12.2.2"), "a check by hand: {asked:?}");
        assert!(
            asked.contains(&"V2.2.2"),
            "only the tool has answered this, so the owner is asked to confirm: {asked:?}"
        );
        assert!(
            !asked.contains(&"V8.3.1"),
            "the owner has answered this; asking again is noise: {asked:?}"
        );
        // Nor a check the owner made by hand and recorded, while it is current.
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec!["V12.2.2".into()],
            ..Default::default()
        };
        let (notes, design, human) = catalogs();
        let hand =
            [Verified::new("hand.checked", &["V12.2.2"], "seen".into()).resting_on(Tier::ByHand)];
        let mut i = inputs(&f, &buckets, vec![], &hand);
        i.human = Some((&notes, &design, &human));
        let checked = build(i);
        assert!(
            !checked.questions_for_you.iter().any(|q| q.id == "V12.2.2"),
            "{:?}",
            checked.questions_for_you
        );
        let text = sv_report::interview::text(&report);
        assert!(
            text.contains("Only you, the AI coding tool, have answered this so far"),
            "{text}"
        );
    }

    #[test]
    fn the_questions_most_at_stake_come_first() {
        // The person may stop at any point, and on the Flask example there were fifty-five
        // questions, in the order the catalogs happened to list them.
        let f = frameworks();
        let (notes, design, human) = catalogs();
        let every: Vec<String> = notes
            .sections
            .iter()
            .map(|s| s.id.clone())
            .chain(design.questions.iter().map(|q| q.id.clone()))
            .chain(human.checks.iter().map(|c| c.id.clone()))
            .filter(|id| f.get(id).is_some())
            .collect();
        let level = |id: &str| f.get(id).map_or(0, |r| r.level);
        // Two level-1 design questions, the first of them answered by the tool alone, so it has
        // to move behind the second.
        let ones: Vec<&str> = design
            .questions
            .iter()
            .map(|q| q.id.as_str())
            .filter(|id| level(id) == 1)
            .collect();
        assert!(
            ones.len() >= 2,
            "the setup needs two level-1 design questions"
        );
        let buckets = Buckets {
            applicable: every.clone(),
            ..Default::default()
        };
        let stated = [Verified::new(
            "design.stated-by-ai",
            &[ones[0]],
            "stackvet.toml".to_owned(),
        )
        .resting_on(Tier::Stated)];
        let mut i = inputs(&f, &buckets, vec![], &stated);
        i.human = Some((&notes, &design, &human));
        let report = build(i);
        let asked: Vec<&str> = report
            .questions_for_you
            .iter()
            .map(|q| q.id.as_str())
            .collect();
        let first: Vec<bool> = asked.iter().map(|id| level(id) == 1).collect();
        assert!(
            first.contains(&true) && first.contains(&false),
            "the setup must hold level-1 questions and others to show an order: {asked:?}"
        );
        assert!(
            first.windows(2).all(|w| w[0] || !w[1]),
            "every level-1 question comes before every other one: {asked:?}"
        );
        let at = |id: &str| asked.iter().position(|a| *a == id).unwrap();
        assert!(
            at(ones[0]) > at(ones[1]),
            "a question only the tool has answered comes after an unanswered one at its level"
        );
    }

    #[test]
    fn asking_credits_nothing() {
        // Writing the questions down is not an answer to any of them.
        let with = interview_report(&[], &[]);
        assert!(!with.questions_for_you.is_empty());
        for item in &with.questions_for_you {
            let line = with.requirements.iter().find(|r| r.id == item.id).unwrap();
            assert_eq!(line.status, Status::NotVerified, "{} moved", item.id);
        }
    }

    #[test]
    fn with_nothing_left_to_ask_the_tool_is_told_so_and_not_that_the_app_is_fine() {
        let f = frameworks();
        let buckets = Buckets::default();
        let (notes, design, human) = catalogs();
        let mut i = inputs(&f, &buckets, vec![], &[]);
        i.human = Some((&notes, &design, &human));
        let text = sv_report::interview::text(&build(i));
        assert!(
            text.contains("0 to ask") && text.contains("does not make the answers right"),
            "{text}"
        );
        assert!(!text.contains("How to ask them"), "{text}");
    }

    fn catalogs() -> (
        sv_check::notes::Catalog,
        sv_check::design::Questions,
        sv_check::human::HumanChecks,
    ) {
        let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
        (
            sv_check::notes::Catalog::load(&data.join("security-notes.json")).unwrap(),
            sv_check::design::Questions::load(&data.join("design-questions.json")).unwrap(),
            sv_check::human::HumanChecks::load(&data.join("human-checks.json")).unwrap(),
        )
    }

    fn report_with_and_without() -> (sv_report::Report, sv_report::Report) {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec![
                "V6.1.1".into(),
                "V12.2.2".into(),
                "V8.3.1".into(),
                "V1.2.2".into(),
            ],
            ..Default::default()
        };
        // These three ask for a written decision, a design answer, or a look at production, so a
        // test of the application cannot show them — which is what puts them on this list rather
        // than under "tests worth writing". The CLI works this out from the applicability data;
        // here it is stated, and without it every one of them lands in tests_to_write and the list
        // under test is empty.
        let not_for_tests: BTreeSet<String> = ["V6.1.1", "V12.2.2", "V8.3.1"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let mut plain_inputs = inputs(&f, &buckets, vec![], &[]);
        plain_inputs.not_for_tests = not_for_tests.clone();
        let plain = build(plain_inputs);
        let (notes, design, human) = catalogs();
        let mut i = inputs(&f, &buckets, vec![], &[]);
        i.not_for_tests = not_for_tests;
        i.human = Some((&notes, &design, &human));
        (build(i), plain)
    }

    #[test]
    fn report_json_names_the_checks_only_you_can_make_by_id_and_loses_none() {
        // report.json keeps these as ids into questions_for_you, never the entries twice. Built
        // from the real catalogs, so the list is what an owner would get, not a hand-made one.
        let (with, _) = report_with_and_without();
        assert!(
            !with.only_you_can_check.is_empty(),
            "and the list is not empty, or this proves nothing"
        );
        let json = sv_report::json::to_value(&with);
        assert!(json.get("only_you_can_check").is_none(), "written twice");
        let ids: Vec<&str> = json["only_you_can_check_ids"]
            .as_array()
            .expect("the ids are in report.json")
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let want: Vec<&str> = with
            .only_you_can_check
            .iter()
            .map(|i| i.id.as_str())
            .collect();
        assert_eq!(ids, want, "every one, in the list's own order");
        for item in &with.only_you_can_check {
            let asked = json["questions_for_you"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["id"] == item.id.as_str())
                .unwrap_or_else(|| panic!("{} is not among the questions", item.id));
            assert_eq!(*asked, serde_json::to_value(item).unwrap(), "{}", item.id);
        }
    }

    #[test]
    fn nothing_here_credits_a_requirement() {
        // The one thing this section could get wrong. An instruction for how to check something is
        // not the check: every requirement on the list must read exactly as it did before the list
        // existed, and every count must be the same number.
        let (with, without) = report_with_and_without();
        assert_eq!(
            with.counts.checked, without.counts.checked,
            "the checklist changed the checked count"
        );
        assert_eq!(with.counts.documented, without.counts.documented);
        assert_eq!(with.counts.attested, without.counts.attested);
        assert_eq!(
            with.counts.not_verified, without.counts.not_verified,
            "the checklist moved a requirement out of not-verified"
        );
        for (a, b) in with.requirements.iter().zip(&without.requirements) {
            assert_eq!(a.id, b.id);
            assert_eq!(a.status, b.status, "{} changed status", a.id);
        }
        assert!(
            !with.only_you_can_check.is_empty(),
            "and the list is not empty, or this proves nothing"
        );

        // Asserted directly, not by comparing the two reports. The first version of this test did
        // only the comparison above, and a mutation that credited every requirement on the list
        // was caught by four other tests and not by this one — because the crediting happens in
        // code that runs whether or not the catalogs were supplied, so both sides moved together
        // and the comparison stayed equal. A guard that can only see a difference cannot see a
        // change that applies to everything.
        for item in &with.only_you_can_check {
            let line = with
                .requirements
                .iter()
                .find(|r| r.id == item.id)
                .unwrap_or_else(|| panic!("{} is on the list but not in the report", item.id));
            assert_eq!(
                line.status,
                Status::NotVerified,
                "{} is on the checklist and reads as {}: an instruction for how to check \
                 something is not the check",
                item.id,
                line.status.label()
            );
            assert!(
                line.checked_by.is_empty()
                    && line.documented_by.is_empty()
                    && line.attested_by.is_empty(),
                "{} is on the checklist and carries evidence",
                item.id
            );
        }
    }

    #[test]
    fn the_list_is_exactly_what_the_short_version_counts() {
        // The number at the top and the list below it come from one set. If they drifted, the
        // report would say "answer these 40" above a table of some other size.
        let (with, _) = report_with_and_without();
        assert_eq!(
            with.only_you_can_check.len() + with.no_instructions_yet,
            sv_report::bluf::only_a_person_can(&with),
            "the checklist and the short version disagree about how many there are"
        );
    }

    #[test]
    fn a_requirement_a_test_could_settle_is_not_on_it() {
        // V1.2.2 is applicable and unverified, and a test could settle it, so it belongs under
        // "tests worth writing" and not here. Listing it in both sends somebody to do it twice.
        let (with, _) = report_with_and_without();
        assert!(
            !with.only_you_can_check.iter().any(|i| i.id == "V1.2.2"),
            "{:?}",
            with.only_you_can_check
                .iter()
                .map(|i| &i.id)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn each_row_says_what_to_do_and_how() {
        let (with, _) = report_with_and_without();
        for item in &with.only_you_can_check {
            assert!(
                !item.route.what_to_do().is_empty() && item.how.len() > 30,
                "{} does not say what to do: {:?}",
                item.id,
                item.how
            );
        }
        let md = sv_report::markdown::compliance(&with);
        assert!(md.contains("## What only you can check"), "{md}");
        let html = sv_report::html::page(&with);
        assert!(html.contains("What only you can check"));
        // And the where-to-look line is printed, not merely carried. V6.1.1 comes from the security
        // notes, whose question says what to write down; the line that says where to find it out is
        // the half a reader who does not already know needs.
        assert!(
            md.contains("Where to look:") && html.contains("Where to look:"),
            "the where-to-look lines never reach the page"
        );
    }
}

#[test]
fn a_failing_suite_shows_its_last_lines_in_every_format() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.test_output = Some(sv_check::suite::FailingOutput {
        exit_code: 1,
        // Markup, and a fence of its own, which must reach the reader as text.
        text: "<script>x</script>\n```\nnot ok 3 - refuses a stranger".to_owned(),
        lines_kept: 3,
        lines_total: 212,
        redacted: 1,
        stopped_after: None,
    });
    let report = build(i);
    let html = sv_report::html::page(&report);
    let compliance = sv_report::markdown::compliance(&report);
    for rendered in [&html, &compliance] {
        assert!(
            rendered.contains("The app's own tests failed when `sv` ran them (exit 1)")
                || rendered.contains("The app&#39;s own tests failed")
                || rendered.contains("The app&#x27;s own tests failed"),
            "{rendered}"
        );
        assert!(rendered.contains("last 3 of the 212 lines"), "{rendered}");
        assert!(rendered.contains("One value that looked like a credential is cut short."));
        assert!(rendered.contains("not ok 3 - refuses a stranger"));
    }
    assert!(
        html.contains("<pre>&lt;script&gt;x&lt;/script&gt;"),
        "{html}"
    );
    assert!(!html.contains("<script>x</script>"));
    // The output's own three backticks do not close the block around it.
    assert!(
        compliance.contains("````text\n<script>x</script>\n```\nnot ok 3"),
        "{compliance}"
    );
    // And in the JSON, for a tool reading the report.
    let json = serde_json::to_value(&report).expect("serializes");
    assert_eq!(json["test_output"]["lines_total"], 212);
}

#[test]
fn a_passing_or_unrun_suite_adds_nothing_to_the_pages() {
    let f = frameworks();
    let buckets = Buckets::default();
    let report = build(inputs(&f, &buckets, vec![], &[]));
    assert!(!sv_report::markdown::compliance(&report).contains("own tests failed"));
    assert!(!sv_report::html::page(&report).contains("own tests failed"));
}

fn failing(
    text: &str,
    lines_kept: usize,
    lines_total: usize,
    redacted: usize,
) -> sv_check::suite::FailingOutput {
    sv_check::suite::FailingOutput {
        exit_code: 1,
        text: text.to_owned(),
        lines_kept,
        lines_total,
        redacted,
        stopped_after: None,
    }
}

#[test]
fn the_sentence_before_the_output_says_how_much_of_it_there_is() {
    let intro = |t| sv_report::test_output_intro(&t);
    assert!(intro(failing("", 0, 0, 0)).ends_with("It printed nothing."));
    assert!(intro(failing("a\nb", 2, 2, 0)).ends_with("This is everything it printed (2 lines)."));
    assert!(intro(failing("a", 1, 1, 0)).ends_with("(1 line)."));
    assert!(intro(failing("x", 30, 90, 0)).contains("the last 30 of the 90 lines"));
    assert!(
        intro(failing("x", 1, 1, 1))
            .ends_with("One value that looked like a credential is cut short.")
    );
    assert!(
        intro(failing("x", 1, 1, 3))
            .ends_with("3 values that looked like credentials are cut short.")
    );
}

#[test]
fn the_output_is_text_in_both_pages_whatever_it_holds() {
    let f = frameworks();
    let buckets = Buckets::default();
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.test_output = Some(failing("expected a < b && c\n````\ndone", 3, 3, 0));
    let report = build(i);
    let html = sv_report::html::page(&report);
    assert!(
        html.contains("<pre>expected a &lt; b &amp;&amp; c"),
        "{html}"
    );
    let compliance = sv_report::markdown::compliance(&report);
    assert!(
        compliance.contains("`````text\nexpected a < b && c\n````\ndone\n`````"),
        "{compliance}"
    );
}

#[test]
fn whether_the_app_was_started_is_one_plain_line() {
    use sv_report::RunStatus;
    let started = |asked, signed_in, tests: &str| RunStatus::Started {
        image: "python:3.12-slim".into(),
        asked,
        answered: 27,
        signed_in,
        tests: tests.into(),
        database_lost: None,
    };
    assert_eq!(
        started(29, true, "passed").line(),
        "The app was started with python:3.12-slim and answered 27 of the 29 requests sent to it \
         without signing in, and was then asked more as test users signed in to it. Its own tests \
         passed."
    );
    let line = started(1, false, "failed").line();
    assert!(
        line.contains("27 of the 1 request sent to it without signing in."),
        "{line}"
    );
    assert!(line.ends_with("Its own tests failed; the report shows the last lines they printed."));
    let RunStatus::Started {
        image,
        asked,
        answered,
        ..
    } = started(29, true, "")
    else {
        unreachable!()
    };
    let line = RunStatus::Started {
        image,
        asked,
        answered,
        signed_in: true,
        tests: "database-stopped".into(),
        database_lost: Some("After the questions, Redis had stopped".into()),
    }
    .line();
    assert!(
        line.ends_with(
            " signed in to it. After the questions, Redis had stopped, so nothing the app showed without it is used. \
             Its own tests credit nothing, since a database it needs had stopped."
        ),
        "{line}"
    );
    assert!(
        started(29, false, "not-declared")
            .line()
            .ends_with("so its own tests were not run.")
    );
    assert_eq!(
        RunStatus::CouldNotStart {
            why: "No container backend.".into()
        }
        .line(),
        "--run was given, and the app could not be started. No container backend."
    );
    assert_eq!(
        RunStatus::NotAsked {
            why: "Pass --run.".into()
        }
        .line(),
        "The app was not started. Pass --run."
    );
    // The same fact for a tool reading report.json, by name rather than by sentence.
    let json = serde_json::to_value(started(29, true, "passed")).unwrap();
    assert_eq!(json["state"], "started");
    assert_eq!(
        (json["asked"].as_u64(), json["answered"].as_u64()),
        (Some(29), Some(27))
    );
    assert_eq!(
        serde_json::to_value(RunStatus::NotAsked { why: String::new() }).unwrap()["state"],
        "not-asked"
    );
}

#[test]
fn a_suite_that_exited_zero_passed() {
    assert_eq!(sv_report::RunStatus::tests_state(Some(0)), "passed");
    assert_eq!(sv_report::RunStatus::tests_state(None), "not-declared");
}

#[test]
fn a_suite_that_exited_otherwise_failed() {
    for code in [1, 2, 127, -1] {
        assert_eq!(
            sv_report::RunStatus::tests_state(Some(code)),
            "failed",
            "{code}"
        );
    }
}

#[test]
fn the_line_follows_the_suite_exit_code() {
    use sv_report::RunStatus;
    let line = |exit| {
        RunStatus::Started {
            image: "node:22-alpine".into(),
            asked: 3,
            answered: 3,
            signed_in: false,
            tests: RunStatus::tests_state(exit).into(),
            database_lost: None,
        }
        .line()
    };
    assert!(
        line(Some(0)).ends_with("Its own tests passed."),
        "{}",
        line(Some(0))
    );
    assert!(
        line(Some(1)).contains("Its own tests failed"),
        "{}",
        line(Some(1))
    );
    assert!(
        line(None).contains("declares no test command"),
        "{}",
        line(None)
    );
}

#[test]
fn the_signed_in_questions_are_mentioned_only_when_they_were_asked() {
    use sv_report::RunStatus;
    let line = |signed_in| {
        RunStatus::Started {
            image: "node:22-alpine".into(),
            asked: 3,
            answered: 2,
            signed_in,
            tests: "passed".into(),
            database_lost: None,
        }
        .line()
    };
    assert!(line(true).contains("as test users signed in to it"));
    assert!(!line(false).contains("signed in to it"), "{}", line(false));
    assert!(line(false).contains("answered 2 of the 3 requests sent to it without signing in."));
}

/// OWASP AISVS Appendix C, apart from the app's own requirements.
mod appendix_c {
    use super::*;

    fn report_with(findings: Vec<Finding>) -> sv_report::Report {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec![
                "V1.2.1".into(),
                "AC.4.1".into(),
                "AC.3.1".into(),
                "AC.12.5".into(),
                "AC.8.1".into(),
            ],
            not_applicable: vec![NotApplicable {
                id: "AC.9.1".into(),
                reason: "no deployment pipeline".into(),
                condition: Condition::from_name("ci-cd").unwrap(),
                source: Source::Claim,
            }],
            ..Default::default()
        };
        let notes = sv_check::notes::Catalog::load(&data().join("security-notes.json")).unwrap();
        let design =
            sv_check::design::Questions::load(&data().join("design-questions.json")).unwrap();
        let human = sv_check::human::HumanChecks::load(&data().join("human-checks.json")).unwrap();
        let mut i = inputs(&f, &buckets, findings, &[]);
        i.human = Some((&notes, &design, &human));
        // AC.4.1 is both: a rule cites it, and it is among the owner's questions.
        i.coding_rules_cited = [
            "AC.3.1".to_owned(),
            "AC.8.1".to_owned(),
            "AC.4.1".to_owned(),
        ]
        .into();
        build(i)
    }

    fn route(report: &sv_report::Report, id: &str) -> &'static str {
        report
            .ai_process
            .lines
            .iter()
            .find(|l| l.id == id)
            .unwrap_or_else(|| panic!("{id} is not in the section"))
            .route
    }

    #[test]
    fn appendix_c_nothing_reached_leaves_the_counts_for_its_own_section() {
        let report = report_with(vec![]);
        let ids: Vec<&str> = report.requirements.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["V1.2.1"], "only the app's own requirement stays");
        assert_eq!(report.counts.applicable, 1);
        assert_eq!(report.counts.not_verified, 1);
        assert_eq!(report.counts.ai_process, 4);
        assert_eq!(report.ai_process.lines.len(), 4);
        assert_eq!(report.ai_process.not_applicable, 1);
    }

    #[test]
    fn each_is_listed_by_what_happens_to_it() {
        let report = report_with(vec![]);
        // A question for the owner outranks a rule: the owner's answer is what would settle it.
        assert_eq!(route(&report, "AC.4.1"), "your-decision");
        assert_eq!(route(&report, "AC.3.1"), "rules-given");
        assert_eq!(route(&report, "AC.8.1"), "rules-given");
        assert_eq!(route(&report, "AC.12.5"), "nothing-reaches-it");
        // Still asked: moving it out of the counts does not take it out of the questions.
        assert!(report.questions_for_you.iter().any(|q| q.id == "AC.4.1"));
    }

    #[test]
    fn one_with_a_finding_stays_among_the_apps_requirements() {
        let report = report_with(vec![finding("agent.merged-its-own-work", &["AC.8.1"])]);
        let line = report
            .requirements
            .iter()
            .find(|r| r.id == "AC.8.1")
            .expect("a finding keeps it in the counts");
        assert_eq!(line.status, Status::NeedsAttention);
        assert!(!report.ai_process.lines.iter().any(|l| l.id == "AC.8.1"));
        assert_eq!(report.counts.applicable, 2);
        assert_eq!(report.counts.ai_process, 3);
    }

    #[test]
    fn the_section_says_the_rules_are_not_evidence_in_every_format() {
        let report = report_with(vec![]);
        let summary = report.ai_process.summary();
        assert!(summary.contains("not evidence"), "{summary}");
        assert!(summary.contains("1 is your decision"), "{summary}");
        assert!(
            summary.contains("Nothing in `sv` reaches the other 1"),
            "{summary}"
        );
        assert!(summary.contains("1 more does not apply"), "{summary}");
        let html = sv_report::html::page(&report);
        let compliance = sv_report::markdown::compliance(&report);
        for rendered in [&html, &compliance] {
            assert!(rendered.contains("How the app is built with AI (OWASP AISVS Appendix C)"));
            assert!(
                rendered.contains("A further 4 about how the app is built"),
                "headline"
            );
            for id in ["AC.4.1", "AC.3.1", "AC.12.5", "AC.8.1"] {
                assert!(rendered.contains(id), "{id} must still be listed");
            }
        }
        // And for a tool reading report.json.
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["ai_process"]["lines"].as_array().unwrap().len(), 4);
        assert_eq!(json["counts"]["ai_process"], 4);
    }

    #[test]
    fn with_no_appendix_c_there_is_no_section() {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec!["V1.2.1".into()],
            ..Default::default()
        };
        let report = build(inputs(&f, &buckets, vec![], &[]));
        assert!(report.ai_process.lines.is_empty());
        assert!(!sv_report::markdown::compliance(&report).contains("How the app is built with AI"));
        assert!(!sv_report::html::page(&report).contains("How the app is built with AI"));
    }
}

#[test]
fn findings_in_test_code_are_listed_after_the_apps_own_and_still_count() {
    // On `sv`'s own code, three findings in four were in its tests. They are listed apart, after
    // the app's own, in every report; they are never dropped, and a requirement only a test-code
    // finding is about still needs attention.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let mut in_app = finding("ast.app", &["V1.3.1"]);
    in_app.title = "Found in the app".into();
    // Below the critical one in a test, so the order is not by severity; medium, not low, so it is shown in
    // full rather than grouped by rule (ADR-095).
    in_app.severity = Severity::Medium;
    let mut by_path = finding("ast.path", &["V1.2.1"]);
    by_path.title = "Found in a test file".into();
    by_path.severity = Severity::Critical;
    by_path.location.file = "tests/test_app.py".into();
    let mut by_module = finding("ast.module", &["V1.2.1"]);
    by_module.title = "Found in a Rust test module".into();
    by_module.location.file = "src/lib.rs".into();
    by_module.marked_test_code = true;
    let report = build(inputs(&f, &buckets, vec![by_path, in_app, by_module], &[]));

    let status = |id: &str| {
        report
            .requirements
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .status
    };
    assert_eq!(
        status("V1.2.1"),
        Status::NeedsAttention,
        "test code still counts"
    );
    assert_eq!(status("V1.3.1"), Status::NeedsAttention);

    let (app, tests) = sv_report::app_then_tests(&report);
    assert_eq!(app.len(), 1);
    assert_eq!(tests.len(), 2);

    let markdown = sv_report::markdown::security(&report);
    let html = sv_report::html::page(&report);
    for (name, page, fix, apart) in [
        (
            "markdown",
            &markdown,
            "## 1 thing to fix",
            "## 2 in test or sample code",
        ),
        (
            "html",
            &html,
            "<h2>1 thing to fix</h2>",
            "<h2>2 in test or sample code</h2>",
        ),
    ] {
        // Read from the list on: the short version above it names the worst findings too.
        let list = &page[page
            .find(fix)
            .unwrap_or_else(|| panic!("{name} has {fix:?}"))..];
        let at = |needle: &str| {
            list.find(needle)
                .unwrap_or_else(|| panic!("{name} has {needle:?}"))
        };
        assert!(at(fix) < at("Found in the app"), "{name}");
        assert!(
            at("Found in the app") < at(apart),
            "{name}: the app's own first"
        );
        assert!(at(apart) < at("Found in a test file"), "{name}");
        assert!(at(apart) < at("Found in a Rust test module"), "{name}");
    }

    // The short version names the app's own first, even below a critical in a test, and says how
    // many are in test code.
    let (worst, _) = sv_report::bluf::worst_findings(&report);
    assert_eq!(worst[0].title, "Found in the app");
    let headline = sv_report::bluf::headline(&report);
    assert!(
        headline.contains("2 more are in test or sample code"),
        "{headline}"
    );
}

#[test]
fn a_finding_only_worth_a_look_is_listed_apart_in_full_and_still_counts() {
    // Semgrep follow-up 5 (the owner's decision, 6 October 2026): five rules wrong 279 times in 280
    // are listed apart as "worth a look", shown in full, and still counted.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let mut own = finding(
        "semgrep.python.lang.security.audit.eval-detected.eval-detected",
        &["V1.3.1"],
    );
    own.title = "Found by a rule that is usually right".into();
    // Medium, not low, so it is shown in full rather than grouped by rule (ADR-095).
    own.severity = Severity::Medium;
    let mut look = finding(
        "semgrep.javascript.lang.security.audit.unsafe-dynamic-method.unsafe-dynamic-method",
        &["V1.2.1"],
    );
    look.title = "Found by a rule that is usually wrong".into();
    look.severity = Severity::Critical;
    look.location.file = "static/app.js".into();
    // The control: the same rule, also reported by another tool, is not only worth a look.
    let mut backed = look.clone();
    backed.title = "Found by it and by another tool".into();
    backed.location.line = 9;
    backed.also_reported_by = vec!["ast.dynamic-code-execution".into()];
    let report = build(inputs(&f, &buckets, vec![look, own, backed], &[]));

    let status = |id: &str| {
        report
            .requirements
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .status
    };
    assert_eq!(status("V1.2.1"), Status::NeedsAttention, "it still counts");

    let (app, apart) = sv_report::app_then_tests(&report);
    let titles = |v: &[&Finding]| v.iter().map(|f| f.title.clone()).collect::<Vec<_>>();
    assert_eq!(
        titles(&apart),
        ["Found by a rule that is usually wrong"],
        "{:?}",
        titles(&app)
    );
    assert_eq!(app.len(), 2);

    let markdown = sv_report::markdown::security(&report);
    let html = sv_report::html::page(&report);
    for (name, page, heading) in [
        ("markdown", &markdown, "## 1 only worth a look"),
        ("html", &html, "<h2>1 only worth a look</h2>"),
    ] {
        let at = |needle: &str| {
            page.rfind(needle)
                .unwrap_or_else(|| panic!("{name} has {needle:?}: {page}"))
        };
        assert!(
            at("Found by a rule that is usually right") < at(heading),
            "{name}"
        );
        assert!(
            at(heading) < at("Found by a rule that is usually wrong"),
            "{name}"
        );
        // Shown in full, with why it is apart beside it.
        assert!(
            page.contains("Worth a look: the rule that found it was wrong 279 times in 280"),
            "{name}"
        );
    }
    let headline = sv_report::bluf::headline(&report);
    assert!(
        headline.contains("1 more is only worth a look, listed after the app's own."),
        "{headline}"
    );
    // And in SARIF, on its result only.
    let sarif: serde_json::Value =
        serde_json::from_str(&sv_report::sarif::render(&report)).unwrap();
    let look_flags: Vec<bool> = sarif["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["properties"]["worthALook"] == true)
        .collect();
    assert_eq!(
        look_flags.iter().filter(|b| **b).count(),
        1,
        "{look_flags:?}"
    );
}

#[test]
fn when_every_finding_is_in_test_code_the_report_does_not_read_as_clean() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let mut only = finding("ast.path", &["V1.2.1"]);
    only.location.file = "tests/test_app.py".into();
    let report = build(inputs(&f, &buckets, vec![only], &[]));
    let markdown = sv_report::markdown::security(&report);
    assert!(
        markdown.contains("## Nothing was found in the app itself"),
        "{markdown}"
    );
    assert!(
        markdown.contains("not that the app is secure"),
        "{markdown}"
    );
    assert!(
        markdown.contains("## 1 in test or sample code"),
        "{markdown}"
    );
    assert!(!markdown.contains("## Nothing was found\n"), "{markdown}");
    assert!(
        sv_report::bluf::headline(&report).contains("and it is in test or sample code"),
        "{}",
        sv_report::bluf::headline(&report)
    );
}

/// False alarms, part 3: each one a report against the rule.
mod false_alarm_reports {
    use super::*;

    fn form() -> String {
        std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../.github/ISSUE_TEMPLATE/false_alarm.yml"),
        )
        .expect("the issue form is in the repository")
    }

    /// The field names a link fills in, other than `template` and the issue's own `title`.
    fn filled(url: &str) -> Vec<String> {
        url.split_once('?')
            .unwrap()
            .1
            .split('&')
            .filter_map(|p| p.split_once('=').map(|(k, _)| k.to_owned()))
            .filter(|k| k != "template" && k != "title")
            .collect()
    }

    #[test]
    fn the_link_fills_in_the_rule_and_nothing_of_the_owners() {
        let url = sv_report::false_alarm_issue_url(
            "ast.sql-built-by-hand",
            "SQL built by hand & run as \"text\" #1",
        );
        assert!(url.starts_with(sv_report::FALSE_ALARM_FORM), "{url}");
        assert!(url.contains("&rule=ast.sql-built-by-hand"), "{url}");
        assert!(
            url.contains("&title=False%20alarm%3A%20ast.sql-built-by-hand"),
            "{url}"
        );
        // Characters that would end or break a query string are encoded.
        assert!(url.contains("%26%20run%20as%20%22text%22%20%231"), "{url}");
        assert_eq!(url.matches('#').count(), 0, "{url}");
        assert_eq!(filled(&url), ["rule", "finding"]);
    }

    #[test]
    fn every_field_the_link_fills_is_a_field_of_the_form() {
        // GitHub fills a form's field from the address only when the names match its `id`s; a field
        // renamed in one place and not the other would quietly arrive empty.
        let form = form();
        for field in filled(&sv_report::false_alarm_issue_url("r", "t")) {
            assert!(
                form.contains(&format!("id: {field}\n")),
                "the form has no field `{field}`"
            );
        }
        let (_, template) = sv_report::FALSE_ALARM_FORM.split_once("template=").unwrap();
        assert!(template.ends_with(".yml"));
        // What the rule will be narrowed from is required, in words; the code is asked for only
        // behind a choice the reporter makes, and a key is never to be pasted.
        for needed in [
            "id: matched",
            "id: why",
            "id: show-code",
            "Never paste a real key",
            "only if you choose",
        ] {
            assert!(form.contains(needed), "the form lacks {needed:?}");
        }
    }

    fn report_with_a_false_alarm(path: &str) -> sv_report::Report {
        let f = frameworks();
        let buckets = Buckets {
            applicable: vec!["V1.2.1".into()],
            ..Default::default()
        };
        let mut flagged = finding("ast.sql-built-by-hand", &["V1.2.1"]);
        flagged.location.file = path.to_owned();
        let mut i = inputs(&f, &buckets, vec![], &[]);
        i.set_aside = vec![
            sv_check::review::SetAside {
                finding: flagged.clone(),
                verdict: sv_check::review::FALSE_ALARM.to_owned(),
                why: "the id is an integer from the route, internal detail".to_owned(),
                by: "owner".to_owned(),
                on: "2026-09-27".to_owned(),
                sealed: sv_check::seal::Sealed::Here,
            },
            sv_check::review::SetAside {
                finding: finding("ast.weak-hash-function", &["V1.2.1"]),
                verdict: sv_check::review::ACCEPTED_RISK.to_owned(),
                why: "a real problem, for now".to_owned(),
                by: "owner".to_owned(),
                on: "2026-09-27".to_owned(),
                sealed: sv_check::seal::Sealed::Here,
            },
        ];
        build(i)
    }

    #[test]
    fn each_false_alarm_in_the_report_links_to_a_report_against_its_rule() {
        let report = report_with_a_false_alarm("secret-project/billing.py");
        let entries = sv_report::false_alarm_entries(&report);
        assert_eq!(
            entries.len(),
            1,
            "only the false alarm, never the accepted risk"
        );
        let (_, url) = &entries[0];
        assert!(url.contains("rule=ast.sql-built-by-hand"));
        // Neither the file nor the owner's reason leaves in the link.
        assert!(
            !url.contains("billing") && !url.contains("secret-project"),
            "{url}"
        );
        assert!(!url.contains("integer"), "{url}");
        let html = sv_report::html::page(&report);
        let security = sv_report::markdown::security(&report);
        assert!(html.contains("Report it against the rule</a>"), "{html}");
        assert!(html.contains(&format!("href=\"{}\"", sv_report::html::escape(url))));
        assert!(security.contains(&format!("[Report it against the rule]({url})")));
        for page in [&html, &security] {
            assert!(
                page.contains("usually a rule that will misfire"),
                "the why is said"
            );
        }
    }

    #[test]
    fn the_tool_is_told_to_offer_the_link_and_never_file_it() {
        let note = sv_report::FALSE_ALARM_TOOL_NOTE;
        for needed in [
            "offer the person the link",
            "never file it yourself",
            "never paste their code or a key",
        ] {
            assert!(note.contains(needed), "{note}");
        }
    }

    #[test]
    fn the_form_has_the_fields_sv_fills() {
        // The same promise from the form's side: a field renamed there is caught here too.
        let form = form();
        assert!(
            form.contains("    id: rule\n") && form.contains("    id: finding\n"),
            "{form}"
        );
        assert!(form.contains("name: A false alarm"));
    }

    #[test]
    fn an_accepted_risk_is_not_offered_as_a_false_alarm() {
        let report = report_with_a_false_alarm("app.py");
        let security = sv_report::markdown::security(&report);
        assert_eq!(security.matches("Report it against the rule").count(), 1);
        assert!(!security.contains("rule=ast.weak-hash-function"));
    }
}

#[test]
fn a_suite_stopped_for_time_is_said_to_have_been_stopped_not_to_have_failed() {
    use sv_report::RunStatus;
    let stopped = sv_check::suite::FailingOutput {
        stopped_after: Some("10 minutes".to_owned()),
        ..failing("still waiting for the database", 1, 1, 0)
    };
    let intro = sv_report::test_output_intro(&stopped);
    assert!(
        intro.contains("had not finished after 10 minutes") && !intro.contains("failed"),
        "{intro}"
    );
    // The control: the same output, not stopped, is a failure.
    let failed = sv_report::test_output_intro(&failing("still waiting for the database", 1, 1, 0));
    assert!(failed.contains("failed"), "{failed}");

    let line = RunStatus::Started {
        image: "node:22-alpine".into(),
        asked: 3,
        answered: 3,
        signed_in: false,
        tests: "stopped".into(),
        database_lost: None,
    }
    .line();
    assert!(
        line.contains("were stopped") && line.contains("credit nothing"),
        "{line}"
    );
}

#[test]
fn what_has_to_be_answered_is_asked_as_a_question_never_said_as_an_answer() {
    // The table of requirements nobody has placed printed each condition's exclusion as its
    // question, so a WebSocket requirement asked "No WebSocket library is used". Every condition,
    // as a requirement blocked on it, in both the Markdown and the page.
    let f = frameworks();
    let buckets = Buckets {
        not_assessed: Condition::ALL
            .iter()
            .map(|c| NotAssessed {
                id: "V16.5.1".into(),
                blocked_on: vec![*c],
            })
            .collect(),
        ..Default::default()
    };
    let report = build(inputs(&f, &buckets, vec![], &[]));
    // Setup: one row for every condition.
    assert_eq!(report.undecided.len(), Condition::ALL.len());
    let markdown = sv_report::markdown::compliance(&report);
    let html = sv_report::html::page(&report);
    for c in Condition::ALL {
        let reason = c.default_not_applicable_reason();
        assert!(
            markdown.contains(&format!("| V16.5.1 | {} |", c.question())),
            "{}: {}",
            c.name(),
            c.question()
        );
        assert!(
            !markdown.contains(&format!("| {reason} |")),
            "{}: the reason is in the table as its question",
            c.name()
        );
    }
    let rows: Vec<&str> = markdown
        .lines()
        .filter(|l| l.starts_with("| V16.5.1 |"))
        .collect();
    assert_eq!(rows.len(), Condition::ALL.len(), "{markdown}");
    for row in rows {
        assert!(
            row.trim_end_matches(" |").ends_with('?'),
            "a statement: {row}"
        );
    }
    assert!(
        html.contains("Does the app use WebSockets?"),
        "the page asks too"
    );
    assert!(!html.contains("No WebSocket library is used"));
}

#[test]
fn an_app_on_the_internet_is_told_what_only_its_live_site_can_answer() {
    // The `sv probe` item's "before going live" list: these read "not verified" with nothing saying
    // that one command against the live site asks them.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec![
            "V12.2.1".into(),
            "V3.4.1".into(),
            "V4.1.2".into(),
            "V12.1.2".into(),
            "V1.2.1".into(),
        ],
        ..Default::default()
    };
    // V3.4.1 settled by a check that ran here is not listed again.
    let verified = [Verified::new(
        "some.check",
        &["V3.4.1"],
        "the headers".into(),
    )];
    let mut i = inputs(&f, &buckets, vec![], &verified);
    i.on_the_internet = true;
    let report = build(i);
    let ids: Vec<&str> = report
        .before_going_live
        .iter()
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(
        ids,
        ["V12.2.1", "V4.1.2", "V12.1.2"],
        "the control V1.2.1 is not about the live site"
    );
    let api = &report.before_going_live[1];
    assert_eq!(
        api.command.as_deref(),
        Some("sv probe https://your-address --api /a/path/of/your/api")
    );
    let ciphers = &report.before_going_live[2];
    assert!(ciphers.command.is_none());
    assert!(ciphers.by_hand.as_deref().unwrap().contains("testssl.sh"));
    // Listed, never counted: the requirements are still not verified.
    assert!(
        report
            .requirements
            .iter()
            .filter(|r| ids.contains(&r.id.as_str()))
            .all(|r| r.status == Status::NotVerified)
    );

    let markdown = sv_report::markdown::compliance(&report);
    assert!(markdown.contains("## Before going live"), "{markdown}");
    assert!(
        markdown.contains("| V12.2.1 | The site answers over HTTPS, and plain HTTP is no way in | `sv probe https://your-address` asks this. |"),
        "{markdown}"
    );
    let html = sv_report::html::page(&report);
    assert!(html.contains("<h2>Before going live</h2>"), "{html}");
    assert!(html.contains("<code>sv probe https://your-address</code> asks this."));
    let json = serde_json::to_value(&report).unwrap();
    assert_eq!(json["before_going_live"].as_array().unwrap().len(), 3);

    // The control: the same app, not on the internet, has no such list.
    let local = build(inputs(&f, &buckets, vec![], &verified));
    assert!(local.before_going_live.is_empty());
    assert!(!sv_report::markdown::compliance(&local).contains("Before going live"));
}

#[test]
fn every_requirement_sv_probe_answers_is_listed() {
    // The list is held to the probe's own source: each requirement its checks cite (outside their
    // tests) is listed as one `sv probe` asks, and nothing is listed as asked that it does not cite.
    let src = |file: &str| {
        let text = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../sv-check/src")
                .join(file),
        )
        .unwrap();
        let end = text.find("#[cfg(test)]").unwrap_or(text.len());
        text[..end].to_owned()
    };
    let text = src("production.rs") + &src("live_tls.rs");
    let mut cited = std::collections::BTreeSet::new();
    for piece in text.split('"').skip(1).step_by(2) {
        let id = piece.trim();
        if id.starts_with('V')
            && id[1..].split('.').count() == 3
            && id[1..]
                .split('.')
                .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            cited.insert(id.to_owned());
        }
    }
    assert!(cited.len() >= 5, "the probe's source was read: {cited:?}");
    let asked: std::collections::BTreeSet<String> = sv_report::live::LIVE_SITE
        .iter()
        .filter(|l| !matches!(l.asker, sv_report::live::Asker::ByHand(_)))
        .map(|l| l.id.to_owned())
        .collect();
    assert_eq!(asked, cited);
}

#[test]
fn an_outside_tools_finding_on_what_sv_saw_the_running_app_do_right_is_only_worth_a_look() {
    // The owner's decision, 6 October 2026: a Django rule fired 43 times on a Flask app and kept
    // V3.5.1 from being credited though `sv`'s own running-app check verified it in the same run.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec![
            "V3.5.1".into(),
            "V1.2.1".into(),
            "V1.3.1".into(),
            "V6.1.1".into(),
        ],
        ..Default::default()
    };
    let verified = [
        Verified::new(
            "probe.cross-site-request-accepted",
            &["V3.5.1"],
            "the forms".into(),
        ),
        Verified::new("config.something", &["V1.2.1"], "the settings".into()),
        Verified::new("probe.other", &["V6.1.1"], "a page".into()),
    ];
    let csrf = "semgrep.python.django.security.audit.csrf-exempt.no-csrf-exempt";
    let mut outside = finding(csrf, &["V3.5.1"]);
    outside.title = "The outside tool".into();
    // Controls, one each: `sv`'s own rule; a requirement only a check that did not watch the
    // running app satisfied; a finding about two requirements, one the run did not verify; and a
    // requirement no check can settle (V6.1.1 is listed manual-only below).
    let mut own = finding("ast.something", &["V3.5.1"]);
    own.title = "sv's own".into();
    own.location.line = 2;
    let mut not_by_the_run = finding(csrf, &["V1.2.1"]);
    not_by_the_run.title = "Not by the run".into();
    not_by_the_run.location.line = 3;
    let mut half = finding(csrf, &["V3.5.1", "V1.3.1"]);
    half.title = "Half verified".into();
    half.location.line = 4;
    let mut manual = finding(csrf, &["V6.1.1"]);
    manual.title = "Manual only".into();
    manual.location.line = 5;
    // And `sv` never overrules itself: not when its own rule reported the same thing, nor when its
    // own finding shares the line.
    let mut merged = finding(csrf, &["V3.5.1"]);
    merged.title = "Also reported by sv".into();
    merged.location.line = 6;
    merged.also_reported_by = vec!["ast.something".into()];
    let mut shared = finding(csrf, &["V3.5.1"]);
    shared.title = "Sharing a line with sv's own".into();
    shared.location.line = 7;
    shared.also_on_this_line = vec![finding("ast.other", &["V3.5.1"])];

    let report = |findings: Vec<Finding>| {
        let mut i = inputs(&f, &buckets, findings, &verified);
        i.manual_only = ["V6.1.1".to_owned()].into();
        build(i)
    };
    let status = |r: &sv_report::Report, id: &str| {
        r.requirements.iter().find(|q| q.id == id).unwrap().status
    };

    let alone = report(vec![outside.clone()]);
    assert_eq!(
        status(&alone, "V3.5.1"),
        Status::Checked,
        "the run's evidence stands"
    );
    let (app, apart) = sv_report::app_then_tests(&alone);
    assert!(app.is_empty() && apart.len() == 1);
    assert_eq!(sv_report::apart_named(&apart), "only worth a look");
    let md = sv_report::markdown::security(&alone);
    assert!(
        md.contains("probe.cross-site-request-accepted) verified in this run"),
        "{md}"
    );
    let sarif: serde_json::Value = serde_json::from_str(&sv_report::sarif::render(&alone)).unwrap();
    assert_eq!(
        sarif["runs"][0]["results"][0]["properties"]["outrankedBy"],
        "probe.cross-site-request-accepted"
    );

    let mixed = report(vec![
        outside,
        own,
        not_by_the_run,
        half,
        manual,
        merged,
        shared,
    ]);
    assert_eq!(
        status(&mixed, "V3.5.1"),
        Status::NeedsAttention,
        "sv's own finding counts"
    );
    assert_eq!(status(&mixed, "V1.2.1"), Status::NeedsAttention);
    assert_eq!(status(&mixed, "V1.3.1"), Status::NeedsAttention);
    assert_eq!(status(&mixed, "V6.1.1"), Status::NeedsAttention);
    let (app, apart) = sv_report::app_then_tests(&mixed);
    let titles = |v: &[&Finding]| v.iter().map(|f| f.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&apart), ["The outside tool"], "{:?}", titles(&app));
}

#[test]
fn a_finding_about_requirements_the_app_is_not_held_to_is_listed_in_a_group_of_its_own() {
    // The owner's decision, 6 October 2026: a finding citing V1.3.12, above an app's level, was listed
    // among the findings that count, and the AI tool rewrote working code for it.
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let mut above = finding("semgrep.some-rule", &["V1.3.12"]);
    above.title = "Above the level".into();
    // Controls: one about an applicable requirement too, and one about no requirement at all.
    let mut both = finding("semgrep.some-rule", &["V1.3.12", "V1.2.1"]);
    both.title = "Also about the app's own".into();
    both.location.line = 2;
    let mut none = finding("config.security-contact", &[]);
    none.title = "About no requirement".into();
    none.location.line = 3;
    let report = build(inputs(&f, &buckets, vec![above, both, none], &[]));
    let (app, apart) = sv_report::app_then_tests(&report);
    let titles = |v: &[&Finding]| v.iter().map(|f| f.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&apart), ["Above the level"], "{:?}", titles(&app));
    assert_eq!(
        sv_report::apart_named(&apart),
        "about requirements this app is not held to"
    );
    let md = sv_report::markdown::security(&report);
    assert!(
        md.contains("## 1 about requirements this app is not held to"),
        "{md}"
    );
    assert!(
        md.contains("About a requirement this app is not held to"),
        "{md}"
    );
    let sarif: serde_json::Value =
        serde_json::from_str(&sv_report::sarif::render(&report)).unwrap();
    let flagged = sarif["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["properties"]["notHeldTo"] == true)
        .count();
    assert_eq!(flagged, 1);
}

/// Gap analysis 6.1: the short version says what kind of run it was, by what did not run, and how
/// many requirements only that could reach.
#[test]
fn the_short_version_says_what_did_not_run_and_what_only_it_reaches() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec![
            "V1.2.1".into(),
            "V1.3.1".into(),
            "V3.3.1".into(),
            "V8.2.1".into(),
        ],
        ..Default::default()
    };
    let requirements: std::collections::BTreeMap<String, Vec<String>> = [
        // Only the running app reaches it.
        ("V1.2.1", vec!["running"]),
        // Plain `sv check` reaches it too, so a run without the app is not what it waits on.
        ("V1.3.1", vec!["static", "running"]),
        // Only an outside tool.
        ("V3.3.1", vec!["tools"]),
        // Only signed in.
        ("V8.2.1", vec!["signed-in"]),
    ]
    .into_iter()
    .map(|(q, k)| (q.to_owned(), k.into_iter().map(str::to_owned).collect()))
    .collect();
    // No languages recorded for the tools: each reaches any app, as before backlog 0471.
    let reach = sv_report::Reach {
        requirements,
        tools_languages: Default::default(),
    };
    let langs = std::collections::BTreeSet::new();
    let report_with = |run_status: Option<RunStatus>, verified: &[Verified]| {
        let mut i = inputs(&f, &buckets, vec![], verified);
        i.run_status = run_status;
        build(i)
    };
    let not_asked = || {
        Some(RunStatus::NotAsked {
            why: "not asked".to_owned(),
        })
    };

    // Nothing but the files read: the running app, signed in or not, and the tools did not run.
    let report = report_with(not_asked(), &[]);
    let line = sv_report::not_run_this_time(&report, &reach, false, &langs).unwrap();
    assert_eq!(line.kinds.len(), 2, "{line:?}");
    assert_eq!(
        line.only_they_reach, 3,
        "V1.2.1, V3.3.1, and V8.2.1, not V1.3.1"
    );

    // The tools ran: only what needs the app is left.
    let line = sv_report::not_run_this_time(&report, &reach, true, &langs).unwrap();
    assert_eq!((line.kinds.len(), line.only_they_reach), (1, 2));

    // A requirement already checked is not counted as waiting on anything.
    let checked = vec![Verified::new(
        "probe.something",
        &["V1.2.1"],
        "the running app".to_owned(),
    )];
    let report = report_with(not_asked(), &checked);
    let line = sv_report::not_run_this_time(&report, &reach, true, &langs).unwrap();
    assert_eq!(line.only_they_reach, 1, "only V8.2.1 now");

    // Started, not signed in, tools run: only the signed-in checks are missing.
    let started = |signed_in| {
        Some(RunStatus::Started {
            image: "app".to_owned(),
            asked: 3,
            answered: 3,
            signed_in,
            tests: "not-declared".to_owned(),
            database_lost: None,
        })
    };
    let report = report_with(started(false), &[]);
    let line = sv_report::not_run_this_time(&report, &reach, true, &langs).unwrap();
    assert_eq!((line.kinds.len(), line.only_they_reach), (1, 1), "{line:?}");
    assert!(line.kinds[0].contains("signed-in"), "{line:?}");

    // Everything ran, or nobody recorded whether the app ran: nothing to say.
    let report = report_with(started(true), &[]);
    assert!(sv_report::not_run_this_time(&report, &reach, true, &langs).is_none());
    let report = report_with(None, &[]);
    assert!(sv_report::not_run_this_time(&report, &reach, true, &langs).is_none());

    // Shown in both short versions, after the counted list rather than inside it.
    let mut report = report_with(not_asked(), &[]);
    report.not_run_this_time = sv_report::not_run_this_time(&report, &reach, false, &langs);
    let markdown = sv_report::markdown::compliance(&report);
    let html = sv_report::html::page(&report);
    for rendered in [&markdown, &html] {
        assert!(
            rendered.contains("Not run this time: the running app")
                && rendered
                    .contains("3 of the requirements that apply can only be checked that way."),
            "{rendered}"
        );
        assert!(rendered.contains("Held to ASVS level 1"), "{rendered}");
    }
    assert!(
        !markdown.contains("- Not run this time") && !markdown.contains("- Held to"),
        "not a row of the counted list"
    );
}

/// Gap analysis 6.2: the short version says which level the app was held to, and what that leaves
/// out of its numbers.
#[test]
fn the_short_version_says_which_level_and_what_is_not_counted() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        out_of_level: vec!["V1.2.2".into(), "V1.2.3".into()],
        ..Default::default()
    };
    let report = build(inputs(&f, &buckets, vec![], &[]));
    assert_eq!(
        report.counts.out_of_level, 2,
        "the setup leaves two above level 1"
    );
    assert_eq!(
        sv_report::bluf::held_to(&report),
        "Held to ASVS level 1. Not in these numbers: 2 more requirements at levels 2 and 3."
    );
    let mut i = inputs(&f, &buckets, vec![], &[]);
    i.target_level = 2;
    assert!(
        sv_report::bluf::held_to(&build(i)).contains("at level 3."),
        "a level 2 app has only level 3 above it"
    );
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    assert_eq!(
        sv_report::bluf::held_to(&build(inputs(&f, &buckets, vec![], &[]))),
        "Held to ASVS level 1."
    );
}

// Backlog 226, part 2, item 17: credit rows that explain themselves. Rendering and JSON only.

#[test]
fn a_row_that_needs_attention_names_what_passed_as_well_and_why_it_does_not_count() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "config.something",
        &["V1.2.1"],
        "the files this check reads".to_owned(),
    )];
    let report = build(inputs(
        &f,
        &buckets,
        vec![finding("ast.sql", &["V1.2.1"])],
        &passed,
    ));
    let note = report.requirements[0].counting_note();
    assert!(
        note.contains("config.something") && note.contains("a finding outranks every credit"),
        "{note}"
    );
    let markdown = sv_report::markdown::compliance(&report);
    assert!(
        markdown.contains("a finding outranks every credit"),
        "not on the page"
    );
}

#[test]
fn a_false_alarm_set_aside_names_itself_where_it_kept_a_check_from_counting() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let passed = vec![Verified::new(
        "config.something",
        &["V1.2.1", "V1.3.1"],
        "the files this check reads".to_owned(),
    )];
    let mut i = inputs(&f, &buckets, vec![], &passed);
    i.set_aside = vec![sv_check::review::SetAside {
        finding: finding("ast.sql", &["V1.2.1"]),
        verdict: sv_check::review::FALSE_ALARM.to_owned(),
        why: "looked at it".to_owned(),
        by: "owner".to_owned(),
        on: "2026-09-27".to_owned(),
        sealed: sv_check::seal::Sealed::Here,
    }];
    let report = build(i);
    let row = |id: &str| report.requirements.iter().find(|r| r.id == id).unwrap();
    assert_eq!(row("V1.2.1").status, Status::NotVerified);
    assert_eq!(row("V1.2.1").withheld_by, ["ast.sql"]);
    assert!(
        row("V1.2.1")
            .counting_note()
            .contains("ast.sql was set aside here as a false alarm"),
        "{}",
        row("V1.2.1").counting_note()
    );
    // Nothing was set aside for the other, which is checked and says nothing more.
    assert!(row("V1.3.1").withheld_by.is_empty());
    assert_eq!(row("V1.3.1").counting_note(), "");
    let json = sv_report::json::to_value(&report);
    let row_json = json["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "V1.2.1")
        .unwrap();
    assert_eq!(row_json["withheld_by"], serde_json::json!(["ast.sql"]));
}

#[test]
fn report_json_says_whose_word_each_row_and_each_yes_rests_on() {
    let f = frameworks();
    let buckets = Buckets {
        applicable: vec!["V1.2.1".into(), "V1.3.1".into()],
        ..Default::default()
    };
    let owner = [Verified::new(
        "design.attested",
        &["V1.2.1"],
        "the owner said yes".to_owned(),
    )];
    let tool = [Verified::new(
        "design.stated",
        &["V1.3.1"],
        "the AI tool said yes".to_owned(),
    )];
    let verified = tiered(&[(&owner, Tier::Attested), (&tool, Tier::Stated)], &[]);
    let report = build(inputs(&f, &buckets, vec![], &verified));
    let json = sv_report::json::to_value(&report);
    let row = |id: &str| {
        json["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(row("V1.2.1")["whose_word"], "the owner");
    assert_eq!(row("V1.2.1")["attested_by"][0]["whose"], "the owner");
    assert_eq!(row("V1.3.1")["whose_word"], "the AI coding tool");
    assert_eq!(
        row("V1.3.1")["attested_by"][0]["whose"],
        "the AI coding tool"
    );
}

#[test]
fn an_outside_tools_finding_links_the_tools_own_page_about_its_rule() {
    // The tools' SARIF names a page for each rule, and the adapters dropped it until backlog 0378.
    let f = frameworks();
    let buckets = Buckets::default();
    let mut linked = finding("bandit.B105", &[]);
    linked.title = "A password written in the code".into();
    linked.help_uri =
        Some("https://bandit.readthedocs.io/en/1.9.4/plugins/b105.html?a=1&b=2".into());
    let report = build(inputs(
        &f,
        &buckets,
        vec![linked, finding("ast.sql", &[])],
        &[],
    ));
    let html = sv_report::html::page(&report);
    assert!(
        html.contains(&format!(
            "<a href=\"https://bandit.readthedocs.io/en/1.9.4/plugins/b105.html?a=1&amp;b=2\" rel=\"noopener noreferrer\">{}</a>.",
            sv_report::RULE_PAGE
        )),
        "{html}"
    );
    let security = sv_report::markdown::security(&report);
    assert!(
        security.contains(&format!(
            "[{}](https://bandit.readthedocs.io/en/1.9.4/plugins/b105.html?a=1&b=2)",
            sv_report::RULE_PAGE
        )),
        "{security}"
    );
    // Once each: the finding without a page is not given one.
    assert_eq!(html.matches(sv_report::RULE_PAGE).count(), 1, "{html}");
    assert_eq!(
        security.matches(sv_report::RULE_PAGE).count(),
        1,
        "{security}"
    );
    // And stackvet.sarif passes it on, for a code-scanning page to link.
    let sarif: serde_json::Value =
        serde_json::from_str(&sv_report::sarif::render(&report)).unwrap();
    let rules = sarif["runs"][0]["tool"]["driver"]["rules"]
        .as_array()
        .unwrap();
    let uri = |id: &str| rules.iter().find(|r| r["id"] == id).unwrap()["helpUri"].clone();
    assert_eq!(
        uri("bandit.B105"),
        "https://bandit.readthedocs.io/en/1.9.4/plugins/b105.html?a=1&b=2"
    );
    assert_eq!(uri("ast.sql"), serde_json::Value::Null);
}

#[test]
fn the_sarif_files_notes_are_notes_and_the_page_says_what_it_holds() {
    // Nine "warnings" in a file of no findings read to the owner as nine problems with the app (backlog 0408).
    let f = frameworks();
    let buckets = Buckets::default();
    let mut report = build(inputs(&f, &buckets, vec![finding("ast.sql", &[])], &[]));
    report.gaps.push(sv_report::Gap {
        what: "the running app".into(),
        why: "it was not started".into(),
        reason: sv_report::GapReason::NotAsked,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    });
    let sarif: serde_json::Value =
        serde_json::from_str(&sv_report::sarif::render(&report)).unwrap();
    let run = &sarif["runs"][0];
    let notes = run["invocations"][0]["toolExecutionNotifications"]
        .as_array()
        .unwrap();
    // The setup: there is a finding and a note, so the counts below are about something.
    let (findings, notes_n) = (run["results"].as_array().unwrap().len(), notes.len());
    assert!(findings >= 1 && notes_n >= 1, "{sarif}");
    for note in notes {
        assert_eq!(note["level"], "note", "{note}");
    }
    let said = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let expected = format!(
        "holds {}, and {} on what was not examined",
        said(findings, "finding", "findings"),
        said(notes_n, "note", "notes")
    );
    let html = sv_report::html::page(&report);
    assert!(
        html.contains(
            "<a href=\"stackvet.sarif\">stackvet.sarif</a> beside this report is for code editors"
        ),
        "{html}"
    );
    assert!(html.contains(&expected), "{expected}");
    let compliance = sv_report::markdown::compliance(&report);
    assert!(compliance.contains(&expected), "{expected}");
}
