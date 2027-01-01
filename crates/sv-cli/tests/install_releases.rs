//! Each dated change to the hook in `docs/INSTALL.md` names the release that first has it (backlog 0819).
//!
//! The guide said "since 10 December 2026 the hook is also run before each command", and told the reader to print the
//! hook again to get it; but `sv` 0.4.0, the newest release, was cut 75 minutes before that work merged, so a reader
//! who did just what the page said with the newest release got no such hook. Now each "since <date>" in the hook's
//! paragraphs is followed by "(first in sv X.Y.Z)" or "(after sv X.Y.Z: ...)". A release must carry the version in
//! `Cargo.toml` (ADR-108), so the version there moving past X.Y.Z means a release after it is being cut, and every
//! "after sv X.Y.Z" must then say which release it is in: this test fails until it does.

use std::path::Path;

fn read(relative: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative);
    std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[path = "releases/mod.rs"]
mod releases;
use releases::problems as named;

fn problems(text: &str, current: &str) -> (Vec<String>, usize) {
    named(text, current, "sv")
}

/// The paragraphs about the hook record in the guide, as one line: from "**The hook record**" to the next item.
fn hook_section(guide: &str) -> String {
    let start = guide
        .find("- **The hook record**")
        .expect("the guide has its paragraph on the hook record");
    let rest = &guide[start + 2..];
    let end = rest.find("\n- **").unwrap_or(rest.len());
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn each_dated_change_to_the_hook_names_its_release() {
    let section = hook_section(&read("docs/INSTALL.md"));
    let (wrong, dated) = problems(&section, env!("CARGO_PKG_VERSION"));
    // The setup: the paragraphs were found and their dates read, or this test would pass on nothing.
    assert!(
        dated >= 7,
        "read {dated} dated changes in the hook's paragraphs; expected at least 7:\n{section}"
    );
    assert!(wrong.is_empty(), "docs/INSTALL.md:\n{}", wrong.join("\n"));
}

#[test]
fn a_change_with_no_release_or_a_stale_one_is_caught() {
    let after = "(after sv 0.4.0: in a copy built from `main`, in no release yet)";
    let fine = format!(
        "Since 9 December 2026 (first in sv 0.4.0) one. And since 10 December 2026 {after} two."
    );
    assert_eq!(problems(&fine, "0.4.0"), (vec![], 2));

    // The fault backlog 0819 found: a date and no release.
    let (wrong, dated) = problems("And since 10 December 2026 the hook is also run", "0.4.0");
    assert_eq!(dated, 1);
    assert!(wrong[0].contains("names no release"), "{wrong:?}");

    // The next release is being cut: "after 0.4.0" must now say whether it is in 0.5.0.
    let (wrong, _) = problems(&fine, "0.5.0");
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(wrong[0].contains("first in sv 0.5.0"), "{wrong:?}");

    // A release that has not been made.
    let (wrong, _) = problems("Since 9 December 2026 (first in sv 0.9.0) one.", "0.4.0");
    assert_eq!(wrong.len(), 1, "{wrong:?}");
}

#[test]
fn between_releases_the_next_one_is_not_named_as_out_and_an_old_one_not_as_the_newest() {
    let after = |release: &str| {
        format!(
            "Since 9 December 2026 (after sv {release}: in a copy built from `main`, in no release yet) one."
        )
    };
    let first = |release: &str| format!("Since 9 December 2026 (first in sv {release}) one.");
    let wrong = |text: &str, current: &str| {
        let (wrong, dated) = problems(text, current);
        assert_eq!(dated, 1, "the setup: one date is read in {text}");
        wrong
    };
    for (text, current) in [
        (after("0.4.0"), "0.5.0-dev"),
        (after("0.4.3"), "0.5.0-dev"),
        (after("0.5.1"), "0.5.2-dev"),
        (after("0.9.0"), "1.0.0-dev"),
        (first("0.4.0"), "0.5.0-dev"),
        (first("0.3.1"), "0.5.0-dev"),
    ] {
        assert!(wrong(&text, current).is_empty(), "{text} at {current}");
    }
    for (text, current, says) in [
        (first("0.5.0"), "0.5.0-dev", "not released yet"),
        (first("0.6.0"), "0.5.0-dev", "past the version"),
        (after("0.3.1"), "0.5.0-dev", "not the newest release"),
        (after("0.5.0"), "0.5.0-dev", "not the newest release"),
        (after("0.5.0"), "0.5.2-dev", "not the newest release"),
        (after("1.0.0"), "1.0.0-dev", "not the newest release"),
        // The mark is off, so that release is being cut, as before.
        (after("0.4.0"), "0.5.0", "a release after it is being cut"),
    ] {
        let wrong = wrong(&text, current);
        assert!(
            wrong.len() == 1 && wrong[0].contains(says),
            "{text} at {current}: {wrong:?}"
        );
    }
}
