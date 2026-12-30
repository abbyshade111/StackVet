//! What a `.tf` file takes from beside it (backlog 1044): a local value (`local.containers`), and a file of the folder
//! that is named as it is written (`file("web.json")`). Nothing else is followed. A variable's default stays unread, since
//! what is deployed may be given another.

use crate::hcl::{Attribute, DEEPEST, Item, Member, Value};
use crate::terraform_source::{Source, is_override};
use crate::unit::dir_of;
use std::collections::{BTreeMap, BTreeSet};
use sv_scan::files::Listing;

/// The values copied out of local values in one folder, at most: a local that names two of the next, sixty deep, is a
/// small file and no end of values.
const MOST_COPIED: usize = 200_000;

/// A value, and where it is written.
#[derive(Debug, Clone, Copy)]
pub struct Written<'a> {
    pub value: &'a Value,
    pub file: &'a str,
    pub line: usize,
}

/// `None` for a name that two files set, which Terraform refuses.
type Locals<'a> = BTreeMap<&'a str, Option<(&'a str, &'a Attribute)>>;

/// What the files of the folder set, for each folder: the files of one are one module.
pub struct Follow<'a> {
    locals: BTreeMap<&'a str, Locals<'a>>,
    /// The folders another calls as a module, which Terraform then runs from somewhere else.
    called: BTreeSet<String>,
    listing: &'a Listing,
    copied: usize,
}

impl<'a> Follow<'a> {
    pub fn new(sources: &'a [Source], listing: &'a Listing) -> Follow<'a> {
        let mut locals: BTreeMap<&str, Locals> = BTreeMap::new();
        let mut called = BTreeSet::new();
        // An override's value takes the place of the other files', so each is taken after them, by name.
        for overriding in [false, true] {
            for source in sources
                .iter()
                .filter(|s| is_override(&s.file) == overriding)
            {
                let here = locals.entry(dir_of(&source.file)).or_default();
                let mut set_here = BTreeSet::new();
                for block in &source.body.blocks {
                    if block.kind == "module"
                        && let Some(Value::Text(from)) =
                            block.body.attribute("source").map(|a| &a.value)
                        && from.starts_with('.')
                    {
                        called.extend(beside(dir_of(&source.file), from));
                    }
                    if block.kind != "locals" {
                        continue;
                    }
                    for set in &block.body.attributes {
                        let twice = !set_here.insert(set.name.as_str())
                            || (!overriding && here.contains_key(set.name.as_str()));
                        here.insert(&set.name, (!twice).then_some((&source.file, set)));
                    }
                }
            }
        }
        Follow {
            locals,
            called,
            listing,
            copied: 0,
        }
    }

    /// The value itself, or what a local value it names is set to, through as many as it takes.
    pub fn local<'v>(&self, from: Written<'v>) -> Written<'v>
    where
        'a: 'v,
    {
        let Some(here) = self.locals.get(dir_of(from.file)) else {
            return from;
        };
        let mut at = from;
        // As many steps as there are names is as many as it can take, unless one leads back to itself.
        for _ in 0..DEEPEST {
            let Value::Unread(written) = at.value else {
                return at;
            };
            let Some(Some((file, set))) = written
                .strip_prefix("local.")
                .and_then(|name| here.get(name))
            else {
                return at;
            };
            at = Written {
                value: &set.value,
                file,
                line: set.line,
            };
        }
        from
    }

    /// `written` with each local value in it filled in. A value that another file sets is put on the line that names
    /// it, so that every line of the result is one of `written.file`.
    pub fn filled(&mut self, written: Written) -> Value {
        self.fill(written, 0, false)
    }

    fn fill(&mut self, from: Written, depth: usize, copying: bool) -> Value {
        if copying {
            self.copied += 1;
        }
        if depth > DEEPEST || self.copied > MOST_COPIED {
            return Value::Unread("a local value that goes further than cv follows".to_owned());
        }
        let inner = |value, line| Written {
            value,
            file: from.file,
            line,
        };
        match from.value {
            Value::Unread(_) => {
                let to = self.local(from);
                if matches!(to.value, Value::Unread(_)) {
                    return to.value.clone();
                }
                let value = self.fill(to, depth + 1, true);
                if to.file == from.file {
                    value
                } else {
                    on_line(value, from.line)
                }
            }
            Value::List(items) => Value::List(
                items
                    .iter()
                    .map(|item| Item {
                        line: item.line,
                        value: self.fill(inner(&item.value, item.line), depth + 1, copying),
                    })
                    .collect(),
            ),
            Value::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|m| Member {
                        key: m.key.clone(),
                        line: m.line,
                        value: self.fill(inner(&m.value, m.line), depth + 1, copying),
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The file of the folder that `name`, given to `file` or `templatefile` in `from`, is, and its text, or why it was
    /// not read.
    pub fn file(&self, name: &Value, from: &str) -> Result<(String, String), String> {
        let written = match name {
            Value::Text(text) | Value::Template(text) => text.as_str(),
            other => {
                return Err(format!(
                    "it comes from a file named by `{}`",
                    other.written()
                ));
            }
        };
        let dir = dir_of(from);
        let path = match written.strip_prefix("${path.module}/") {
            Some(path) => path,
            // Any other name is found from where Terraform is run, which is this folder unless another calls it.
            None if self.called.contains(dir) => {
                return Err(format!(
                    "it comes from the file `{written}`, and which that is depends on the folder that calls this one"
                ));
            }
            None => written.strip_prefix("${path.root}/").unwrap_or(written),
        };
        let there = (!path.contains(['$', '%', '\\', '~']) && !path.starts_with('/'))
            .then(|| beside(dir, path))
            .flatten()
            .and_then(|path| self.listing.app_files().find(|f| f.relative == path));
        let Some(entry) = there else {
            return Err(format!(
                "it comes from the file `{written}`, which cv does not find in this folder"
            ));
        };
        match entry.read_text() {
            Ok(text) => Ok((entry.relative.clone(), text)),
            Err(why) => Err(format!(
                "it comes from the file `{}`, and cv could not read that: {}",
                entry.relative,
                why.explain()
            )),
        }
    }
}

/// `path` from the folder `dir`, as the listing writes it, or `None` when it leads out of the folder checked.
fn beside(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

fn on_line(value: Value, line: usize) -> Value {
    match value {
        Value::List(items) => Value::List(
            items
                .into_iter()
                .map(|item| Item {
                    line,
                    value: on_line(item.value, line),
                })
                .collect(),
        ),
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|m| Member {
                    key: m.key,
                    line,
                    value: on_line(m.value, line),
                })
                .collect(),
        ),
        other => other,
    }
}
