//! Every reader parses through `bounded::parse` (23 December 2026).

#[test]
fn a_tree_past_the_limit_is_not_handed_back_and_one_within_it_is() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .unwrap();
    let nested = |levels: usize| format!("x = {}1{}\n", "(".repeat(levels), ")".repeat(levels));
    assert!(super::parse(&mut parser, nested(200)).is_some());
    assert!(super::parse(&mut parser, nested(20_000)).is_none());
}
