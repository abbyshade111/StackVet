//! What a check on a group of pages shows when it is gone, and an app that an error stopped (backlog 1075, ADR-190).

use super::{Before, OfAGroup, Page, Seen, Tests, Unclear, Verdict, WithoutIt};
use crate::junit::TestCase;

const HELD: &str = "a needs a sign-in";

fn seen(pages: &[(&str, Page)], failed: &[&str]) -> Seen {
    let cases: Vec<TestCase> = [HELD, "adds", "subtracts"]
        .iter()
        .map(|name| TestCase {
            name: (*name).to_owned(),
            classname: String::new(),
            passed: !failed.contains(name),
            skipped: false,
        })
        .collect();
    Seen {
        pages: pages
            .iter()
            .map(|(address, page)| ((*address).to_owned(), page.clone()))
            .collect(),
        tests: Tests::new(i32::from(!failed.is_empty()), Some(&cases)),
        ..Seen::default()
    }
}

const AS_IT_IS: &[(&str, Page)] = &[
    ("/health", Page::Opened),
    ("/g/a", Page::Refused),
    ("/g/b", Page::Refused),
    ("/g/c", Page::Refused),
    ("/g/open", Page::Opened),
    ("/other", Page::Refused),
];

/// The group is every page under `/g`. `changed` is what differs once its check is gone.
fn compared(changed: &[(&str, Page)], failed: &[&str]) -> Verdict {
    let before = Before::of(seen(AS_IT_IS, &[]), seen(AS_IT_IS, &[])).unwrap();
    let mut after = seen(AS_IT_IS, failed);
    for (address, page) in changed {
        assert!(after.pages.contains_key(*address), "{address}");
        after.pages.insert((*address).to_owned(), page.clone());
    }
    let group: Vec<(String, String)> = ["/g/a", "/g/b", "/g/c", "/g/open"]
        .iter()
        .map(|p| ((*p).to_owned(), (*p).to_owned()))
        .collect();
    before.compare_group(&group, &after)
}

#[test]
fn the_pages_of_the_group_may_change_and_each_is_counted() {
    let changed = [("/g/a", Page::Opened), ("/g/b", Page::Crashed)];
    let group = OfAGroup {
        asked: 3,
        opened: vec!["/g/a".to_owned()],
        crashed: vec!["/g/b".to_owned()],
        refused: 1,
    };
    assert_eq!(
        compared(&changed, &[]),
        Verdict::NoTestNoticed(WithoutIt::Group(group.clone()))
    );
    let noticed = compared(&changed, &[HELD]);
    assert_eq!(
        noticed,
        Verdict::Noticed(WithoutIt::Group(group), vec![HELD.to_owned()])
    );
    let (short, rest) = compared(&changed, &[]).said("Pages under /g", Some(3), &str::to_owned);
    assert_eq!(short, "no test noticed");
    for part in [
        "sv asked for 3 of them",
        "anybody could open 1 page (/g/a)",
        "1 page crashed",
        "1 page still turned a stranger away",
        "all 3 of your tests still passed",
        "Write a test that opens /g/a without signing in",
    ] {
        assert!(rest.contains(part), "{part}: {rest}");
    }
    assert!(!rest.contains("Nothing was shown"), "{rest}");
}

#[test]
fn a_page_outside_the_group_or_one_that_was_open_may_not_change() {
    for other in [
        ("/other", Page::Opened),
        ("/health", Page::Crashed),
        ("/g/open", Page::Crashed),
        ("/g/open", Page::Refused),
    ] {
        assert_eq!(
            compared(&[("/g/a", Page::Opened), other.clone()], &[HELD]),
            Verdict::CouldNotTell(Unclear::OthersChanged(1)),
            "{other:?}"
        );
    }
}

#[test]
fn a_group_of_which_nothing_opened_or_crashed_says_nothing_of_the_tests() {
    assert_eq!(
        compared(&[], &[HELD]),
        Verdict::CouldNotTell(Unclear::NoneOfTheGroup(3))
    );
    // No such page is no page shown.
    assert_eq!(
        compared(&[("/g/a", Page::Other(404))], &[]),
        Verdict::CouldNotTell(Unclear::NoneOfTheGroup(3))
    );
}

#[test]
fn a_page_that_read_the_same_for_a_made_up_record_did_not_open() {
    let before = Before::of(seen(AS_IT_IS, &[]), seen(AS_IT_IS, &[])).unwrap();
    let mut after = seen(AS_IT_IS, &[]);
    after.pages.insert("/g/a".to_owned(), Page::Opened);
    after.no_record_shown.insert("/g/a".to_owned());
    assert_eq!(
        before.compare_group(&[("/g/a".to_owned(), "/g/a".to_owned())], &after),
        Verdict::CouldNotTell(Unclear::NoneOfTheGroup(1))
    );
}

#[test]
fn an_app_that_stopped_is_not_a_test_that_noticed() {
    // The page opened, and an error after that ended the program: the tests could not start, which looks like failing.
    let down = [("/g/a", Page::Opened), ("/health", Page::Silent)];
    let stopped = Verdict::CouldNotTell(Unclear::Stopped);
    assert_eq!(compared(&down, &[HELD]), stopped);
    // A page of the group with no answer is one too.
    let silent = [("/g/a", Page::Opened), ("/g/b", Page::Silent)];
    assert_eq!(compared(&silent, &[HELD]), stopped);
    let before = Before::of(seen(AS_IT_IS, &[]), seen(AS_IT_IS, &[])).unwrap();
    for page in [Page::Opened, Page::Silent] {
        let mut after = seen(AS_IT_IS, &[HELD]);
        after.pages.insert("/other".to_owned(), page.clone());
        after.pages.insert("/health".to_owned(), Page::Silent);
        assert_eq!(before.compare("/other", &after), stopped, "{page:?}");
    }
}
