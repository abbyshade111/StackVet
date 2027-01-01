//! What one start against two others is said to show, and what must not be taken for a test noticing, or for none.

use super::{Before, NoBefore, Page, Seen, Tests, Unclear, Verdict, WithoutIt};
use crate::junit::TestCase;

const PASS: u8 = 0;
const FAIL: u8 = 1;
const SKIP: u8 = 2;

fn seen(pages: &[(&str, Page)], exit_code: i32, cases: Option<&[(&str, u8)]>) -> Seen {
    let cases: Option<Vec<TestCase>> = cases.map(|cases| {
        cases
            .iter()
            .map(|(name, went)| TestCase {
                name: (*name).to_owned(),
                classname: String::new(),
                passed: *went == PASS,
                skipped: *went == SKIP,
            })
            .collect()
    });
    Seen {
        pages: pages
            .iter()
            .map(|(address, page)| ((*address).to_owned(), page.clone()))
            .collect(),
        no_record_shown: Default::default(),
        tests: Tests::new(exit_code, cases.as_deref()),
    }
}

const ALL: &[(&str, u8)] = &[("a", PASS), ("b", PASS), ("c", PASS), ("left out", SKIP)];

fn usual() -> Vec<(&'static str, Page)> {
    vec![
        ("/", Page::Opened),
        ("/notes", Page::Refused),
        ("/other", Page::Refused),
    ]
}

fn before() -> Before {
    let one = seen(&usual(), 0, Some(ALL));
    Before::of(one.clone(), one).expect("two runs alike")
}

/// The usual pages, with `/notes` answered as `page`.
fn notes(page: Page) -> Vec<(&'static str, Page)> {
    let mut pages = usual();
    pages[1].1 = page;
    pages
}

#[test]
fn a_test_that_fails_once_the_page_opens_has_noticed() {
    let failed = [("a", PASS), ("b", FAIL), ("c", PASS), ("left out", SKIP)];
    for (page, how) in [
        (Page::Opened, WithoutIt::Opened),
        (Page::Crashed, WithoutIt::Crashed),
    ] {
        let after = seen(&notes(page.clone()), 1, Some(&failed));
        assert_eq!(
            before().compare("/notes", &after),
            Verdict::Noticed(how.clone(), vec!["b".to_owned()])
        );
        let after = seen(&notes(page), 0, Some(ALL));
        assert_eq!(
            before().compare("/notes", &after),
            Verdict::NoTestNoticed(how)
        );
    }
}

#[test]
fn a_page_still_refused_or_answered_otherwise_tells_nothing_whatever_the_tests_did() {
    for (page, why) in [
        (Page::Refused, Unclear::StillRefused),
        (Page::Other(404), Unclear::NoSuchPage),
        (Page::Other(405), Unclear::AnsweredOtherwise),
        (Page::Silent, Unclear::AnsweredOtherwise),
    ] {
        for (exit, cases) in [(0, ALL), (1, &[("a", FAIL), ("b", PASS), ("c", PASS)][..])] {
            let after = seen(&notes(page.clone()), exit, Some(cases));
            assert_eq!(
                before().compare("/notes", &after),
                Verdict::CouldNotTell(why.clone())
            );
        }
    }
}

#[test]
fn a_removal_that_changes_other_pages_too_is_not_a_test_noticing() {
    let failed = [("a", PASS), ("b", FAIL), ("c", PASS)];
    for broken in ["/", "/other"] {
        let mut pages = notes(Page::Crashed);
        pages.iter_mut().find(|(a, _)| *a == broken).unwrap().1 = Page::Crashed;
        assert_eq!(
            before().compare("/notes", &seen(&pages, 1, Some(&failed))),
            Verdict::CouldNotTell(Unclear::OthersChanged(1)),
            "{broken}"
        );
    }
}

#[test]
fn every_test_failing_or_fewer_running_is_the_app_breaking() {
    let compare = |exit, cases: &[(&str, u8)]| {
        before().compare("/notes", &seen(&notes(Page::Opened), exit, Some(cases)))
    };
    assert_eq!(
        compare(1, &[("a", FAIL), ("b", FAIL), ("c", FAIL)]),
        Verdict::CouldNotTell(Unclear::EveryTestFailed(3))
    );
    for cases in [
        &[("a", FAIL), ("b", PASS)][..],
        &[("a", FAIL), ("b", PASS), ("c", SKIP)],
        &[("a", PASS), ("b", PASS)],
    ] {
        assert_eq!(
            compare(i32::from(cases[0].1 == FAIL), cases),
            Verdict::CouldNotTell(Unclear::FewerTests)
        );
    }
    // No report where there was one before.
    assert_eq!(
        before().compare("/notes", &seen(&notes(Page::Opened), 1, None)),
        Verdict::CouldNotTell(Unclear::FewerTests)
    );
}

#[test]
fn a_report_and_an_exit_status_that_disagree_tell_nothing() {
    for (exit, cases) in [(1, ALL), (0, &[("a", FAIL), ("b", PASS), ("c", PASS)][..])] {
        assert_eq!(
            before().compare("/notes", &seen(&notes(Page::Opened), exit, Some(cases))),
            Verdict::CouldNotTell(Unclear::ReportDisagrees)
        );
    }
}

#[test]
fn without_a_report_the_exit_status_says_so_much_and_no_name() {
    let one = seen(&usual(), 0, None);
    let before = Before::of(one.clone(), one).unwrap();
    assert_eq!(before.passed(), None);
    assert_eq!(
        before.compare("/notes", &seen(&notes(Page::Opened), 1, None)),
        Verdict::Noticed(WithoutIt::Opened, Vec::new())
    );
    assert_eq!(
        before.compare("/notes", &seen(&notes(Page::Opened), 0, None)),
        Verdict::NoTestNoticed(WithoutIt::Opened)
    );
}

#[test]
fn tests_that_fail_differ_or_never_pass_on_the_unchanged_copy_stop_it() {
    let of = |first: Seen, second: Seen| Before::of(first, second).unwrap_err();
    let good = seen(&usual(), 0, Some(ALL));
    let bad = seen(&usual(), 1, Some(&[("a", FAIL), ("b", PASS), ("c", PASS)]));
    let failing = NoBefore::Failing {
        names: vec!["a".to_owned()],
        last_lines: Vec::new(),
    };
    assert_eq!(of(bad.clone(), good.clone()), failing);
    assert_eq!(of(good.clone(), bad), failing);
    assert_eq!(
        of(good.clone(), seen(&usual(), 2, None)),
        NoBefore::Failing {
            names: Vec::new(),
            last_lines: Vec::new(),
        }
    );
    assert_eq!(
        of(good.clone(), seen(&usual(), 0, Some(&ALL[..2]))),
        NoBefore::Differed
    );
    assert_eq!(of(good, seen(&usual(), 0, None)), NoBefore::Differed);
    let none = seen(&usual(), 0, Some(&[("a", SKIP)]));
    assert_eq!(of(none.clone(), none), NoBefore::NonePassed);
}

#[test]
fn a_page_answered_two_ways_before_is_neither_tried_nor_held_against_another() {
    let first = seen(&usual(), 0, Some(ALL));
    let mut second = first.clone();
    second.pages.insert("/other".to_owned(), Page::Crashed);
    let before = Before::of(first, second).unwrap();
    assert_eq!(before.page("/other"), None);
    let mut pages = notes(Page::Opened);
    pages[2].1 = Page::Silent;
    let after = seen(&pages, 0, Some(ALL));
    assert_eq!(
        before.compare("/notes", &after),
        Verdict::NoTestNoticed(WithoutIt::Opened)
    );
    assert_eq!(
        before.compare("/other", &after),
        Verdict::CouldNotTell(Unclear::NotRefusedBefore)
    );
}

#[test]
fn one_failure_among_cases_of_one_name_is_a_failure() {
    let both = seen(&[], 1, Some(&[("a", PASS), ("a", FAIL), ("a", PASS)]));
    assert!(both.tests.passed().is_empty());
}

#[test]
fn a_page_is_read_by_its_status_and_a_box_for_a_password_is_a_refusal() {
    let page = |status, body: &str| {
        Page::of(Some(&crate::probes::ProbeResponse {
            id: String::new(),
            status,
            headers: vec![("location".to_owned(), "/login".to_owned())],
            body: body.to_owned(),
        }))
    };
    assert_eq!(page(200, "<p>notes"), Page::Opened);
    assert_eq!(page(200, "<input type=\"password\">"), Page::Refused);
    for refused in [302, 401, 403] {
        assert_eq!(page(refused, ""), Page::Refused);
    }
    assert_eq!(page(500, ""), Page::Crashed);
    assert_eq!(page(404, ""), Page::Other(404));
    assert_eq!(page(429, ""), Page::Other(429));
    assert_eq!(Page::of(None), Page::Silent);
}

#[test]
fn what_is_said_names_the_page_and_never_calls_it_well_tested() {
    let clean = |s: &str| s.to_owned();
    let (short, rest) =
        Verdict::Noticed(WithoutIt::Opened, vec!["t".to_owned()]).said("/notes", Some(3), &clean);
    assert_eq!(short, "a test failed");
    assert_eq!(
        rest,
        "With the sign-in check gone, anybody could open this page, and your test \"t\" failed."
    );
    let (short, rest) = Verdict::NoTestNoticed(WithoutIt::Crashed).said("/export", Some(3), &clean);
    assert_eq!(short, "no test noticed");
    assert!(
        rest.contains(
            "crashed instead of asking for a sign-in, and all 3 of your tests still passed."
        ),
        "{rest}"
    );
    assert!(
        rest.contains("Nothing was shown to a stranger") && rest.contains("opens /export without"),
        "{rest}"
    );
    // With nobody knowing whether a test ran, nothing is said of the tests but that (backlog 1097).
    let (_, rest) = Verdict::NoTestNoticed(WithoutIt::Crashed).said("/export", None, &clean);
    assert!(
        rest.contains("your test command still passed. sv cannot tell whether it ran any test. Nothing was shown to a stranger. If it did")
            && !rest.contains("no test protects"),
        "{rest}"
    );
}

#[test]
fn the_last_lines_the_tests_printed_are_kept_when_they_did_not_pass() {
    let printed = Tests::new(1, None).that_printed("first\nsecond\n\n  third  \nfourth\n\n");
    assert_eq!(printed.last_lines, ["second", "third", "fourth"]);
    let seen = Seen {
        tests: printed,
        ..Seen::default()
    };
    let Err(NoBefore::Failing { names, last_lines }) = Before::of(seen.clone(), seen) else {
        panic!("tests that ended with 1 did not pass");
    };
    assert!(names.is_empty());
    assert_eq!(last_lines, ["second", "third", "fourth"]);
}
