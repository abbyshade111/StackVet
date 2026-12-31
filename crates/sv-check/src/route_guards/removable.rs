//! The sign-in checks `sv weaken` can take out of a copy of an app, and the text of the files without them (backlog 1056;
//! ADR-190).
//!
//! `route_guards` says what is written on each route. This finds the ones among those that come out cleanly: a sign-in
//! check that is a line or a word of its own, on a page a plain `GET` can ask for.
//!
//! - Flask, and anything with its decorators: `@login_required` under `@app.route(...)`.
//! - Django: `@login_required` and `@method_decorator(login_required, name="dispatch")` on a view, `LoginRequiredMixin`
//!   among the classes a view is built on, and `login_required(...)` around it in `urls.py`.
//!
//! **A name is only where to look.** A check called `login_required` may check nothing, and one with a name of its own is
//! not found. Neither can mislead: `sv weaken` asks for the page as a stranger before and after, and says nothing of a page
//! that was not refused before, or whose answer did not change.
//!
//! A page's address is put together from the prefixes written in the code (`url_prefix=`, `include(...)`). One put together
//! wrongly is a page that is not there, which a stranger is not refused, so it is said to be not tried.

use super::{RouteLine, literal, python_route_decorator, shown, text, walk};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// What a sign-in check is called, in lower case and without underscores.
const SIGN_IN: &[&str] = &[
    "loginrequired",
    "loginrequiredmixin",
    "requirelogin",
    "requireslogin",
    "signinrequired",
    "requiresignin",
    "authrequired",
    "requireauth",
    "requiresauth",
    "authenticated",
    "authenticationrequired",
    "jwtrequired",
    "tokenrequired",
];

/// A piece of a file to take out. `was` is what must be there: a file that has changed is left as it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Edit {
    file: String,
    start: usize,
    was: String,
}

/// A check as the code writes it, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub what: String,
    pub file: String,
    pub line: usize,
}

/// A page's sign-in check, and how to take it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInCheck {
    /// What to ask for with a plain `GET`.
    pub address: String,
    /// Where the page's route is written.
    pub file: String,
    pub line: usize,
    pub written: Vec<Written>,
    edits: Vec<Edit>,
}

/// Why a page with a sign-in check is not one to try.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// Its address has a part to fill in, such as a note's number.
    PartToFillIn,
    /// It only takes requests that change something.
    OnlyChanges,
    /// More than one view has the name the route gives, or the check does not come out as a piece of its own.
    NotCleanly,
}

/// A page passed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub path: String,
    pub file: String,
    pub line: usize,
    pub why: Why,
}

/// The sign-in checks found, in file and line order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub checks: Vec<SignInCheck>,
    pub passed_over: Vec<PassedOver>,
    /// The Python files that could not be read, so whatever checks they hold were not looked for.
    pub unread: Vec<String>,
}

impl SignInCheck {
    /// The files this check is written in, each with its text once the check is gone. `read` gives a file as it is now.
    /// `None` when a file is not what it was when the check was found, or no longer reads as Python without it.
    pub fn taken_out(
        &self,
        read: &dyn Fn(&str) -> Option<String>,
    ) -> Option<BTreeMap<String, String>> {
        let mut out: BTreeMap<String, String> = BTreeMap::new();
        let mut from = BTreeMap::new();
        for edit in self.edits.iter().rev() {
            // From the end of a file to its beginning, so no edit moves the next, and none may reach into the last.
            let end = edit.start + edit.was.len();
            if from.get(&edit.file).is_some_and(|start| end > *start) {
                return None;
            }
            let now = match out.get(&edit.file) {
                Some(now) => now.clone(),
                None => read(&edit.file)?,
            };
            if now.get(edit.start..end)? != edit.was {
                return None;
            }
            from.insert(edit.file.clone(), edit.start);
            out.insert(
                edit.file.clone(),
                format!("{}{}", &now[..edit.start], &now[end..]),
            );
        }
        let reads = |text: &str| {
            super::wider::parse("python", text).is_some_and(|t| !t.root_node().has_error())
        };
        (!out.is_empty() && out.values().all(|text| reads(text))).then_some(out)
    }
}

/// The sign-in checks in the app's own Python, not counting test code.
pub fn find(listing: &sv_scan::files::Listing) -> Found {
    let mut files = Vec::new();
    let mut unread = Vec::new();
    for entry in listing.app_files() {
        if entry.language != Some("python") || listing.is_test_code(&entry.relative) {
            continue;
        }
        match entry.read_text() {
            Ok(source) => files.push((entry.relative.clone(), source)),
            Err(_) => unread.push(entry.relative.clone()),
        }
    }
    Found {
        unread,
        ..in_files(&files)
    }
}

/// `find`, in files given with their text.
pub fn in_files(files: &[(String, String)]) -> Found {
    let mut found = flask(files);
    found.extend(django(files));
    found.sort_by(|a, b| (&a.0.file, a.0.line).cmp(&(&b.0.file, b.0.line)));
    let mut out = Found::default();
    let mut unread: Vec<PassedOver> = Vec::new();
    for (route, guard) in found {
        let over = |why| PassedOver {
            path: super::shown_path(&route.path),
            file: route.file.clone(),
            line: route.line,
            why,
        };
        let Some(guard) = guard else {
            unread.push(over(Why::NotCleanly));
            continue;
        };
        let methods: Vec<&str> = route.method.split(", ").collect();
        let Some(address) = crate::unasked_routes::plain_address(&route, &methods) else {
            let reads = methods.iter().any(|m| matches!(*m, "GET" | "ANY"));
            out.passed_over.push(over(if reads {
                Why::PartToFillIn
            } else {
                Why::OnlyChanges
            }));
            continue;
        };
        // A view served at two addresses has one check, tried at the first.
        if out.checks.iter().any(|c| c.edits == guard.edits) {
            continue;
        }
        let check = SignInCheck {
            address,
            file: route.file.clone(),
            line: route.line,
            written: guard.written,
            edits: guard.edits,
        };
        let read = |name: &str| {
            files
                .iter()
                .find(|(file, _)| file == name)
                .map(|(_, source)| source.clone())
        };
        if check.taken_out(&read).is_some() {
            out.checks.push(check);
        } else {
            unread.push(over(Why::NotCleanly));
        }
    }
    out.passed_over.extend(unread);
    out
}

/// What is written on a view, and how to take it out.
#[derive(Debug, Clone, Default)]
struct Guard {
    written: Vec<Written>,
    edits: Vec<Edit>,
}

impl Guard {
    /// `written` is taken out with everything in `range`.
    fn add(&mut self, file: &str, source: &str, written: Node, range: std::ops::Range<usize>) {
        self.name(file, source, written);
        self.replace(file, source, range);
    }

    fn name(&mut self, file: &str, source: &str, written: Node) {
        self.written.push(Written {
            what: shown(text(written, source)),
            file: file.to_owned(),
            line: written.start_position().row + 1,
        });
    }

    fn replace(&mut self, file: &str, source: &str, range: std::ops::Range<usize>) {
        self.edits.push(Edit {
            file: file.to_owned(),
            start: range.start,
            was: source[range].to_owned(),
        });
        self.edits.sort();
    }
}

/// Whether a name, as the code writes it, is one a sign-in check has: `login_required`, `auth.login_required(...)`.
fn is_sign_in(written: &str) -> bool {
    let name = written.split('(').next().unwrap_or("").trim();
    let last = name.rsplit('.').next().unwrap_or("");
    SIGN_IN.contains(&last.to_lowercase().replace('_', "").as_str())
}

/// Whether a decorator is a sign-in check, or Django's `method_decorator` with nothing but one in it.
fn is_sign_in_decorator(expression: Node, source: &str) -> bool {
    let written = text(expression, source);
    if is_sign_in(written) {
        return true;
    }
    if expression.kind() != "call"
        || expression
            .child_by_field_name("function")
            .is_none_or(|f| text(f, source).rsplit('.').next() != Some("method_decorator"))
    {
        return false;
    }
    let Some(first) = expression
        .child_by_field_name("arguments")
        .and_then(|a| a.named_child(0))
    else {
        return false;
    };
    if matches!(first.kind(), "list" | "tuple") {
        let mut cursor = first.walk();
        let mut each = first.named_children(&mut cursor).peekable();
        return each.peek().is_some() && each.all(|n| is_sign_in(text(n, source)));
    }
    is_sign_in(text(first, source))
}

/// The lines a node is written on, whole, when nothing else is on them but a comment after it.
fn whole_lines(node: Node, source: &str) -> std::ops::Range<usize> {
    let start = source[..node.start_byte()].rfind('\n').map_or(0, |n| n + 1);
    let end = source[node.end_byte()..]
        .find('\n')
        .map_or(source.len(), |n| node.end_byte() + n + 1);
    start..end
}

/// The sign-in checks written on a function or a class: its decorators, and the mixins a class is built on.
fn guard_on(node: Node, definition: Node, file: &str, source: &str) -> Guard {
    let mut guard = Guard::default();
    if node.kind() == "decorated_definition" {
        let mut cursor = node.walk();
        for decorator in node.children(&mut cursor) {
            if decorator.kind() == "decorator"
                && let Some(expression) = decorator.named_child(0)
                && is_sign_in_decorator(expression, source)
            {
                let range = whole_lines(decorator, source);
                guard.add(file, source, expression, range);
            }
        }
    }
    if definition.kind() == "class_definition"
        && let Some(bases) = definition.child_by_field_name("superclasses")
    {
        let mut cursor = bases.walk();
        let each: Vec<Node> = bases.named_children(&mut cursor).collect();
        for (n, base) in each.iter().enumerate() {
            let written = text(*base, source);
            if !is_sign_in(written) {
                continue;
            }
            // With the comma after it, or the one before it when it is the last.
            let range = match (each.get(n + 1), n.checked_sub(1).map(|p| each[p])) {
                (Some(next), _) => base.start_byte()..next.start_byte(),
                (None, Some(before)) => before.end_byte()..base.end_byte(),
                (None, None) => base.byte_range(),
            };
            guard.add(file, source, *base, range);
        }
    }
    guard
}

/// A route, and what is on it: `None` when it has a sign-in check that cannot be told apart.
type OnRoute = (RouteLine, Option<Guard>);

/// Functions under a route decorator with a sign-in check on them.
fn flask(files: &[(String, String)]) -> Vec<OnRoute> {
    let prefixes = blueprint_prefixes(files);
    let mut out = Vec::new();
    for (file, source) in files {
        if !source.contains('@') {
            continue;
        }
        let Some(tree) = super::wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            if node.kind() != "decorated_definition" {
                return;
            }
            let Some(definition) = node.child_by_field_name("definition") else {
                return;
            };
            if definition.kind() != "function_definition" {
                return;
            }
            let guard = guard_on(node, definition, file, source);
            if guard.edits.is_empty() {
                return;
            }
            let mut cursor = node.walk();
            for decorator in node.children(&mut cursor) {
                let Some(expression) = decorator
                    .named_child(0)
                    .filter(|_| decorator.kind() == "decorator")
                else {
                    continue;
                };
                let Some((method, path, _)) = python_route_decorator(expression, source) else {
                    continue;
                };
                let on = expression
                    .child_by_field_name("function")
                    .and_then(|f| f.child_by_field_name("object"))
                    .map_or("", |o| text(o, source));
                let prefix = prefixes
                    .get(&(file.clone(), on.to_owned()))
                    .map_or("", String::as_str);
                out.push((
                    RouteLine {
                        file: file.clone(),
                        line: decorator.start_position().row + 1,
                        method,
                        path: joined(prefix, &path),
                        guards: Vec::new(),
                    },
                    Some(guard.clone()),
                ));
            }
        });
    }
    out
}

fn joined(prefix: &str, path: &str) -> String {
    let clean = |p: &str| {
        p.trim_start_matches('^')
            .trim_start_matches('/')
            .trim_end_matches('$')
            .to_owned()
    };
    let (prefix, path) = (clean(prefix), clean(path));
    let between = if prefix.is_empty() || prefix.ends_with('/') || path.is_empty() {
        ""
    } else {
        "/"
    };
    format!("/{prefix}{between}{path}")
}

/// The value of a call's argument `name`, when it is written as a plain string.
fn named_literal(call: Node, name: &str, source: &str) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .filter(|a| a.kind() == "keyword_argument")
        .find(|a| {
            a.child_by_field_name("name")
                .is_some_and(|n| text(n, source) == name)
        })
        .and_then(|a| literal(a.child_by_field_name("value")?, source))
}

/// What each blueprint's addresses begin with, by its file and its name there: `Blueprint(..., url_prefix="/x")`, and
/// what `register_blueprint(notes.bp, url_prefix="/x")` says instead, which wins, as it does in Flask.
fn blueprint_prefixes(files: &[(String, String)]) -> BTreeMap<(String, String), String> {
    let mut made: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    let mut registered: Vec<(String, String, String)> = Vec::new();
    for (file, source) in files {
        if !source.contains("lueprint") && !source.contains("APIRouter") {
            continue;
        }
        let Some(tree) = super::wider::parse("python", source) else {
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
                    Some("Blueprint") => named_literal(right, "url_prefix", source),
                    Some("APIRouter") => named_literal(right, "prefix", source),
                    _ => return,
                };
                made.insert((file.clone(), text(left, source).to_owned()), prefix);
            } else if node.kind() == "call"
                && let Some(function) = node.child_by_field_name("function")
                && text(function, source).ends_with(".register_blueprint")
                && let Some(prefix) = named_literal(node, "url_prefix", source)
                && let Some(first) = node
                    .child_by_field_name("arguments")
                    .and_then(|a| a.named_child(0))
            {
                registered.push((file.clone(), text(first, source).to_owned(), prefix));
            }
        });
    }
    let mut out: BTreeMap<(String, String), String> = BTreeMap::new();
    for ((file, name), prefix) in &made {
        // `notes.bp` is `bp` in `notes.py` or `notes/__init__.py`; a bare name is that name, when only one blueprint has it.
        let alone = made.keys().filter(|(_, n)| n == name).count() == 1;
        let module = file.trim_end_matches(".py").trim_end_matches("/__init__");
        let module = module.rsplit('/').next().unwrap_or(module);
        let says = registered
            .iter()
            .find(|(from, written, _)| match written.rsplit_once('.') {
                Some((on, last)) => last == name && on.rsplit('.').next() == Some(module),
                None => written == name && (alone || from == file),
            });
        if let Some(prefix) = says.map(|(_, _, p)| p).or(prefix.as_ref()) {
            out.insert((file.clone(), name.clone()), prefix.clone());
        }
    }
    out
}

/// A function or a class at the top of a file, and the sign-in checks on it.
struct View {
    file: String,
    guard: Guard,
}

/// Django's routes whose view has a sign-in check on it, or around it in `urls.py`.
fn django(files: &[(String, String)]) -> Vec<OnRoute> {
    let urls: Vec<&(String, String)> = files
        .iter()
        .filter(|(file, _)| file.rsplit('/').next() == Some("urls.py"))
        .collect();
    if urls.is_empty() {
        return Vec::new();
    }
    let views = views(files);
    let mut included: BTreeMap<&str, Vec<(&str, String)>> = BTreeMap::new();
    let mut routes: Vec<(&str, usize, String, Option<Guard>)> = Vec::new();
    for (file, source) in &urls {
        let Some(tree) = super::wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            if node.kind() != "call"
                || node
                    .child_by_field_name("function")
                    .is_none_or(|f| !matches!(text(f, source), "path" | "re_path" | "url"))
            {
                return;
            }
            let Some(arguments) = node.child_by_field_name("arguments") else {
                return;
            };
            let Some(path) = arguments.named_child(0).and_then(|a| literal(a, source)) else {
                return;
            };
            let Some(view) = arguments.named_child(1) else {
                return;
            };
            if let Some(module) = included_module(view, source) {
                let ends = format!("{}.py", module.replace('.', "/"));
                for (other, _) in &urls {
                    if *other == ends || other.ends_with(&format!("/{ends}")) {
                        included
                            .entry(other)
                            .or_default()
                            .push((file, path.clone()));
                    }
                }
                return;
            }
            let (guard, name) = around(view, file, source);
            let line = node.start_position().row + 1;
            match view_named(&views, name, file) {
                Some(Some(on_view)) => {
                    let mut guard = guard;
                    guard.written.extend(on_view.guard.written.clone());
                    guard.edits.extend(on_view.guard.edits.clone());
                    guard.edits.sort();
                    if !guard.edits.is_empty() {
                        routes.push((file, line, path, Some(guard)));
                    }
                }
                // Several views of that name: said only when one of them has a check on it.
                Some(None) => routes.push((file, line, path, None)),
                None if !guard.edits.is_empty() => routes.push((file, line, path, Some(guard))),
                None => {}
            }
        });
    }
    routes
        .into_iter()
        .map(|(file, line, path, guard)| {
            (
                RouteLine {
                    file: file.to_owned(),
                    line,
                    method: "ANY".to_owned(),
                    path: joined(&django_prefix(&included, file, 0), &path),
                    guards: Vec::new(),
                },
                guard,
            )
        })
        .collect()
}

/// What the addresses of a `urls.py` begin with, by the files that include it.
fn django_prefix(included: &BTreeMap<&str, Vec<(&str, String)>>, file: &str, deep: u8) -> String {
    // Two files that include each other would go around for ever.
    match included.get(file).and_then(|by| by.first()) {
        Some((by, prefix)) if deep < 8 => {
            let before = django_prefix(included, by, deep + 1);
            joined(&before, prefix)
        }
        _ => String::new(),
    }
}

/// The module `include("notes.urls")` or `include(("notes.urls", "notes"))` names.
fn included_module(view: Node, source: &str) -> Option<String> {
    if view.kind() != "call" || text(view.child_by_field_name("function")?, source) != "include" {
        return None;
    }
    let mut first = view.child_by_field_name("arguments")?.named_child(0)?;
    if first.kind() == "tuple" {
        first = first.named_child(0)?;
    }
    // One given some other way is an `include` all the same, and no view.
    Some(literal(first, source).unwrap_or_default())
}

/// The sign-in checks wrapped around a view in `urls.py`, and the view's own name.
fn around<'s>(view: Node, file: &str, source: &'s str) -> (Guard, &'s str) {
    let mut guard = Guard::default();
    let mut view = view;
    while view.kind() == "call" {
        let Some(function) = view.child_by_field_name("function") else {
            break;
        };
        let called = text(function, source);
        if called.ends_with("as_view") {
            view = function.child_by_field_name("object").unwrap_or(function);
            break;
        }
        let Some(inner) = view
            .child_by_field_name("arguments")
            .and_then(|a| a.named_child(0))
        else {
            break;
        };
        if is_sign_in(called) {
            guard.name(file, source, function);
            guard.replace(file, source, view.start_byte()..inner.start_byte());
            guard.replace(file, source, inner.end_byte()..view.end_byte());
        }
        view = inner;
    }
    let name = text(view, source).rsplit('.').next().unwrap_or("");
    (guard, name)
}

/// Every function and class at the top of a file, by name.
fn views(files: &[(String, String)]) -> BTreeMap<String, Vec<View>> {
    let mut out: BTreeMap<String, Vec<View>> = BTreeMap::new();
    for (file, source) in files {
        let Some(tree) = super::wider::parse("python", source) else {
            continue;
        };
        let root = tree.root_node();
        let mut cursor = root.walk();
        for node in root.named_children(&mut cursor) {
            let definition = if node.kind() == "decorated_definition" {
                node.child_by_field_name("definition")
            } else {
                Some(node)
            };
            let Some(definition) = definition
                .filter(|d| matches!(d.kind(), "function_definition" | "class_definition"))
            else {
                continue;
            };
            let Some(name) = definition.child_by_field_name("name") else {
                continue;
            };
            out.entry(text(name, source).to_owned())
                .or_default()
                .push(View {
                    file: file.clone(),
                    guard: guard_on(node, definition, file, source),
                });
        }
    }
    out
}

/// The view a `urls.py` means by a name: the only one there is, or the only one in its own folder. `Some(None)` when that
/// does not settle it and one of them has a sign-in check, and `None` when there is none.
fn view_named<'v>(
    views: &'v BTreeMap<String, Vec<View>>,
    name: &str,
    urls: &str,
) -> Option<Option<&'v View>> {
    let all = views.get(name)?;
    if let [one] = &all[..] {
        return Some(Some(one));
    }
    let folder = urls.rsplit_once('/').map_or("", |(folder, _)| folder);
    let near: Vec<&View> = all
        .iter()
        .filter(|v| {
            folder.is_empty() && !v.file.contains('/')
                || !folder.is_empty() && v.file.starts_with(&format!("{folder}/"))
        })
        .collect();
    if let [one] = near[..] {
        return Some(Some(one));
    }
    all.iter()
        .any(|v| !v.guard.edits.is_empty())
        .then_some(None)
}

#[cfg(test)]
#[path = "removable_tests.rs"]
mod tests;
