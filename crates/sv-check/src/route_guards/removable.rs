//! The sign-in checks `sv weaken` can take out of a copy of an app, and the text of the files without them (backlog 1056;
//! ADR-190).
//!
//! `route_guards` says what is written on each route. This finds the ones among those that come out cleanly: a sign-in
//! check that is a line or a word of its own, on a page a plain `GET` can ask for.
//!
//! - Flask, and anything with its decorators: `@login_required` under `@app.route(...)`.
//! - Flask's views written as classes: `decorators = [login_required]` in one given its address by
//!   `add_url_rule(..., view_func=...)`, or by a helper of the app's own that is called the same way.
//! - Django: `@login_required` and `@method_decorator(login_required, name="dispatch")` on a view, `LoginRequiredMixin`
//!   among the classes a view is built on, and `login_required(...)` around it in `urls.py`.
//! - Express: `requireAuth` between a route's address and its handler, and one on a whole group of pages,
//!   `router.use(requireAuth)` (`express`; backlog 1075).
//!
//! **A name is only where to look.** A check called `login_required` may check nothing, and one with a name of its own is
//! not found. Neither can mislead: `sv weaken` asks for the page as a stranger before and after, and says nothing of a page
//! that was not refused before, or whose answer did not change.
//!
//! A page's address is put together from the prefixes written in the code (`url_prefix=`, `include(...)`). One put together
//! wrongly is a page that is not there, which a stranger is not refused, so it is said to be not tried.
//!
//! **What is seen and cannot be used is said.** Every sign-in check written on a function or a class is counted, and one
//! that no page found here leads to is in `Found::on_no_page`, so a way of writing pages this does not read is not silent.

use super::{RouteLine, literal, python_route_decorator, shown, text, walk};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

mod blueprints;
mod express;
pub mod records;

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
    /// What to ask for with a plain `GET`. One about a record may cite a value the setup step prints (`records`).
    /// For a check on a group of pages, what their addresses begin with.
    pub address: String,
    /// The page's path as the code writes it.
    pub path: String,
    /// The same address at a record that is not there, for a page about one.
    pub made_up: Option<String>,
    /// Where the page's route is written.
    pub file: String,
    pub line: usize,
    pub written: Vec<Written>,
    /// For a check on a group of pages, those to ask for.
    pub group: Option<Vec<GroupPage>>,
    edits: Vec<Edit>,
    /// Whether another check is in front of it, so that taking this one out may well show nothing.
    behind: bool,
}

/// A page behind a check on a group of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupPage {
    pub address: String,
    pub path: String,
    pub made_up: Option<String>,
}

/// The most pages of one group asked for, so that one large group leaves room for the others.
const MOST_OF_A_GROUP: usize = 20;

/// Why a page with a sign-in check is not one to try.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// Its address has a part to fill in, such as a note's number.
    PartToFillIn,
    /// It only takes requests that change something.
    OnlyChanges,
    /// Its address begins with something the code does not say.
    AddressNotKnown,
    /// More than one view has the name the route gives, or the check does not come out as a piece of its own.
    NotCleanly,
    /// It is on a group of pages, and none of them is one to ask for.
    NoPageToAsk,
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
    /// The sign-in checks written on something no page found here leads to.
    pub on_no_page: Vec<Written>,
    /// How the pages about one kind of record begin, for each kind `records` names none of, in the order found.
    pub kinds_unnamed: Vec<String>,
    /// The lines of `records` that no page begins like.
    pub records_unused: Vec<String>,
    /// Every page about a record that `records` names one of, with a sign-in check seen on it or not, in file and line
    /// order: what `sv weaken` asks for as two people (ADR-196).
    pub about_records: Vec<GroupPage>,
    /// The files of code that could not be read, so whatever checks they hold were not looked for.
    pub unread: Vec<String>,
}

impl SignInCheck {
    /// The pages to ask for: the address of each, and the same at a record that is not there.
    pub fn pages(&self) -> Vec<(&str, Option<&str>)> {
        match &self.group {
            Some(pages) => pages
                .iter()
                .map(|p| (p.address.as_str(), p.made_up.as_deref()))
                .collect(),
            None => vec![(&self.address, self.made_up.as_deref())],
        }
    }

    /// The files this check is written in, each with its text once the check is gone. `read` gives a file as it is now.
    /// `None` when a file is not what it was when the check was found, or no longer reads as code without it.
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
        let reads = |file: &str, text: &str| {
            super::wider::parse(express::key(file).unwrap_or("python"), text)
                .is_some_and(|t| !t.root_node().has_error())
        };
        (!out.is_empty() && out.iter().all(|(file, text)| reads(file, text))).then_some(out)
    }
}

/// The sign-in checks in the app's own Python, JavaScript, and TypeScript, not counting test code.
/// A page about one record is one to try when `records` names a record it begins like.
pub fn find(listing: &sv_scan::files::Listing, records: &[records::Record]) -> Found {
    let mut files = Vec::new();
    let mut unread = Vec::new();
    for entry in listing.app_files() {
        if !matches!(entry.language, Some("python" | "javascript" | "typescript"))
            || listing.is_test_code(&entry.relative)
        {
            continue;
        }
        match entry.read_text() {
            Ok(source) => files.push((entry.relative.clone(), source)),
            Err(_) => unread.push(entry.relative.clone()),
        }
    }
    Found {
        unread,
        ..in_files(&files, records)
    }
}

/// `find`, in files given with their text.
pub fn in_files(files: &[(String, String)], records: &[records::Record]) -> Found {
    let python: Vec<(String, String)> = files
        .iter()
        .filter(|(file, _)| express::key(file).is_none())
        .cloned()
        .collect();
    let views = views(&python);
    let imports = blueprints::Imports::of(&python);
    let mut found = flask(&python, &views, &imports);
    found.extend(django(&python, &views, &imports));
    let express = express::read(files);
    found.extend(express.pages);
    found.sort_by(|a, b| (&a.route.file, a.route.line).cmp(&(&b.route.file, b.route.line)));
    let about_records = about_records(&found, records);
    found.retain(|page| !page.has_no_check());
    let on_a_page: BTreeSet<(&str, usize)> = found
        .iter()
        .flat_map(|page| match &page.guard {
            On::One(guard) => &guard.written,
            On::Several(written) => written,
        })
        .chain(express.groups.iter().flat_map(|g| &g.guard.written))
        .map(|w| (w.file.as_str(), w.line))
        .collect();
    let mut out = Found {
        on_no_page: written_anywhere(&python)
            .into_iter()
            .chain(express.written.iter().cloned())
            .filter(|w| !on_a_page.contains(&(w.file.as_str(), w.line)))
            .collect(),
        about_records,
        ..Found::default()
    };
    let mut not_cleanly: Vec<PassedOver> = Vec::new();
    // The pages with a part to fill in that no record fills, with what would take each one's check out.
    let mut to_fill_in: Vec<(PassedOver, Option<String>, &[Edit])> = Vec::new();
    let read = |name: &str| {
        files
            .iter()
            .find(|(file, _)| file == name)
            .map(|(_, source)| source.clone())
    };
    for page in &found {
        let route = &page.route;
        // A check whose address is known once is not one whose address is not known.
        if let On::One(guard) = &page.guard
            && !page.address_known
            && found.iter().any(|other| {
                other.address_known && matches!(&other.guard, On::One(g) if g.edits == guard.edits)
            })
        {
            continue;
        }
        let over = |why| PassedOver {
            path: super::shown_path(&route.path),
            file: route.file.clone(),
            line: route.line,
            why,
        };
        let On::One(guard) = &page.guard else {
            not_cleanly.push(over(Why::NotCleanly));
            continue;
        };
        let methods: Vec<&str> = route.method.split(", ").collect();
        let plain = crate::unasked_routes::plain_address(route, &methods);
        if plain.is_none() && !methods.iter().any(|m| matches!(*m, "GET" | "ANY")) {
            out.passed_over.push(over(Why::OnlyChanges));
            continue;
        }
        let at = plain
            .is_none()
            .then(|| records::at_a_record(&route.path, records));
        let (address, made_up) = match (plain, at.flatten()) {
            _ if !page.address_known => {
                out.passed_over.push(over(Why::AddressNotKnown));
                continue;
            }
            (Some(address), _) => (address, None),
            (None, Some(at)) => (at.address, Some(at.made_up)),
            (None, None) => {
                to_fill_in.push((
                    over(Why::PartToFillIn),
                    records::kind(&route.path),
                    &guard.edits,
                ));
                continue;
            }
        };
        // A view served at two addresses has one check, tried at the first.
        if out.checks.iter().any(|c| c.edits == guard.edits) {
            continue;
        }
        let check = SignInCheck {
            address,
            path: super::shown_path(&route.path),
            made_up,
            file: route.file.clone(),
            line: route.line,
            written: guard.written.clone(),
            group: None,
            edits: guard.edits.clone(),
            behind: page.behind,
        };
        if check.taken_out(&read).is_some() {
            out.checks.push(check);
        } else {
            not_cleanly.push(over(Why::NotCleanly));
        }
    }
    let mut asked_for: Vec<&[Edit]> = Vec::new();
    for (over, kind, edits) in to_fill_in {
        // The same check is tried at another of its addresses.
        if out.checks.iter().any(|c| c.edits == edits) {
            continue;
        }
        // One line is enough for a check at two addresses, so the second is not asked for.
        if let Some(kind) = kind.filter(|_| !asked_for.contains(&edits)) {
            asked_for.push(edits);
            if !out.kinds_unnamed.contains(&kind) {
                out.kinds_unnamed.push(kind);
            }
        }
        out.passed_over.push(over);
    }
    for group in &express.groups {
        match on_a_group(group, records, &read) {
            // One given to two addresses is tried at the first.
            Ok(check) if out.checks.iter().any(|c| c.edits == check.edits) => {}
            Ok(check) => out.checks.push(check),
            Err(over) => {
                // A line for each kind of record in it would give it pages to ask for.
                if over.why == Why::NoPageToAsk {
                    for kind in group.routes.iter().filter_map(|r| records::kind(&r.path)) {
                        if !out.kinds_unnamed.contains(&kind) {
                            out.kinds_unnamed.push(kind);
                        }
                    }
                }
                out.passed_over.push(over);
            }
        }
    }
    // First the checks on most pages, and last those another check is in front of.
    out.checks.sort_by(|a, b| {
        let key = |c: &SignInCheck| (c.behind, c.group.is_none(), c.file.clone(), c.line);
        key(a).cmp(&key(b))
    });
    out.passed_over
        .sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    out.passed_over.extend(not_cleanly);
    // A check whose address is not known in two ways is said once.
    let mut said = BTreeSet::new();
    out.passed_over
        .retain(|p| said.insert((p.why, p.path.clone(), p.file.clone(), p.line)));
    out.records_unused = records
        .iter()
        .filter(|record| {
            !found
                .iter()
                .map(|page| &page.route)
                .chain(express.groups.iter().flat_map(|g| &g.routes))
                .any(|route| {
                    records::at_a_record(&route.path, std::slice::from_ref(record)).is_some()
                })
        })
        .map(|record| record.written.clone())
        .collect();
    out
}

/// Those of `found` that a plain `GET` can ask for at one of `records`, each address once.
fn about_records(found: &[OnRoute], records: &[records::Record]) -> Vec<GroupPage> {
    let mut out: Vec<GroupPage> = Vec::new();
    for page in found.iter().filter(|p| p.address_known) {
        let read = page.route.method.split(", ");
        if !read.into_iter().any(|m| matches!(m, "GET" | "ANY")) {
            continue;
        }
        if let Some(at) = records::at_a_record(&page.route.path, records)
            && !out.iter().any(|had| had.address == at.address)
        {
            out.push(GroupPage {
                address: at.address,
                path: super::shown_path(&page.route.path),
                made_up: Some(at.made_up),
            });
        }
    }
    out
}

/// The check on a group of pages, with those of them a plain `GET` can ask for; or why it is passed over.
fn on_a_group(
    group: &express::Group,
    records: &[records::Record],
    read: &dyn Fn(&str) -> Option<String>,
) -> Result<SignInCheck, PassedOver> {
    // One at two addresses is named by the one that has a page to ask for.
    let known = || {
        let at = |(under, behind): &(Option<String>, bool)| Some((under.clone()?, *behind));
        group.places.iter().filter_map(at)
    };
    let over = |why| PassedOver {
        path: super::shown_path(&known().next().unwrap_or_default().0),
        file: group.file.clone(),
        line: group.line,
        why,
    };
    if known().next().is_none() {
        return Err(over(Why::AddressNotKnown));
    }
    let mut pages: Vec<GroupPage> = Vec::new();
    let mut named = None;
    for route in &group.routes {
        let asked = match crate::unasked_routes::plain_address(route, &[&route.method]) {
            Some(address) => Some((address, None)),
            None if matches!(route.method.as_str(), "GET" | "ANY") => {
                records::at_a_record(&route.path, records).map(|at| (at.address, Some(at.made_up)))
            }
            None => None,
        };
        if let Some((address, made_up)) = asked
            && pages.len() < MOST_OF_A_GROUP
            && !pages.iter().any(|p| p.address == address)
        {
            let of_it = |at: &(String, bool)| express::is_under(&route.path, &at.0, false);
            named = named.or_else(|| known().find(of_it));
            pages.push(GroupPage {
                address,
                path: super::shown_path(&route.path),
                made_up,
            });
        }
    }
    let Some((under, behind)) = named else {
        return Err(over(Why::NoPageToAsk));
    };
    let check = SignInCheck {
        address: under.clone(),
        path: super::shown_path(&under),
        made_up: None,
        file: group.file.clone(),
        line: group.line,
        written: group.guard.written.clone(),
        group: Some(pages),
        edits: group.guard.edits.clone(),
        behind,
    };
    if check.taken_out(read).is_none() {
        return Err(over(Why::NotCleanly));
    }
    Ok(check)
}

/// Every sign-in check written on a function or a class, wherever it is.
fn written_anywhere(files: &[(String, String)]) -> Vec<Written> {
    let mut out = Vec::new();
    for (file, source) in files {
        let Some(tree) = super::wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            let definition = match node.kind() {
                "decorated_definition" => node.child_by_field_name("definition"),
                // One with decorators was read with them.
                "class_definition"
                    if node
                        .parent()
                        .is_none_or(|p| p.kind() != "decorated_definition") =>
                {
                    Some(node)
                }
                _ => None,
            };
            if let Some(definition) = definition {
                out.extend(guard_on(node, definition, file, source).written);
            }
        });
    }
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

    /// This one and what is written on the view itself.
    fn and(mut self, on_view: &Guard) -> Guard {
        self.written.extend(on_view.written.iter().cloned());
        self.edits.extend(on_view.edits.iter().cloned());
        self.edits.sort();
        self
    }

    /// The sign-in checks among the things in a list, each with the comma after it, or the one before it when it is the last.
    fn out_of(&mut self, list: Node, file: &str, source: &str) {
        let mut cursor = list.walk();
        let each: Vec<Node> = list.named_children(&mut cursor).collect();
        for (n, one) in each.iter().enumerate() {
            if !is_sign_in(text(*one, source)) {
                continue;
            }
            let range = match (each.get(n + 1), n.checked_sub(1).map(|p| each[p])) {
                (Some(next), _) => one.start_byte()..next.start_byte(),
                (None, Some(before)) => before.end_byte()..one.end_byte(),
                (None, None) => one.byte_range(),
            };
            self.add(file, source, *one, range);
        }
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
    if definition.kind() == "class_definition" {
        for list in [
            definition.child_by_field_name("superclasses"),
            decorators_of(definition, source),
        ]
        .into_iter()
        .flatten()
        {
            guard.out_of(list, file, source);
        }
    }
    guard
}

/// The list in `decorators = [...]`, which Flask puts around a view written as a class.
fn decorators_of<'t>(class: Node<'t>, source: &str) -> Option<Node<'t>> {
    let body = class.child_by_field_name("body")?;
    let mut cursor = body.walk();
    body.named_children(&mut cursor)
        .filter_map(|line| line.named_child(0))
        .filter(|a| a.kind() == "assignment")
        .find(|a| {
            a.child_by_field_name("left")
                .is_some_and(|left| text(left, source) == "decorators")
        })
        .and_then(|a| a.child_by_field_name("right"))
        .filter(|list| list.kind() == "list")
}

/// The sign-in check on a page.
#[derive(Clone)]
enum On {
    One(Guard),
    /// It is on one of several views with the name the route gives, and which is meant cannot be told.
    Several(Vec<Written>),
}

struct OnRoute {
    route: RouteLine,
    guard: On,
    address_known: bool,
    /// Whether a check on a group of pages is in front of this one too.
    behind: bool,
}

impl OnRoute {
    /// Whether no sign-in check was seen on it.
    fn has_no_check(&self) -> bool {
        matches!(&self.guard, On::One(guard) if guard.edits.is_empty() && guard.written.is_empty())
    }
}

/// Functions under a route decorator, with the sign-in check on each, and views given their address by a call.
fn flask(
    files: &[(String, String)],
    views: &BTreeMap<String, Vec<View>>,
    imports: &blueprints::Imports,
) -> Vec<OnRoute> {
    let prefixes = blueprints::prefixes(files, imports);
    let on_blueprint = |file: &str, line: usize, on: Node, source: &str, method, path: &str| {
        let made = imports.followed(file, text(on, source), on.start_byte());
        // Not a blueprint the app makes, or one with no prefix: the address as it is written.
        let prefix = prefixes.get(&made).cloned().unwrap_or(Some(String::new()));
        (
            RouteLine {
                file: file.to_owned(),
                line,
                method,
                path: under(prefix.as_deref().unwrap_or(""), path),
                guards: Vec::new(),
            },
            prefix.is_some(),
        )
    };
    let mut out = Vec::new();
    for (file, source) in files {
        if !source.contains('@') && !source.contains("view_func") {
            continue;
        }
        let Some(tree) = super::wider::parse("python", source) else {
            continue;
        };
        walk(tree.root_node(), &mut |node| {
            if node.kind() == "call" {
                for (on, line, method, path, guard) in given_by_a_call(node, file, source, views) {
                    let (route, address_known) =
                        on_blueprint(file, line, on, source, method, &path);
                    out.push(OnRoute {
                        route,
                        guard,
                        address_known,
                        behind: false,
                    });
                }
                return;
            }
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
                    .unwrap_or(expression);
                let line = decorator.start_position().row + 1;
                let (route, address_known) = on_blueprint(file, line, on, source, method, &path);
                out.push(OnRoute {
                    route,
                    guard: On::One(guard.clone()),
                    address_known,
                    behind: false,
                });
            }
        });
    }
    out
}

/// The addresses a call gives a view, and the sign-in check on it: `bp.add_url_rule("/notes", view_func=Notes.as_view("notes"))`,
/// or a helper of the app's own given the blueprint first and the addresses in a list.
fn given_by_a_call<'t>(
    call: Node<'t>,
    file: &str,
    source: &str,
    views: &BTreeMap<String, Vec<View>>,
) -> Vec<(Node<'t>, usize, String, String, On)> {
    let (Some(view), Some(function), Some(arguments)) = (
        argument(call, "view_func", source),
        call.child_by_field_name("function"),
        call.child_by_field_name("arguments"),
    ) else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    let mut first = None;
    let mut cursor = arguments.walk();
    for given in arguments.named_children(&mut cursor) {
        let value = if given.kind() == "keyword_argument" {
            given.child_by_field_name("value")
        } else {
            first = first.or(Some(given));
            Some(given)
        };
        let Some(value) = value else {
            continue;
        };
        let mut inside = value.walk();
        let each: Vec<Node> = if matches!(value.kind(), "list" | "tuple") {
            value.named_children(&mut inside).collect()
        } else {
            vec![value]
        };
        paths.extend(
            each.into_iter()
                .filter_map(|n| literal(n, source))
                .filter(|p| p.starts_with('/')),
        );
    }
    let on = if text(function, source).ends_with(".add_url_rule") {
        function.child_by_field_name("object")
    } else {
        first
    };
    let Some(on) = on else {
        return Vec::new();
    };
    let (around, name) = around(view, file, source);
    let mut method = None;
    let guard = match view_named(views, name, file) {
        Some(Some(view)) => {
            method = view.method;
            On::One(around.and(&view.guard))
        }
        Some(None) => On::Several(written_on(views, name)),
        None => On::One(around),
    };
    // `methods=` on the call wins, then what the class answers, then Flask's own `GET`.
    let method = match argument(call, "methods", source) {
        Some(list) if !text(list, source).to_uppercase().contains("GET") => "POST",
        Some(_) => "GET",
        None => method.unwrap_or("GET"),
    };
    let line = call.start_position().row + 1;
    paths
        .into_iter()
        .map(|path| (on, line, method.to_owned(), path, guard.clone()))
        .collect()
}

/// A page's address under a blueprint, put together as Flask does: `/` under `/team` is `/team/`. Asked for without its
/// last `/`, Flask only sends the visitor on to it, which would look like a page that turns a stranger away.
fn under(prefix: &str, path: &str) -> String {
    if path.is_empty() || prefix.is_empty() {
        return format!("{prefix}{path}");
    }
    format!(
        "{}/{}",
        prefix.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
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

/// The value of a call's argument `name`.
fn argument<'t>(call: Node<'t>, name: &str, source: &str) -> Option<Node<'t>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .filter(|a| a.kind() == "keyword_argument")
        .find(|a| {
            a.child_by_field_name("name")
                .is_some_and(|n| text(n, source) == name)
        })
        .and_then(|a| a.child_by_field_name("value"))
}

/// A function or a class at the top of a file, and the sign-in checks on it.
struct View {
    file: String,
    guard: Guard,
    /// For a class with a function for each kind of request: `GET` when it has one for that, and `POST` when it has not.
    method: Option<&'static str>,
    /// Django's own word that it takes only requests that change something: `@require_POST`, or `@require_http_methods`
    /// with no `GET` among them.
    only_changes: bool,
}

/// What `View::only_changes` says of a function or a class with decorators.
fn takes_only_changes(node: Node, source: &str) -> bool {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|d| d.kind() == "decorator")
        .filter_map(|d| d.named_child(0))
        .any(|expression| {
            let called = expression
                .child_by_field_name("function")
                .unwrap_or(expression);
            match text(called, source).rsplit('.').next() {
                Some("require_POST") => true,
                // One given its methods by a name says nothing here.
                Some("require_http_methods") => expression
                    .child_by_field_name("arguments")
                    .and_then(|a| a.named_child(0))
                    .filter(|list| matches!(list.kind(), "list" | "tuple"))
                    .is_some_and(|list| {
                        let mut cursor = list.walk();
                        let methods: Vec<Option<String>> = list
                            .named_children(&mut cursor)
                            .map(|m| literal(m, source))
                            .collect();
                        !methods.is_empty()
                            && methods
                                .iter()
                                .all(|m| m.as_ref().is_some_and(|m| !m.eq_ignore_ascii_case("GET")))
                    }),
                _ => false,
            }
        })
}

/// What `View::method` says of a class.
fn answers(definition: Node, source: &str) -> Option<&'static str> {
    if definition.kind() != "class_definition" {
        return None;
    }
    let body = definition.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let names: Vec<&str> = body
        .named_children(&mut cursor)
        .filter_map(|n| match n.kind() {
            "decorated_definition" => n.child_by_field_name("definition"),
            _ => Some(n),
        })
        .filter(|n| n.kind() == "function_definition")
        .filter_map(|n| Some(text(n.child_by_field_name("name")?, source)))
        .collect();
    if names.contains(&"get") {
        return Some("GET");
    }
    names
        .iter()
        .any(|n| matches!(*n, "post" | "put" | "patch" | "delete"))
        .then_some("POST")
}

/// Django's routes whose view has a sign-in check on it, or around it in `urls.py`.
fn django(
    files: &[(String, String)],
    views: &BTreeMap<String, Vec<View>>,
    imports: &blueprints::Imports,
) -> Vec<OnRoute> {
    let urls: Vec<&(String, String)> = files
        .iter()
        .filter(|(file, _)| file.rsplit('/').next() == Some("urls.py"))
        .collect();
    if urls.is_empty() {
        return Vec::new();
    }
    let mut included = Included::new();
    let mut routes: Vec<(List, usize, String, On, bool)> = Vec::new();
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
            let (list, before) = list_of(node, file, source);
            let path = if before.is_empty() {
                path
            } else {
                joined(&before, &path)
            };
            match included_in(view, source) {
                Some(Include::Module(module)) => {
                    let ends = format!("{}.py", module.replace('.', "/"));
                    for (other, _) in &urls {
                        if *other == ends || other.ends_with(&format!("/{ends}")) {
                            included
                                .entry((other.clone(), String::new()))
                                .or_default()
                                .push((list.clone(), path.clone()));
                        }
                    }
                    return;
                }
                Some(Include::Named(name)) => {
                    let named = imports.followed(file, name, view.start_byte());
                    included.entry(named).or_default().push((list, path));
                    return;
                }
                // The addresses inside one written out where it is included are read by themselves.
                Some(Include::Otherwise) => return,
                None => {}
            }
            let (guard, name) = around(view, file, source);
            let line = node.start_position().row + 1;
            let mut only_changes = false;
            let guard = match view_named(views, name, file) {
                Some(Some(on_view)) => {
                    only_changes = on_view.only_changes;
                    On::One(guard.and(&on_view.guard))
                }
                // Several views of that name: said only when one of them has a check on it.
                Some(None) => On::Several(written_on(views, name)),
                None => On::One(guard),
            };
            routes.push((list, line, path, guard, only_changes));
        });
    }
    routes
        .into_iter()
        .map(|(list, line, path, guard, only_changes)| OnRoute {
            route: RouteLine {
                file: list.0.clone(),
                line,
                method: if only_changes { "POST" } else { "ANY" }.to_owned(),
                path: joined(&django_prefix(&included, &list, 0), &path),
                guards: Vec::new(),
            },
            guard,
            address_known: true,
            behind: false,
        })
        .collect()
}

/// A list of addresses: its file, and its name there, which is empty for the file as a whole.
type List = (String, String);

/// Each list of addresses that something includes, with the lists that include it and what they put before it.
type Included = BTreeMap<List, Vec<(List, String)>>;

/// What the addresses of a list begin with, by the lists that include it.
fn django_prefix(included: &Included, list: &List, deep: u8) -> String {
    // Two files that include each other would go around for ever.
    if deep >= 8 {
        return String::new();
    }
    match included.get(list).and_then(|by| by.first()) {
        Some((by, prefix)) => joined(&django_prefix(included, by, deep + 1), prefix),
        // One with a name that nothing includes by it, `urlpatterns` among them, is its file's.
        None if !list.1.is_empty() => {
            django_prefix(included, &(list.0.clone(), String::new()), deep + 1)
        }
        None => String::new(),
    }
}

/// The list a `path(...)` is written in, and what the `path(..., include([...]))` around it in that list put before it.
fn list_of(call: Node, file: &str, source: &str) -> (List, String) {
    let mut before = String::new();
    let mut now = call;
    while let Some(around) = now.parent() {
        match around.kind() {
            "call"
                if around
                    .child_by_field_name("function")
                    .is_some_and(|f| matches!(text(f, source), "path" | "re_path" | "url")) =>
            {
                if let Some(path) = around
                    .child_by_field_name("arguments")
                    .and_then(|a| a.named_child(0))
                    .and_then(|a| literal(a, source))
                {
                    before = if before.is_empty() {
                        path
                    } else {
                        joined(&path, &before)
                    };
                }
            }
            "assignment" | "augmented_assignment" => {
                let name = around
                    .child_by_field_name("left")
                    .filter(|left| left.kind() == "identifier")
                    .map_or("", |left| text(left, source));
                return ((file.to_owned(), name.to_owned()), before);
            }
            _ => {}
        }
        now = around;
    }
    ((file.to_owned(), String::new()), before)
}

/// What an `include(...)` is given.
enum Include<'s> {
    /// `include("notes.urls")`
    Module(String),
    /// `include(note_urls)`, a list with a name.
    Named(&'s str),
    Otherwise,
}

/// What `include(...)`, or `include((..., "notes"))`, names. `None` when it is a view and no `include`.
fn included_in<'s>(view: Node, source: &'s str) -> Option<Include<'s>> {
    if view.kind() != "call" || text(view.child_by_field_name("function")?, source) != "include" {
        return None;
    }
    let first = view
        .child_by_field_name("arguments")
        .and_then(|a| a.named_child(0))
        .and_then(|first| match first.kind() {
            "tuple" => first.named_child(0),
            _ => Some(first),
        });
    Some(match first {
        Some(name) if name.kind() == "identifier" => Include::Named(text(name, source)),
        Some(other) => literal(other, source).map_or(Include::Otherwise, Include::Module),
        None => Include::Otherwise,
    })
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
                    method: answers(definition, source),
                    only_changes: takes_only_changes(node, source),
                });
        }
    }
    out
}

/// The sign-in checks on every view of a name.
fn written_on(views: &BTreeMap<String, Vec<View>>, name: &str) -> Vec<Written> {
    views
        .get(name)
        .into_iter()
        .flatten()
        .flat_map(|view| view.guard.written.iter().cloned())
        .collect()
}

/// The view a `urls.py` means by a name: the only one there is, or the only one in its own file or folder. `Some(None)` when that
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
    let here: Vec<&View> = all.iter().filter(|v| v.file == urls).collect();
    if let [one] = here[..] {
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

#[cfg(test)]
#[path = "removable_real_ways_tests.rs"]
mod real_ways_tests;

#[cfg(test)]
#[path = "removable_records_tests.rs"]
mod records_found_tests;

#[cfg(test)]
#[path = "removable_about_records_tests.rs"]
mod about_records_tests;
