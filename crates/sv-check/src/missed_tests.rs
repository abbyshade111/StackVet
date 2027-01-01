//! Backlog 0876: a file a check meant to read and could not is kept with why, so the check can say so; a file that
//! is not text is not kept, since it held nothing to read.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};
use sv_scan::files::Listing;

fn entry_of(listing: &Listing, name: &str) -> Entry {
    listing
        .app_files()
        .find(|f| f.relative == name)
        .unwrap_or_else(|| panic!("{name} is in the listing"))
        .clone()
}

#[test]
fn a_file_that_is_read_comes_back_and_nothing_is_kept() {
    let dir = scratch("");
    std::fs::write(dir.join("a.sql"), "select 1;\n").unwrap();
    let listing = Listing::of(&dir);
    let mut missed = Missed::default();
    assert_eq!(
        missed.text(&entry_of(&listing, "a.sql")).as_deref(),
        Some("select 1;\n")
    );
    assert!(missed.is_empty());
    assert_eq!(missed.named(), "");
}

#[test]
fn a_file_too_large_or_gone_is_kept_with_why_and_one_that_is_not_text_is_not() {
    let dir = scratch("");
    std::fs::write(dir.join("big.sql"), past_the_whole_read("", "-- a row\n")).unwrap();
    std::fs::write(dir.join("gone.txt"), "here when listed\n").unwrap();
    std::fs::write(dir.join("picture.bin"), [1u8, 0, 2, 0, 0, 3, 0, 4, 0, 0, 5]).unwrap();
    let listing = Listing::of(&dir);
    std::fs::remove_file(dir.join("gone.txt")).unwrap();

    let mut missed = Missed::default();
    for name in ["big.sql", "gone.txt", "picture.bin"] {
        assert_eq!(missed.text(&entry_of(&listing, name)), None, "{name}");
    }
    assert_eq!(
        missed.named(),
        "`big.sql` (larger than 2 MB) and `gone.txt` (it could not be read)"
    );
}

#[test]
fn the_sentence_names_three_files_and_counts_the_rest() {
    let of = |n: usize| {
        Missed(
            ["a", "b", "c", "d", "e"]
                .iter()
                .take(n)
                .map(|f| ((*f).to_owned(), "why"))
                .collect(),
        )
        .named()
    };
    assert_eq!(of(1), "`a` (why)");
    assert_eq!(of(2), "`a` (why) and `b` (why)");
    assert_eq!(of(3), "`a` (why), `b` (why), and `c` (why)");
    assert_eq!(of(4), "`a` (why), `b` (why), `c` (why), and 1 more file");
    assert_eq!(of(5), "`a` (why), `b` (why), `c` (why), and 2 more files");
}

#[test]
fn a_line_is_added_only_when_a_file_was_missed() {
    let mut report = ConfigReport::default();
    assert!(!Missed::default().say(&mut report, "config.x", "nothing is known"));
    assert!(report.not_assessed.is_empty());

    let missed = Missed(vec![("a.sql".to_owned(), "larger than 2 MB")]);
    assert!(missed.say(&mut report, "config.x", "its tables are not known"));
    assert_eq!(
        report.not_assessed[..],
        [(
            "config.x".to_owned(),
            "`sv` could not read `a.sql` (larger than 2 MB), so its tables are not known."
                .to_owned()
        )]
    );
    assert!(report.passed.is_empty() && report.findings.is_empty());
}
