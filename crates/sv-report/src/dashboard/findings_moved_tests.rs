//! What happened to the findings while the app was built, as the dashboard shows it (backlog 0763; ADR-086, decision
//! 4, and its Later entry of 10 December 2026): the three counts the report kept, in its own words, never "fixed" alone,
//! and nothing for a report that kept none.

use super::*;

/// A report's text with `build_loop` as given.
fn report(build_loop: serde_json::Value) -> String {
    serde_json::json!({
        "app_name": "Shop",
        "target_level": 1,
        "sv": { "version": "0.1.0" },
        "run_record": { "started": "2026-12-10T12:00:00Z" },
        "counts": {},
        "findings": [],
        "requirements": [],
        "build_loop": build_loop,
    })
    .to_string()
}

fn moved(no_longer_found: usize, set_aside: usize, new: usize) -> crate::build_loop::FindingsMoved {
    crate::build_loop::FindingsMoved {
        no_longer_found,
        set_aside,
        new,
    }
}

#[test]
fn the_reader_takes_the_three_counts_the_report_kept_and_nothing_else() {
    let read_one = |b| read(&report(b)).expect("the report reads");
    let kept = read_one(serde_json::json!({
        "calls": 4,
        "findings_moved": { "no_longer_found": 3, "set_aside": 1, "new": 2 },
    }));
    assert_eq!(kept.moved, Some(moved(3, 1, 2)));
    // One check, or a report from before the counts were kept, or no build loop: nothing.
    assert_eq!(read_one(serde_json::json!({ "calls": 1 })).moved, None);
    assert_eq!(read_one(serde_json::Value::Null).moved, None);
    // Something that is not the three counts is not guessed at.
    assert_eq!(
        read_one(serde_json::json!({ "findings_moved": { "fixed": 3 } })).moved,
        None
    );
}

#[test]
fn the_section_gives_each_count_in_the_reports_words_and_never_says_fixed_alone() {
    let section = moved_section(Some(&moved(3, 1, 2)));
    assert!(
        section.contains("<h3>What happened to the findings while it was built</h3>"),
        "{section}"
    );
    assert!(
        section.contains(
            "<li>3 no longer found: fixed, or no longer reached by the check (the record cannot tell which of these)</li>"
        ),
        "{section}"
    );
    assert!(
        section.contains("<li>1 set aside by a person as a false alarm</li>"),
        "{section}"
    );
    assert!(section.contains("<li>2 new</li>"), "{section}");
    // "fixed" only ever beside "or no longer reached".
    assert_eq!(
        section.matches("fixed").count(),
        section.matches("fixed, or no longer reached").count(),
        "{section}"
    );
    // Zeros are said, not left out: a count of none is a count.
    let none = moved_section(Some(&moved(0, 0, 0)));
    assert!(none.contains("<li>0 new</li>"), "{none}");
    assert_eq!(moved_section(None), "");
}

#[test]
fn an_apps_view_shows_the_counts_when_its_report_kept_them_and_not_otherwise() {
    let app = |b| App {
        folder: PathBuf::from("/Users/owner/code/shop"),
        report_html: None,
        summary: read(&report(b)),
        runs: Vec::new(),
        unread_runs: 0,
    };
    // The setup worked: both reports read.
    let with = app(serde_json::json!({
        "findings_moved": { "no_longer_found": 5, "set_aside": 0, "new": 1 },
    }));
    let without = app(serde_json::json!({ "calls": 1 }));
    assert!(with.summary.is_ok() && without.summary.is_ok());
    let shown = page(&[with], "2026-12-10", None, &Health::default());
    assert!(
        shown.contains("What happened to the findings while it was built"),
        "{shown}"
    );
    assert!(
        shown.contains("<li>5 no longer found: fixed, or no longer reached"),
        "{shown}"
    );
    let not_shown = page(&[without], "2026-12-10", None, &Health::default());
    assert!(
        !not_shown.contains("What happened to the findings while it was built"),
        "{not_shown}"
    );
}
