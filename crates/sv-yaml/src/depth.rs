//! How deep a file's syntax tree may go and still be read (23 December 2026).
//!
//! `sv` and `cv` read a tree with functions that call themselves once for each level of nesting, and so does
//! everything that later walks what was read. A file of twenty thousand `[` in a row is twenty kilobytes that anyone
//! can write, and reading it used the whole stack: `sv check` and `cv check` ended with "stack overflow" and no
//! report at all, on the release build at 10,000 levels of YAML and 20,000 of Python, reproduced that day. A tree
//! deeper than [`MAX_TREE_DEPTH`] is now not read, and the reader says so, as for any file it cannot read.
//!
//! The limit is in levels of the tree, of which an expression in brackets takes one or two and a block of YAML
//! about three. A thousand is well past anything written by hand: a chain of five hundred `else if`, or a thousand
//! values joined with `+`, still fits. `sv` and `cv` do their reading on a thread whose stack is sized for it
//! (`sv_frameworks::deep_stack`); a change to this number is a change to that one.

use tree_sitter::Node;

/// The deepest tree that is read, in levels below its root.
pub const MAX_TREE_DEPTH: usize = 1000;

/// Whether the tree under `root` goes more than `limit` levels down. Walked with a cursor, never by a function
/// calling itself, so the question is safe to ask of the very tree it is there to refuse.
pub fn deeper_than(root: Node, limit: usize) -> bool {
    let mut cursor = root.walk();
    let mut depth = 0usize;
    loop {
        if cursor.goto_first_child() {
            depth += 1;
            if depth > limit {
                return true;
            }
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return false;
            }
            depth -= 1;
        }
    }
}

/// What a reader says of a file whose tree is deeper than [`MAX_TREE_DEPTH`].
pub fn too_deep() -> String {
    format!(
        "the file nests one thing inside another more than {MAX_TREE_DEPTH} levels deep, which is deeper than is read"
    )
}

/// The widest run of indentation and block marks (`-`, `?`, `:`) a line of YAML may open with and still be handed to
/// the grammar.
///
/// The YAML grammar keeps one entry for each level of block nesting and, between tokens, writes them all into a
/// buffer of 1,024 bytes, four bytes a level. Its loop checks for room before each level and then writes four bytes
/// whatever room is left, so at about 254 levels it writes past the end, and the parser's own check then ends the
/// whole program (`tree-sitter-yaml` 0.7.2, `scanner.c`, `serialize`; found 23 December 2026, when a file of three
/// hundred lines each indented one space more ended `cv check`). No tree exists yet at that point, so the limit
/// above cannot catch it. Every level of block nesting needs its own column or its own mark at the start of a line,
/// so a file with no line opening wider than this has fewer levels than that, with room to spare. A line of two
/// hundred dashes inside a block of text is refused with it, which is the cost.
pub const MAX_YAML_OPENING: usize = 200;

/// Whether any line of `source` opens with more than `limit` characters of indentation and block marks.
pub fn opens_wider_than(source: &str, limit: usize) -> bool {
    source.split(['\n', '\r']).any(|line| {
        line.bytes()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'-' | b'?' | b':'))
            .count()
            > limit
    })
}

/// What a reader says of a YAML file with a line that opens wider than [`MAX_YAML_OPENING`].
pub fn opens_too_wide() -> String {
    format!(
        "a line of the file opens with more than {MAX_YAML_OPENING} characters of indentation and list marks, which \
         is more levels deep than is read"
    )
}

#[cfg(test)]
#[path = "depth_tests.rs"]
mod tests;
