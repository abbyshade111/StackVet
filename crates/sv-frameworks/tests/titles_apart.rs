//! No two design questions share a title, and no two by-hand checks do (backlog 0938). A finding of either kind is
//! told apart from the others of its kind, for a verdict given with `sv review`, by its title, so two entries with
//! one title would have one verdict set both aside (ADR-168). Nothing failed when that happened; this does, and
//! names the pair.

use serde_json::Value;

/// The entries of one data file as (id, title), read as `sv` reads its data.
fn entries(file: &str, list: &str) -> Vec<(String, String)> {
    let path = sv_frameworks::data::file(file);
    let whole: Value = sv_frameworks::data::read_json(&path).unwrap_or_else(|e| panic!("{e:#}"));
    whole[list]
        .as_array()
        .unwrap_or_else(|| panic!("{file} has no list `{list}`"))
        .iter()
        .map(|entry| {
            let text = |key: &str| {
                entry[key]
                    .as_str()
                    .unwrap_or_else(|| panic!("an entry of {file} has no `{key}`: {entry}"))
                    .to_owned()
            };
            (text("id"), text("title"))
        })
        .collect()
}

/// A title as a person reads it: letter case and spacing set aside, so two that differ only there count as one.
fn as_read(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Each pair of entries that share a title, as "`first` and `second` are both titled ...".
fn shared(entries: &[(String, String)]) -> Vec<String> {
    let mut pairs = Vec::new();
    for (i, (id, title)) in entries.iter().enumerate() {
        for (earlier, its_title) in &entries[..i] {
            if as_read(its_title) == as_read(title) {
                pairs.push(format!(
                    "`{earlier}` and `{id}` are both titled \"{title}\""
                ));
            }
        }
    }
    pairs
}

#[test]
fn no_two_design_questions_and_no_two_by_hand_checks_share_a_title() {
    for (file, list, at_least) in [
        ("design-questions.json", "questions", 60),
        ("human-checks.json", "checks", 60),
    ] {
        let read = entries(file, list);
        // The setup: the file was read, and whole. An empty list would share nothing and pass.
        assert!(
            read.len() >= at_least,
            "{file}: only {} entries read",
            read.len()
        );
        let pairs = shared(&read);
        assert!(
            pairs.is_empty(),
            "{file}: a verdict given with `sv review` is matched to a finding by its title, so one verdict would \
             set both of these aside. Give one a title of its own:\n{}",
            pairs.join("\n")
        );
    }
}

#[test]
fn a_title_given_twice_is_caught_and_the_pair_is_named() {
    // The real list with one entry's title given to a new one, in other letter case and spacing.
    let mut read = entries("design-questions.json", "questions");
    let (first_id, first_title) = read[0].clone();
    read.push((
        "DQ-PLANTED".to_owned(),
        format!("  {}", first_title.to_uppercase().replace(' ', "  ")),
    ));
    let pairs = shared(&read);
    assert_eq!(pairs.len(), 1, "{pairs:#?}");
    assert!(
        pairs[0].starts_with(&format!("`{first_id}` and `DQ-PLANTED` are both titled")),
        "{}",
        pairs[0]
    );
}
