//! A file nested deeper than the limit is refused, not read into the ground (23 December 2026).

use super::*;
use crate::{parse, parse_documents, parse_marking_aliases};

fn nested(levels: usize) -> String {
    format!("a: {}{}\n", "[".repeat(levels), "]".repeat(levels))
}

#[test]
fn a_file_nested_as_deep_as_people_write_is_read() {
    // The control: thirty levels, far past any workflow or manifest written by hand.
    for read in [parse, parse_marking_aliases] {
        let value = read(&nested(30)).expect("thirty levels are read");
        assert!(value.get("a").is_some());
    }
    assert_eq!(parse_documents(&nested(30)).unwrap().len(), 1);
}

#[test]
fn a_file_nested_past_the_limit_is_refused_by_every_reader_and_says_why() {
    // Twenty thousand levels: before the limit, this ended the whole program with "stack overflow".
    let deep = nested(20_000);
    for (name, refused) in [
        ("parse", parse(&deep).err()),
        ("parse_marking_aliases", parse_marking_aliases(&deep).err()),
        ("parse_documents", parse_documents(&deep).err()),
    ] {
        let why = refused.unwrap_or_else(|| panic!("{name} read a file 20,000 levels deep"));
        assert!(why.contains("levels deep"), "{name}: {why}");
    }
}

/// Block nesting as a manifest has it: one more space on each line.
fn block(levels: usize) -> String {
    (0..levels)
        .map(|i| format!("{}a:\n", " ".repeat(i)))
        .collect::<String>()
        + &format!("{}b: 1\n", " ".repeat(levels))
}

#[test]
fn block_nesting_past_what_the_grammar_holds_is_refused_before_the_grammar_sees_it() {
    // Without the check on how wide a line opens, each of these ends the test program inside the grammar's C code
    // (`Assertion 'length <= 1024' failed`), so a failure here reads as the whole run of tests ending.
    let dashes = format!("a:\n  {}x\n", "- ".repeat(300));
    let list: String = (0..300)
        .map(|i| format!("{}-\n", " ".repeat(i)))
        .collect::<String>()
        + "x\n";
    let old_mac_lines = block(400).replace('\n', "\r");
    for (name, text) in [
        ("a key a line", block(400)),
        ("a key a line, 5,000", block(5_000)),
        ("dashes on one line", dashes),
        ("a dash a line", list),
        ("lines ended as an old Mac ends them", old_mac_lines),
    ] {
        for (reader, refused) in [
            ("parse", parse(&text).err()),
            ("parse_marking_aliases", parse_marking_aliases(&text).err()),
            ("parse_documents", parse_documents(&text).err()),
        ] {
            let why = refused.unwrap_or_else(|| panic!("{name}: {reader} read it"));
            assert!(
                why.contains("more levels deep than is read"),
                "{name}: {why}"
            );
        }
    }
}

#[test]
fn block_nesting_far_deeper_than_people_write_is_still_read() {
    // The control: a hundred and fifty levels, five times any manifest, and under the limit.
    let value = parse(&block(150)).expect("150 levels of block nesting are read");
    let mut at = &value;
    let mut levels = 0;
    while let Some(inner) = at.get("a") {
        at = inner;
        levels += 1;
    }
    assert_eq!(levels, 150);
    assert!(!opens_wider_than(&block(150), MAX_YAML_OPENING));
    assert!(opens_wider_than(&block(201), MAX_YAML_OPENING));
}

#[test]
fn the_walk_counts_levels_and_stops_at_the_limit() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_yaml::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse("a: [[1]]\n", None).unwrap();
    let root = tree.root_node();
    // The setup: the tree has a depth this test can find, so "not deeper" below is not vacuous.
    let depth = (0..100)
        .find(|limit| !deeper_than(root, *limit))
        .expect("a small tree has a small depth");
    assert!(depth > 3, "{depth}");
    assert!(deeper_than(root, depth - 1));
    assert!(!deeper_than(root, depth));
    assert!(!deeper_than(root, MAX_TREE_DEPTH));
}
