//! YAML, read into a [`Value`] whose scalars keep their lines, with the `tree-sitter-yaml` grammar: for the workflow
//! checks (`crate::workflows`) and the outbound rules a folder's infrastructure files set (`crate::outbound_rules`,
//! backlog 0496). An anchor, an alias, or a tag is refused rather than followed, since following either is where a
//! reading goes wrong quietly. Moved out of `workflows.rs` on 22 October 2026, word for word, but for the documents
//! a Kubernetes file holds several of (`parse_documents`).
//!
//! Moved out of `sv-check` into a crate of its own on 20 November 2026, word for word but for `pub(crate)` made `pub`
//! (backlog 0687; ADR-157, "As built", part 2), so ConfigVet reads compose files and Kubernetes manifests the way `sv`
//! reads them, without building every check to do it. `sv-check` re-exports it as `crate::yaml`.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::string_slice,
        clippy::unwrap_used,
        clippy::dbg_macro,
        // A library prints nothing: what it has to say goes back to the program, which says it (backlog 1101).
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::todo,
        clippy::unimplemented
    )
)]
// Nor is anything taken by its position (`words[n]`, `text[a..b]`): a place past the end stops the whole run, on text
// somebody else wrote (backlog 0883).
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

// Read so that `cargo` builds this crate, and every one that rests on it, again for another checkout sharing its target
// folder (`.cargo/config.toml`, backlog 1004). Nothing uses the value, and a build without it is as good.
const _: Option<&str> = option_env!("SV_CHECKOUT");

use tree_sitter::{Node, Parser};

pub mod depth;

/// A YAML value, as far as `sv`'s readers need one: every scalar keeps the line it is on.
#[derive(Debug, Clone)]
pub enum Value {
    Scalar(String, usize),
    Seq(Vec<Value>),
    Map(Vec<(String, Value)>),
    Null,
    /// A value that stands for another written elsewhere (an alias, `*name`, or a merge key's `<<: *name`), or one a
    /// tag may give another meaning: never followed, never guessed, and never read as not set. Only
    /// [`parse_marking_aliases`] makes it; [`parse`] refuses the whole file instead. The line it is on.
    Unread(usize),
}

impl Value {
    /// Whether this value, or anything within it, is [`Value::Unread`]: what holds one cannot be read whole.
    pub fn has_unread(&self) -> bool {
        match self {
            Value::Unread(_) => true,
            Value::Seq(items) => items.iter().any(Value::has_unread),
            Value::Map(pairs) => pairs.iter().any(|(_, v)| v.has_unread()),
            Value::Scalar(..) | Value::Null => false,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Scalar(s, _) => Some(s),
            _ => None,
        }
    }

    /// The line of the first scalar in this value, for a finding to point at.
    pub fn line(&self) -> Option<usize> {
        match self {
            Value::Scalar(_, line) => Some(*line),
            Value::Seq(items) => items.iter().find_map(Value::line),
            Value::Map(pairs) => pairs.iter().find_map(|(_, v)| v.line()),
            Value::Unread(line) => Some(*line),
            Value::Null => None,
        }
    }

    /// Every scalar inside this value with its line, keys left out.
    pub fn scalars_at<'a>(&'a self, out: &mut Vec<(&'a str, usize)>) {
        match self {
            Value::Scalar(s, line) => out.push((s, *line)),
            Value::Seq(items) => items.iter().for_each(|v| v.scalars_at(out)),
            Value::Map(pairs) => pairs.iter().for_each(|(_, v)| v.scalars_at(out)),
            // Never followed, so it holds no scalar this reading can vouch for.
            Value::Null | Value::Unread(_) => {}
        }
    }

    /// Every scalar inside this value, keys included.
    pub fn scalars<'a>(&'a self, keys: bool, out: &mut Vec<&'a str>) {
        match self {
            Value::Scalar(s, _) => out.push(s),
            Value::Seq(items) => items.iter().for_each(|v| v.scalars(keys, out)),
            Value::Map(pairs) => {
                for (k, v) in pairs {
                    if keys {
                        out.push(k);
                    }
                    v.scalars(keys, out);
                }
            }
            Value::Null | Value::Unread(_) => {}
        }
    }
}

/// Reads a file of one YAML document into a [`Value`], or says why it could not.
pub fn parse(source: &str) -> Result<Value, String> {
    parse_with(source, Aliases::Refuse)
}

/// [`parse`], but an alias, a merge key's alias, or a tag is read as [`Value::Unread`] where it stands, rather than the
/// whole file refused, and an anchor names the value it is on, which is read as written (backlog 0750; ADR-157, Later,
/// 9 December 2026). Nothing is ever followed: a reader that meets an unread value says what it could not read. For
/// ConfigVet's compose files, where anchors are how Docker's own documentation shares settings between services.
pub fn parse_marking_aliases(source: &str) -> Result<Value, String> {
    parse_with(source, Aliases::Mark)
}

fn parse_with(source: &str, aliases: Aliases) -> Result<Value, String> {
    // Before the grammar sees it: past about 254 levels of block nesting the grammar ends the whole program.
    if depth::opens_wider_than(source, depth::MAX_YAML_OPENING) {
        return Err(depth::opens_too_wide());
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_yaml::LANGUAGE.into())
        .map_err(|_| "the YAML grammar could not be loaded".to_owned())?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "the file could not be parsed".to_owned())?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("the file is not YAML the grammar can read".to_owned());
    }
    if depth::deeper_than(root, depth::MAX_TREE_DEPTH) {
        return Err(depth::too_deep());
    }
    let mut cursor = root.walk();
    let documents: Vec<Node> = root
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "document")
        .collect();
    match documents.as_slice() {
        [] => Ok(Value::Null),
        [one] => {
            let mut cursor = one.walk();
            let content: Vec<Node> = one
                .named_children(&mut cursor)
                .filter(|n| n.kind() != "comment")
                .collect();
            match content.as_slice() {
                [] => Ok(Value::Null),
                [node] => value_in(*node, source, aliases),
                _ => Err("the file holds something besides one document".to_owned()),
            }
        }
        _ => Err("the file holds more than one YAML document".to_owned()),
    }
}

/// How an anchor, an alias, or a tag is met: refused, the file unread (`parse`), or marked (`parse_marking_aliases`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aliases {
    Refuse,
    Mark,
}

fn value(node: Node, source: &str) -> Result<Value, String> {
    value_in(node, source, Aliases::Refuse)
}

fn value_in(node: Node, source: &str, aliases: Aliases) -> Result<Value, String> {
    let value = |n: Node, s: &str| value_in(n, s, aliases);
    let text = |n: Node| {
        n.utf8_text(source.as_bytes())
            .unwrap_or_default()
            .to_owned()
    };
    let line = node.start_position().row + 1;
    match node.kind() {
        "block_node" | "flow_node" => {
            let mut cursor = node.walk();
            let children: Vec<Node> = node
                .named_children(&mut cursor)
                .filter(|n| n.kind() != "comment")
                .collect();
            if children
                .iter()
                .any(|n| matches!(n.kind(), "anchor" | "tag" | "alias"))
            {
                // An alias makes one value stand for another written elsewhere, and a tag can change
                // what a value means. Following either is where a reading goes wrong quietly.
                if aliases == Aliases::Refuse {
                    return Err("the file uses a YAML anchor, alias, or tag".to_owned());
                }
                // Marking (backlog 0750): an alias or a tag is never followed, and stands as unread; an anchor only
                // names the value it is on, which is read as written.
                if children.iter().any(|n| matches!(n.kind(), "tag" | "alias")) {
                    return Ok(Value::Unread(line));
                }
                let rest: Vec<Node> = children
                    .iter()
                    .copied()
                    .filter(|n| n.kind() != "anchor")
                    .collect();
                return match rest.as_slice() {
                    [] => Ok(Value::Null),
                    [inner] => value(*inner, source),
                    _ => Err(format!("a value on line {line} could not be read")),
                };
            }
            match children.as_slice() {
                [] => Ok(Value::Null),
                [inner] => value(*inner, source),
                _ => Err(format!("a value on line {line} could not be read")),
            }
        }
        "block_mapping" | "flow_mapping" => {
            let mut pairs = Vec::new();
            let mut cursor = node.walk();
            for pair in node.named_children(&mut cursor) {
                match pair.kind() {
                    "comment" => {}
                    "block_mapping_pair" | "flow_pair" => {
                        let key = match pair.child_by_field_name("key") {
                            Some(k) => match value(k, source)? {
                                Value::Scalar(s, _) => s,
                                _ => return Err(format!("a key on line {line} is not plain text")),
                            },
                            None => String::new(),
                        };
                        let val = match pair.child_by_field_name("value") {
                            Some(v) => value(v, source)?,
                            None => Value::Null,
                        };
                        pairs.push((key, val));
                    }
                    // A flow mapping entry with a key and no value: `{ push }`.
                    "flow_node" => {
                        if let Value::Scalar(s, _) = value(pair, source)? {
                            pairs.push((s, Value::Null));
                        }
                    }
                    other => return Err(format!("unexpected `{other}` on line {line}")),
                }
            }
            Ok(Value::Map(pairs))
        }
        "block_sequence" | "flow_sequence" => {
            let mut items = Vec::new();
            let mut cursor = node.walk();
            for item in node.named_children(&mut cursor) {
                match item.kind() {
                    "comment" => {}
                    "block_sequence_item" => {
                        let mut inner_cursor = item.walk();
                        let inner: Vec<Node> = item
                            .named_children(&mut inner_cursor)
                            .filter(|n| n.kind() != "comment")
                            .collect();
                        items.push(match inner.as_slice() {
                            [] => Value::Null,
                            [one] => value(*one, source)?,
                            _ => {
                                return Err(format!(
                                    "a list item on line {line} could not be read"
                                ));
                            }
                        });
                    }
                    // `[Ref: Image]` is a list of one mapping of one pair (backlog 1036).
                    "flow_pair" => {
                        let part = |name| match item.child_by_field_name(name) {
                            Some(part) => value(part, source),
                            None => Ok(Value::Null),
                        };
                        let Value::Scalar(key, _) = part("key")? else {
                            return Err(format!("a key on line {line} is not plain text"));
                        };
                        items.push(Value::Map(vec![(key, part("value")?)]));
                    }
                    _ => items.push(value(item, source)?),
                }
            }
            Ok(Value::Seq(items))
        }
        "plain_scalar" => Ok(Value::Scalar(text(node).trim().to_owned(), line)),
        "single_quote_scalar" => {
            let raw = text(node);
            let inner = raw
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(&raw);
            Ok(Value::Scalar(inner.replace("''", "'"), line))
        }
        "double_quote_scalar" => {
            let raw = text(node);
            let inner = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(&raw);
            Ok(Value::Scalar(
                inner.replace("\\\"", "\"").replace("\\\\", "\\"),
                line,
            ))
        }
        // `run: |` and `run: >`. Only ever searched for text, so the indicator line is harmless.
        "block_scalar" => Ok(Value::Scalar(text(node), line)),
        other => Err(format!("unexpected `{other}` on line {line}")),
    }
}

/// Reads a file of one or more YAML documents, separated by `---` as Kubernetes manifests often are, into a [`Value`]
/// each, or says why it could not. A document with nothing in it is left out.
pub fn parse_documents(source: &str) -> Result<Vec<Value>, String> {
    // Before the grammar sees it: past about 254 levels of block nesting the grammar ends the whole program.
    if depth::opens_wider_than(source, depth::MAX_YAML_OPENING) {
        return Err(depth::opens_too_wide());
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_yaml::LANGUAGE.into())
        .map_err(|_| "the YAML grammar could not be loaded".to_owned())?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "the file could not be parsed".to_owned())?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("the file is not YAML the grammar can read".to_owned());
    }
    if depth::deeper_than(root, depth::MAX_TREE_DEPTH) {
        return Err(depth::too_deep());
    }
    let mut cursor = root.walk();
    let mut out = Vec::new();
    for document in root
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "document")
    {
        let mut inner = document.walk();
        let content: Vec<Node> = document
            .named_children(&mut inner)
            .filter(|n| n.kind() != "comment")
            .collect();
        match content.as_slice() {
            [] => {}
            [node] => out.push(value(*node, source)?),
            _ => return Err("a document holds something besides one value".to_owned()),
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "marking_tests.rs"]
mod marking_tests;
