//! What a Flask blueprint's addresses begin with, wherever in the app the blueprint is made, used, and registered.
//!
//! A blueprint is often made in one file, its pages written in others, and its prefix given in a third, so a name is
//! followed through the `import` lines. A prefix written as a setting (`app.config["USER_PREFIX"]`) is looked up when the
//! app gives that name one value and no other. One that is not found is said to be not known, never left out as if there
//! were none.

use super::super::{literal, text, walk, wider};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// A name in a file.
type Name = (String, String);

/// What addresses begin with. `None` when there is a prefix and the code does not say what it is.
pub(super) type Prefix = Option<String>;

struct Import {
    /// Where the line is, so that of two imports of one name the one before its use is meant.
    at: usize,
    here: String,
    from: String,
    name: String,
}

/// The `from ... import ...` lines of every file.
pub(super) struct Imports {
    by_file: BTreeMap<String, Vec<Import>>,
    files: Vec<String>,
}

impl Imports {
    pub(super) fn of(files: &[(String, String)]) -> Imports {
        let mut by_file: BTreeMap<String, Vec<Import>> = BTreeMap::new();
        for (file, source) in files {
            if !source.contains("import") {
                continue;
            }
            let Some(tree) = wider::parse("python", source) else {
                continue;
            };
            walk(tree.root_node(), &mut |node| {
                if node.kind() != "import_from_statement" {
                    return;
                }
                let Some(from) = node.child_by_field_name("module_name") else {
                    return;
                };
                let mut cursor = node.walk();
                for name in node.children_by_field_name("name", &mut cursor) {
                    let (name, here) = if name.kind() == "aliased_import" {
                        let part = |field| {
                            name.child_by_field_name(field)
                                .map_or("", |n| text(n, source))
                        };
                        (part("name"), part("alias"))
                    } else {
                        (text(name, source), text(name, source))
                    };
                    by_file.entry(file.clone()).or_default().push(Import {
                        at: node.start_byte(),
                        here: here.to_owned(),
                        from: text(from, source).to_owned(),
                        name: name.to_owned(),
                    });
                }
            });
        }
        Imports {
            by_file,
            files: files.iter().map(|(file, _)| file.clone()).collect(),
        }
    }

    /// The file of the app a module is, as `file` names it. `None` when there is none, or more than one it could be.
    fn module(&self, file: &str, module: &str) -> Option<&String> {
        let named = module.trim_start_matches('.');
        let up = module.len() - named.len();
        let mut path = named.replace('.', "/");
        if up > 0 {
            let mut folder: Vec<&str> = file.split('/').collect();
            for _ in 0..up {
                folder.pop()?;
            }
            folder.extend((!path.is_empty()).then_some(path.as_str()));
            path = folder.join("/");
        }
        let is_it = |other: &&String| {
            let other = other.trim_end_matches(".py").trim_end_matches("/__init__");
            other == path || up == 0 && other.ends_with(&format!("/{path}"))
        };
        let mut all = self.files.iter().filter(is_it);
        let one = all.next()?;
        all.next().is_none().then_some(one)
    }

    /// Where `name`, used in `file` at `at`, was first given that name, followed through the imports.
    pub(super) fn followed(&self, file: &str, name: &str, at: usize) -> Name {
        let mut now = (file.to_owned(), name.to_owned());
        let mut before = at;
        // Two files that import from each other would go around for ever.
        for _ in 0..8 {
            let next = self
                .by_file
                .get(&now.0)
                .and_then(|lines| {
                    lines
                        .iter()
                        .rfind(|line| line.here == now.1 && line.at < before)
                })
                .and_then(|line| {
                    Some((self.module(&now.0, &line.from)?.clone(), line.name.clone()))
                });
            match next {
                Some(next) => now = next,
                None => break,
            }
            before = usize::MAX;
        }
        now
    }
}

/// How a prefix is written.
enum Given {
    Text(String),
    /// By the name of a setting, or of a value.
    Named(String),
    Otherwise,
}

fn given(value: Node, source: &str) -> Given {
    if let Some(written) = literal(value, source) {
        return Given::Text(written);
    }
    let name = match value.kind() {
        "none" => return Given::Text(String::new()),
        "identifier" => Some(text(value, source).to_owned()),
        "attribute" => value
            .child_by_field_name("attribute")
            .map(|n| text(n, source).to_owned()),
        // `config["X"]`
        "subscript" => value
            .child_by_field_name("subscript")
            .and_then(|n| literal(n, source)),
        _ => None,
    };
    name.map_or(Given::Otherwise, Given::Named)
}

/// The values the app gives names, each when it gives the name one and no other.
fn values(files: &[(String, String)]) -> BTreeMap<String, Option<String>> {
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    for (_, source) in files {
        let Some(tree) = wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            let (Some("assignment"), Some(left), Some(right)) = (
                Some(node.kind()),
                node.child_by_field_name("left"),
                node.child_by_field_name("right"),
            ) else {
                return;
            };
            let name = match left.kind() {
                "identifier" => text(left, source).to_owned(),
                "subscript" => match left
                    .child_by_field_name("subscript")
                    .and_then(|n| literal(n, source))
                {
                    Some(name) => name,
                    None => return,
                },
                _ => return,
            };
            let value = literal(right, source);
            out.entry(name)
                .and_modify(|had| {
                    if *had != value {
                        *had = None;
                    }
                })
                .or_insert(value);
        });
    }
    out
}

struct Registered {
    file: String,
    at: usize,
    written: String,
    prefix: Given,
}

/// What each blueprint's addresses begin with, by its file and its name there: `Blueprint(..., url_prefix="/x")`, and
/// what `register_blueprint(notes.bp, url_prefix="/x")` says instead, which wins, as it does in Flask.
pub(super) fn prefixes(files: &[(String, String)], imports: &Imports) -> BTreeMap<Name, Prefix> {
    let mut made: BTreeMap<Name, Option<Given>> = BTreeMap::new();
    let mut registered: Vec<Registered> = Vec::new();
    for (file, source) in files {
        if !source.contains("lueprint") && !source.contains("APIRouter") {
            continue;
        }
        let Some(tree) = wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            if node.kind() == "assignment" {
                let (Some(left), Some(right)) = (
                    node.child_by_field_name("left"),
                    node.child_by_field_name("right"),
                ) else {
                    return;
                };
                let called = right
                    .child_by_field_name("function")
                    .map_or("", |f| text(f, source));
                let prefix = match called.rsplit('.').next() {
                    Some("Blueprint") => super::argument(right, "url_prefix", source),
                    Some("APIRouter") => super::argument(right, "prefix", source),
                    _ => return,
                };
                made.insert(
                    (file.clone(), text(left, source).to_owned()),
                    prefix.map(|p| given(p, source)),
                );
            } else if node.kind() == "call"
                && let Some(function) = node.child_by_field_name("function")
                && text(function, source).ends_with(".register_blueprint")
                && let Some(prefix) = super::argument(node, "url_prefix", source)
                && let Some(first) = node
                    .child_by_field_name("arguments")
                    .and_then(|a| a.named_child(0))
            {
                registered.push(Registered {
                    file: file.clone(),
                    at: node.start_byte(),
                    written: text(first, source).to_owned(),
                    prefix: given(prefix, source),
                });
            }
        });
    }
    let named = |given: &Given| matches!(given, Given::Named(_));
    let values =
        if made.values().flatten().any(named) || registered.iter().any(|r| named(&r.prefix)) {
            values(files)
        } else {
            BTreeMap::new()
        };
    let read = |given: &Given| match given {
        Given::Text(written) => Some(written.clone()),
        Given::Named(name) => values.get(name).cloned().flatten(),
        Given::Otherwise => None,
    };
    let mut out = BTreeMap::new();
    for ((file, name), own) in &made {
        // `notes.bp` is `bp` in `notes.py` or `notes/__init__.py`. A bare name is the one its imports lead to, or that name
        // when only one blueprint has it.
        let alone = made.keys().filter(|(_, n)| n == name).count() == 1;
        let module = file.trim_end_matches(".py").trim_end_matches("/__init__");
        let module = module.rsplit('/').next().unwrap_or(module);
        let says = registered
            .iter()
            .find(|r| match r.written.rsplit_once('.') {
                Some((on, last)) => last == name && on.rsplit('.').next() == Some(module),
                None => {
                    let (from, first) = imports.followed(&r.file, &r.written, r.at);
                    first == *name && (from == *file || alone && from == r.file)
                }
            })
            .map(|r| &r.prefix);
        if let Some(prefix) = says.or(own.as_ref()) {
            out.insert((file.clone(), name.clone()), read(prefix));
        }
    }
    out
}
