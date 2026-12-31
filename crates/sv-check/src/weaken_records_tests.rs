//! What an answer about one record comes to once its page's check is gone (backlog 1089, ADR-192).

use super::*;

fn seen(page: Page, no_record_shown: bool) -> Seen {
    Seen {
        pages: [("/".to_owned(), Page::Opened), ("/note/1".to_owned(), page)].into(),
        no_record_shown: no_record_shown
            .then(|| "/note/1".to_owned())
            .into_iter()
            .collect(),
        tests: Tests::new(0, None),
    }
}

fn verdict(page: Page, no_record_shown: bool) -> Verdict {
    // As it is, the page and the one for a record that is not there both send a stranger away, so they read the same.
    let as_it_is = seen(Page::Refused, true);
    Before::of(as_it_is.clone(), as_it_is)
        .expect("two runs alike")
        .compare("/note/1", &seen(page, no_record_shown))
}

#[test]
fn a_page_that_opened_and_showed_nothing_of_the_record_is_not_called_open() {
    assert!(matches!(
        verdict(Page::Opened, false),
        Verdict::NoTestNoticed(WithoutIt::Opened)
    ));
    let nothing = verdict(Page::Opened, true);
    assert!(
        matches!(nothing, Verdict::CouldNotTell(Unclear::NoRecordShown)),
        "{nothing:?}"
    );
    let (short, said) = nothing.said("/note/1", None, &str::to_owned);
    assert_eq!(short, "could not tell");
    assert!(
        said.contains("it read the same for a record that sv made up"),
        "{said}"
    );
}

#[test]
fn no_such_page_is_not_taken_for_an_answer() {
    for status in [404, 410] {
        let missing = verdict(Page::Other(status), false);
        assert!(
            matches!(missing, Verdict::CouldNotTell(Unclear::NoSuchPage)),
            "{missing:?}"
        );
        let said = missing.said("/note/1", None, &str::to_owned).1;
        assert!(said.contains("that one may not be there"), "{said}");
    }
}
