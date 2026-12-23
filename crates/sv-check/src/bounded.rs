//! Source parsed into a tree, unless the tree is deeper than is read (`sv_yaml::depth`, 23 December 2026).
//!
//! Every reader in this crate parses through [`parse`], so none walks a tree deep enough to use the whole stack: a
//! Python file of twenty thousand `(` in a row ended `sv check` with "stack overflow" and no report. A file too deep
//! is to its reader a file that did not parse, and is reported as one. `bounded_tests.rs` fails when a reader parses
//! some other way.

use tree_sitter::{Parser, Tree};

/// What parsing came to.
pub(crate) enum Parsed {
    Tree(Tree),
    /// Parsed, and deeper than `MAX_TREE_DEPTH`: not handed back, so nothing walks it.
    TooDeep,
    /// The parser gave no tree at all.
    Failed,
}

/// `source` parsed, saying which way it went wrong when it did.
pub(crate) fn parse_saying(parser: &mut Parser, source: impl AsRef<[u8]>) -> Parsed {
    match parser.parse(source, None) {
        None => Parsed::Failed,
        Some(tree)
            if sv_yaml::depth::deeper_than(tree.root_node(), sv_yaml::depth::MAX_TREE_DEPTH) =>
        {
            Parsed::TooDeep
        }
        Some(tree) => Parsed::Tree(tree),
    }
}

/// The tree for `source`, or `None` when it could not be parsed or goes deeper than `MAX_TREE_DEPTH`.
pub(crate) fn parse(parser: &mut Parser, source: impl AsRef<[u8]>) -> Option<Tree> {
    match parse_saying(parser, source) {
        Parsed::Tree(tree) => Some(tree),
        Parsed::TooDeep | Parsed::Failed => None,
    }
}

#[cfg(test)]
#[path = "bounded_tests.rs"]
mod tests;
