//! A test command that ends well and the report it wrote (backlog 1100). `sv report` once counted every test in the code
//! that names a requirement as soon as the command ended with 0, and never opened the report: one that was skipped, a file
//! the command never ran, and a command that runs nothing all counted.

use super::own_tests::own_tests;
use super::own_tests_tests::result;
use super::*;

/// Four tests that each name a requirement: in the name, in a comment above, in the docstring, and in another file.
const MAIN: &str = "def test_V1_2_1_bound():\n    pass\n\n# covers V1.2.4\ndef test_above():\n    pass\n\ndef test_inside():\n    \"\"\"V1.2.5 in words\"\"\"\n    pass\n";
const NEVER_RUN: &str = "def test_V1_2_2_never_run():\n    pass\n";

struct Said {
    examined: sv_report::Examined,
    credited: Vec<(String, String)>,
    gaps: Vec<sv_report::Gap>,
}

fn said(name: &str, result: sv_run::TestResult) -> Said {
    let loaded = Loaded::load().unwrap();
    let dir = sv_frameworks::scratch::Scratch::new(format!("sv-tests-report-{name}"));
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("tests/test_main.py"), MAIN).unwrap();
    std::fs::write(dir.join("tests/test_other.py"), NEVER_RUN).unwrap();
    let listing = sv_scan::files::Listing::of(&dir);
    let (mut findings, mut gaps) = (Vec::new(), Vec::new());
    let (examined, _, verified) = own_tests(
        &Some(result),
        &listing,
        &loaded.frameworks,
        loaded.secret_rules,
        &mut findings,
        &mut gaps,
    );
    let mut credited: Vec<(String, String)> = verified
        .iter()
        .flat_map(|v| {
            v.requirement_ids
                .iter()
                .map(|id| (id.clone(), v.scope.clone()))
        })
        .collect();
    credited.sort();
    Said {
        examined,
        credited,
        gaps,
    }
}

fn ids(said: &Said) -> Vec<&str> {
    said.credited.iter().map(|(id, _)| id.as_str()).collect()
}

/// What pytest writes, with `cases` as each name and whether it was skipped.
fn junit(cases: &[(&str, bool)]) -> String {
    let cases: String = cases
        .iter()
        .map(|(name, skipped)| {
            let inside = if *skipped { "<skipped/>" } else { "" };
            let file = if *name == "test_V1_2_2_never_run" {
                "test_other"
            } else {
                "test_main"
            };
            format!("<testcase classname=\"tests.{file}\" name=\"{name}\">{inside}</testcase>")
        })
        .collect();
    format!("<testsuites><testsuite name=\"pytest\">{cases}</testsuite></testsuites>")
}

#[test]
fn only_the_tests_the_report_says_passed_count_and_the_rest_are_said() {
    let all = said(
        "some",
        sv_run::TestResult {
            report: Some(junit(&[
                ("test_V1_2_1_bound", false),
                ("test_above", false),
                ("test_inside", true),
            ])),
            ..result(0, false)
        },
    );
    assert_eq!(ids(&all), ["V1.2.1", "V1.2.4"]);
    for (id, scope) in &all.credited {
        assert!(
            scope.ends_with("which the test runner reported as passing"),
            "{id}: {scope}"
        );
    }
    assert_eq!(all.examined, sv_report::Examined::ran("tests."));
    let [gap] = &all.gaps[..] else {
        panic!("{:?}", all.gaps)
    };
    assert_eq!(gap.requirements, ["V1.2.2", "V1.2.5"]);
    assert!(
        gap.why
            .contains("Skipped, or not passed: tests/test_main.py:9 (V1.2.5).")
            && gap
                .why
                .contains("Not found in the report: tests/test_other.py:1 (V1.2.2)."),
        "{}",
        gap.why
    );
}

#[test]
fn when_the_report_names_every_test_all_count_and_nothing_is_left_to_say() {
    let every = said(
        "every",
        sv_run::TestResult {
            report: Some(junit(&[
                ("test_V1_2_1_bound", false),
                ("test_above", false),
                ("test_inside", false),
                ("test_V1_2_2_never_run", false),
            ])),
            ..result(0, false)
        },
    );
    assert_eq!(ids(&every), ["V1.2.1", "V1.2.2", "V1.2.4", "V1.2.5"]);
    assert!(every.gaps.is_empty(), "{:?}", every.gaps);
}

/// Made to fool it: the command ends well, prints that tests passed, and its report names none that did.
#[test]
fn a_report_that_names_no_passing_test_credits_nothing_whatever_was_printed() {
    for (kind, report, empty) in [
        ("nothing", None, true),
        ("no-cases", Some(junit(&[])), false),
        (
            "skipped",
            Some(junit(&[("test_V1_2_1_bound", true), ("test_above", true)])),
            false,
        ),
    ] {
        let none = said(
            kind,
            sv_run::TestResult {
                output: "42 passed in 1.03s\n".to_owned(),
                report,
                report_empty: empty,
                ..result(0, false)
            },
        );
        assert!(none.credited.is_empty(), "{kind}: {:?}", none.credited);
        assert_eq!(
            none.examined.state,
            sv_report::ExaminedState::NotRun,
            "{kind}"
        );
        let [gap] = &none.gaps[..] else {
            panic!("{kind}: {:?}", none.gaps)
        };
        assert!(
            gap.why
                .contains("either no test ran, or every one was skipped"),
            "{kind}: {}",
            gap.why
        );
    }
}

/// The owner's choice of 1 January 2027: tests that leave nothing to check against still count, with a note.
#[test]
fn with_no_report_to_go_by_they_count_and_each_says_that_nobody_knows_whether_it_ran() {
    let key = ["AKIA", "Q7ZT", "X4MN", "8RWK", "2VBL"].concat();
    for (kind, report, note, why) in [
        (
            "undeclared",
            None,
            Some(sv_run::NO_REPORT_DECLARED.to_owned()),
            "and stackvet.toml names no report that it writes.",
        ),
        (
            "missing",
            None,
            Some("the test runner wrote no report to /sv-reports/r".to_owned()),
            "and the test runner wrote no report to /sv-reports/r.",
        ),
        (
            "unread",
            Some(format!("TAP version {key}\nok 1\n1..1\n")),
            None,
            "and the report it wrote could not be read: TAP version ",
        ),
    ] {
        let counted = said(
            kind,
            sv_run::TestResult {
                report,
                report_note: note,
                ..result(0, false)
            },
        );
        assert_eq!(
            ids(&counted),
            ["V1.2.1", "V1.2.2", "V1.2.4", "V1.2.5"],
            "{kind}"
        );
        for (id, scope) in &counted.credited {
            assert!(
                scope.ends_with("with no report to say whether this test ran"),
                "{kind} {id}: {scope}"
            );
        }
        let [gap] = &counted.gaps[..] else {
            panic!("{kind}: {:?}", counted.gaps)
        };
        assert!(
            gap.why.contains(why)
                && gap
                    .why
                    .contains("the 4 requirements its tests name still count as tested by them"),
            "{kind}: {}",
            gap.why
        );
        assert!(!gap.why.contains(&key), "{kind}: {}", gap.why);
    }
}

#[test]
fn a_suite_that_failed_still_counts_what_its_report_says_passed() {
    let failed = said(
        "failed",
        sv_run::TestResult {
            report: Some(junit(&[("test_above", false), ("test_inside", true)])),
            ..result(1, false)
        },
    );
    // `test_above` is named in the comment on the line over it, which a failed suite's report was once not matched by.
    assert_eq!(ids(&failed), ["V1.2.4"]);
    assert_eq!(failed.gaps.len(), 1, "{:?}", failed.gaps);
}

/// Made to fool it: a test that never ran, under a name that a test in another file has.
#[test]
fn a_test_that_never_ran_is_not_counted_by_one_of_its_name_elsewhere() {
    let loaded = Loaded::load().unwrap();
    let dir = sv_frameworks::scratch::Scratch::new("sv-tests-report-same-name");
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    for (file, id) in [("test_main", "V1.2.1"), ("test_other", "V1.2.2")] {
        let code = format!("# covers {id}\ndef test_works():\n    pass\n");
        std::fs::write(dir.join(format!("tests/{file}.py")), code).unwrap();
    }
    let (_, _, verified) = own_tests(
        &Some(sv_run::TestResult {
            report: Some(junit(&[("test_works", false)])),
            ..result(0, false)
        }),
        &sv_scan::files::Listing::of(&dir),
        &loaded.frameworks,
        loaded.secret_rules,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    let ids: Vec<&String> = verified.iter().flat_map(|v| &v.requirement_ids).collect();
    assert_eq!(ids, ["V1.2.1"]);
}
