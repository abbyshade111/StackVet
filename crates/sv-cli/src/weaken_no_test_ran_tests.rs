//! A test command that runs no test passes, and then no test notices anything (backlog 1097). `sv weaken` once told the
//! person that their tests miss a check when none had run.

use super::tests::{app, as_the_copy_says, weakened};
use crate::exit;
use sv_run::TestResult;

/// What `sv weaken` says of an app whose test command ends well and gives `report`, with `manifest` in its settings.
fn said(name: &str, manifest: &str, report: TestResult) -> (i32, String) {
    let dir = app(name, manifest);
    weakened(&dir, 5, &|plan, asked| {
        let mut outcome = crate::named_routes_tests::outcome(Vec::new());
        outcome.setup_values = [("CODE".to_owned(), "violet-4711".to_owned())].into();
        outcome.tests = Some(report.clone());
        let mut seen = super::seen(&outcome, asked)?;
        seen.pages = as_the_copy_says(plan, asked)?.pages;
        Ok(seen)
    })
}

/// Tests that end well, and say that there were many of them.
fn passing() -> TestResult {
    TestResult {
        exit_code: 0,
        output: "42 passed in 1.03s\n".to_owned(),
        report: None,
        report_note: None,
        report_empty: false,
        stopped_after: None,
        database_lost: None,
        not_started: None,
    }
}

const REPORTING: &str = "test = \"t\"\ntest-report = \"r\"\n";

/// Made to fool it: the command ends well, prints that 42 tests passed, and its report names none.
#[test]
fn a_report_that_names_no_passing_test_ends_it_whatever_the_command_printed() {
    let written = |text: &str| TestResult {
        report: Some(text.to_owned()),
        ..passing()
    };
    for (kind, report) in [
        (
            "nothing",
            TestResult {
                report_note: Some("the test runner wrote nothing to /sv-reports/r".to_owned()),
                report_empty: true,
                ..passing()
            },
        ),
        (
            "junit",
            written("<testsuites><testsuite name=\"s\" tests=\"0\"></testsuite></testsuites>"),
        ),
        ("tap", written("TAP version 13\n1..0\n")),
        ("jest", written("{\"testResults\": []}")),
        (
            "skipped",
            written("TAP version 13\nok 1 - a # SKIP\n1..1\n"),
        ),
    ] {
        let (status, said) = said(&format!("ran-none-{kind}"), REPORTING, report);
        assert_eq!(status, exit::NOT_ASSESSED, "{kind}: {said}");
        assert!(
            said.contains(
                "names no test that passed. Either no test ran, or every one was skipped"
            ),
            "{kind}: {said}"
        );
        assert!(
            !said.contains("no test noticed") && !said.contains("42"),
            "{kind}: {said}"
        );
    }
    // The control: one test named, and the pages get their answers.
    let (status, said) = said(
        "ran-one",
        REPORTING,
        written("TAP version 13\nok 1 - a\n1..1\n"),
    );
    assert_eq!(status, exit::CLEAN, "{said}");
    assert!(
        said.contains("Your tests passed both times (1 of them)."),
        "{said}"
    );
    assert!(
        !said.contains("cannot tell") && !said.contains("test-report"),
        "{said}"
    );
}

#[test]
fn with_no_report_to_go_by_each_result_says_that_maybe_no_test_ran_and_how_to_have_them_counted() {
    let key = ["AKIA", "Q7ZT", "X4MN", "8RWK", "2VBL"].concat();
    for (kind, manifest, report, why) in [
        (
            "unset",
            "test = \"t\"\n",
            TestResult {
                report_note: Some("stackvet.toml declares no test-report, so ...".to_owned()),
                ..passing()
            },
            "stackvet.toml names no report that it writes.",
        ),
        (
            "missing",
            REPORTING,
            TestResult {
                report_note: Some("the test runner wrote no report to /sv-reports/r".to_owned()),
                ..passing()
            },
            "the test runner wrote no report to /sv-reports/r.",
        ),
        (
            "unread",
            REPORTING,
            TestResult {
                report: Some(format!("TAP version violet-4711 {key}\nok 1\n1..1\n")),
                ..passing()
            },
            "the report it wrote could not be read: TAP version [",
        ),
    ] {
        let (status, said) = said(&format!("ran-unknown-{kind}"), manifest, report);
        assert_eq!(status, exit::CLEAN, "{kind}: {said}");
        assert!(
            said.contains("or whether it ran any") && said.contains(why),
            "{kind}: {said}"
        );
        assert!(!said.contains("Your tests passed"), "{kind}: {said}");
        let results = said.matches(": no test noticed.\n").count();
        assert_eq!(
            (
                results,
                said.matches("sv cannot tell whether it ran any test. If it did, a later change")
                    .count()
            ),
            (3, 3),
            "{kind}: {said}"
        );
        assert_eq!(said.matches("`test-report` under").count(), 1, "{kind}");
        assert!(
            !said.contains(&key) && !said.contains("violet-4711"),
            "{kind}: {said}"
        );
    }
}

/// Backlog 0923: a run that could not start the tests must not read as tests that noticed a taken-out control.
#[test]
fn tests_that_could_not_be_started_end_it_and_it_says_why() {
    for exit_code in [-1, 0, 1] {
        let (status, said) = said(
            "ran-not-started",
            REPORTING,
            TestResult {
                exit_code,
                not_started: Some(sv_run::NotStarted::AppStopped(
                    "the app's container had stopped before them".to_owned(),
                )),
                ..passing()
            },
        );
        assert_eq!(status, exit::NOT_ASSESSED, "{said}");
        assert!(
            said.contains("your tests could not be started: the app's container had stopped"),
            "{said}"
        );
    }
}

/// What `sv weaken` says of an app that runs with every check in place, and with one taken out has its tests not started
/// for `why`.
fn not_started_without_a_check(name: &str, why: sv_run::NotStarted) -> String {
    let dir = app(name, "test = \"t\"\n");
    weakened(&dir, 1, &|plan, asked| {
        let code = std::fs::read_to_string(plan.app_dir.join("app.py")).unwrap();
        if code.matches("@login_required").count() < 3 {
            let mut outcome = crate::named_routes_tests::outcome(Vec::new());
            outcome.tests = Some(TestResult {
                exit_code: -1,
                not_started: Some(why.clone()),
                ..passing()
            });
            return super::seen(&outcome, asked);
        }
        as_the_copy_says(plan, asked)
    })
    .1
}

#[test]
fn a_check_whose_loss_stops_the_app_is_told_from_a_copy_that_could_not_be_tried() {
    let words = || "the words of it".to_owned();
    let stopped =
        not_started_without_a_check("loss-stops", sv_run::NotStarted::AppStopped(words()));
    assert!(stopped.contains(": could not tell.\n"), "{stopped}");
    assert!(
        stopped.contains("the app stopped answering altogether"),
        "{stopped}"
    );
    let not_asked =
        not_started_without_a_check("loss-not-asked", sv_run::NotStarted::CouldNotAsk(words()));
    assert!(not_asked.contains(": could not tell.\n"), "{not_asked}");
    assert!(
        not_asked.contains("could not be tried: your tests could not be started: the words of it"),
        "{not_asked}"
    );
    assert!(!not_asked.contains("the app stopped"), "{not_asked}");
}
