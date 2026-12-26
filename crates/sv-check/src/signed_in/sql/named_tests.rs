//! Backlog 0935: one finding for each place a value was changed, and until 26 December 2026 all of them had one
//! title, and so one review fingerprint.

use super::super::fake_app::*;
use super::tests::{plain, sql_findings, sql_users};

#[test]
fn each_place_a_value_reaches_a_query_has_a_title_of_its_own_without_the_records_number() {
    let (o, _) = plain(
        Flaws {
            sql_in_record: true,
            sql_in_search: true,
            ..Default::default()
        },
        &sql_users(),
    );
    let found = sql_findings(&o);
    crate::test_support::one_verdict_each(&found, 3);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    // The record's own number, which a later run may not see again, is in the description and not the title.
    assert_eq!(
        titles,
        [
            "A value in a web address is read into a database query: the last part of an address under `/notes/`",
            "A value in a web address is read into a database query: `q` in `/search`",
            "A value in a web address is read into a database query: `id` in `/note`",
        ]
    );
    assert!(
        found[0].description.contains("the last part of /notes/"),
        "{}",
        found[0].description
    );
}
