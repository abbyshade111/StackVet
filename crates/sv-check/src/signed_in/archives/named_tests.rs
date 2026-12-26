//! Backlog 0935: one finding for each archive that went over a limit, and until 26 December 2026 all of them had one
//! title, and so one review fingerprint.

use super::super::fake_app::*;
use super::tests::stated;
use super::*;

#[test]
fn each_archive_over_a_limit_has_a_title_of_its_own() {
    let o = run_against(
        Flaws {
            archive_size_unchecked: true,
            ..Default::default()
        },
        &stated(),
    );
    let found: Vec<&Finding> = o
        .findings
        .iter()
        .filter(|f| f.rule_id == ARCHIVE_UNCHECKED.rule_id)
        .collect();
    crate::test_support::one_verdict_each(&found, 3);
    let mut said: Vec<&str> = found
        .iter()
        .map(|f| f.title.split_once(": ").map_or("", |(_, what)| what))
        .collect();
    said.sort_unstable();
    assert_eq!(
        said,
        [
            "a gzip unpacking to more than the stated most",
            "a zip saying it unpacks to less than it does",
            "a zip unpacking to more than the stated most",
        ]
    );
}
