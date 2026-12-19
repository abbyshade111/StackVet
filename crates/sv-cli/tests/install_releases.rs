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

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.').map(|p| p.parse::<u32>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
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

/// What is wrong with the release each dated change in `text` names, with `current` the version in `Cargo.toml`;
/// and how many dated changes were read.
fn problems(text: &str, current: &str) -> (Vec<String>, usize) {
    let current = version(current).expect("Cargo.toml's version reads");
    let words: Vec<&str> = text.split(' ').collect();
    let (mut wrong, mut dated) = (Vec::new(), 0);
    for at in 0..words.len().saturating_sub(4) {
        let year = words[at + 3].trim_end_matches([',', '.']);
        if !words[at].eq_ignore_ascii_case("since")
            || words[at + 1].parse::<u32>().is_err()
            || !MONTHS.contains(&words[at + 2])
            || year.len() != 4
            || year.parse::<u32>().is_err()
        {
            continue;
        }
        dated += 1;
        let date = words[at + 1..=at + 3].join(" ");
        let date = date.trim_end_matches([',', '.']);
        let after = words[at + 4..].join(" ");
        let named = if let Some(rest) = after.strip_prefix("(first in sv ") {
            rest.split(')').next().and_then(version).map(|v| (v, true))
        } else if let Some(rest) = after.strip_prefix("(after sv ") {
            rest.split(':').next().and_then(version).map(|v| (v, false))
        } else {
            None
        };
        match named {
            None => wrong.push(format!(
                "\"since {date}\" names no release: follow it with \"(first in sv X.Y.Z)\", or \"(after sv X.Y.Z: in a \
                 copy built from `main`, in no release yet)\" with X.Y.Z the newest release"
            )),
            Some((v, true)) if v > current => wrong.push(format!(
                "\"since {date}\" says it is first in sv {}.{}.{}, past the version in Cargo.toml",
                v.0, v.1, v.2
            )),
            Some((v, false)) if v != current => wrong.push(format!(
                "\"since {date}\" says it is after sv {}.{}.{}, but Cargo.toml's version is now {}.{}.{}: a release \
                 after it is being cut, so say \"(first in sv {}.{}.{})\" if this is in it",
                v.0, v.1, v.2, current.0, current.1, current.2, current.0, current.1, current.2
            )),
            Some(_) => {}
        }
    }
    (wrong, dated)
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
