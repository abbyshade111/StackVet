//! The sign-in checks of an Express app, on one page and on a whole group of pages (backlog 1075; ADR-190, Later).
//!
//! **An app is laid out as Express runs it.** Express tries what was written on an app one after another, and goes into
//! a router where that router is mounted. So every route and every check is put in one line, in that order, each with the
//! address before it, and a check written with `use` stands in front of what comes after it under its own address.
//!
//! A router is often made in one file and mounted in another, so a name is followed through `require` and `import`. An
//! address whose beginning the code does not say is said to be not known, never left out as if there were none. One
//! handed to a function that writes the routes is followed too (`handed`).
//!
//! **It may be wrong, and that cannot mislead:** `sv weaken` asks for the pages before and after. A page counted in no
//! group that changes all the same gives "could not tell".

use super::super::{METHODS, is_app_or_router, literal, text, walk, wider};
use super::{Guard, On, OnRoute, SIGN_IN, Written};
use crate::route_guards::RouteLine;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Tree};

mod handed;
mod names;

use handed::{Given, Handed, Time};

/// What a sign-in check is called in an Express app, besides `SIGN_IN`: in lower case, without underscores.
const NAMES: &[&str] = &[
    "auth",
    "authenticate",
    "authenticatejwt",
    "authenticaterequest",
    "authenticatetoken",
    "authenticateuser",
    "authguard",
    "authmiddleware",
    "checkauth",
    "checkauthenticated",
    "checkauthentication",
    "checkjwt",
    "checklogin",
    "checktoken",
    "ensureauth",
    "ensureauthenticated",
    "ensureloggedin",
    "ensurelogin",
    "isauth",
    "isauthenticated",
    "isloggedin",
    "issignedin",
    "jwtauth",
    "loggedin",
    "protect",
    "protectroute",
    "requireauthentication",
    "requirejwt",
    "requireloggedin",
    "requiresession",
    "requiretoken",
    "requireuser",
    "requiresauthentication",
    "userauth",
    "verifyauth",
    "verifyjwt",
    "verifytoken",
];

/// The ways of `passport.authenticate("...")` that read something sent with each request. Any other begins or ends a
/// sign-in, sends a stranger away as a check does, and is none.
const EACH_REQUEST: &[&str] = &["jwt", "bearer", "basic", "token", "apikey", "api-key"];

/// The most routes and checks laid out, for an app whose routers are mounted in each other many times over.
const MOST_LAID_OUT: usize = 20_000;

/// The file `key` a script is read with, by its name; `None` for a file that is no script.
pub(super) fn key(file: &str) -> Option<&'static str> {
    match file.rsplit_once('.')?.1.to_lowercase().as_str() {
        "js" | "mjs" | "cjs" | "jsx" => Some("javascript"),
        "ts" | "mts" | "cts" => Some("typescript"),
        "tsx" => Some("tsx"),
        _ => None,
    }
}

/// A name in a file.
type Name = (String, String);

/// What an address begins with. `None` when the code does not say.
type Prefix = Option<String>;

/// Where something is written: the file, and how far into it.
type Place = (String, usize);

/// A check in front of more than one page.
pub(super) struct Group {
    pub guard: Guard,
    pub file: String,
    pub line: usize,
    /// Each address it is at, with whether another check is in front of it there.
    pub places: Vec<(Prefix, bool)>,
    /// The routes after it under that address, wherever they are written.
    pub routes: Vec<RouteLine>,
}

#[derive(Default)]
pub(super) struct Express {
    /// The routes with a check of their own.
    pub pages: Vec<OnRoute>,
    pub groups: Vec<Group>,
    /// Every sign-in check seen, on a page or not.
    pub written: Vec<Written>,
}

#[derive(Clone, Copy, PartialEq)]
enum Made {
    App,
    Router,
}

enum Export {
    Local(String),
    From(String, String),
}

enum What {
    Route {
        method: String,
        guard: Guard,
    },
    /// `exact` for a check on one address, as `app.all('/x', requireAuth)` is.
    Check {
        guard: Guard,
        exact: bool,
    },
    Mount(Name),
}

/// One thing written on an app or a router.
struct Event {
    on: Name,
    file: String,
    /// When Express comes to it: where the calls that lead to it are written, and then where it is.
    at: Vec<usize>,
    /// Where it is written, the same for each address it is given.
    written_at: usize,
    line: usize,
    path: Prefix,
    what: What,
}

/// One route or check, laid out.
struct Laid<'e> {
    event: &'e Event,
    path: Prefix,
}

/// A call of a method, as it is written.
#[derive(Clone, Copy)]
struct Call<'t, 'a> {
    call: Node<'t>,
    object: Node<'t>,
    property: Node<'t>,
    method: &'a str,
    args: &'a [Node<'t>],
    /// The address, for `router.route('/notes').get(...)`.
    given: Option<Node<'t>>,
    on: Option<&'a Name>,
}

struct Reader<'a> {
    files: Vec<(&'a str, &'a str, Tree)>,
    imports: BTreeMap<Name, (String, String)>,
    exports: BTreeMap<Name, Export>,
    /// `export * from './x'`, by file.
    all_from: Vec<(String, String)>,
    made: BTreeMap<Name, Made>,
    values: BTreeMap<String, Option<String>>,
}

pub(super) fn read(files: &[(String, String)]) -> Express {
    let scripts: Vec<&(String, String)> = files
        .iter()
        .filter(|(file, _)| key(file).is_some())
        .collect();
    let speaks = |source: &str| source.contains("express") || source.contains("Router(");
    if !scripts.iter().any(|(_, source)| speaks(source)) {
        return Express::default();
    }
    let mut reader = Reader {
        files: Vec::new(),
        imports: BTreeMap::new(),
        exports: BTreeMap::new(),
        all_from: Vec::new(),
        made: BTreeMap::new(),
        values: BTreeMap::new(),
    };
    for (file, source) in scripts {
        // A page's own markup holds no route, and there may be a great deal of it.
        let markup = file.ends_with("sx") && !speaks(source);
        if let Some(tree) = key(file)
            .filter(|_| !markup)
            .and_then(|key| wider::parse(key, source))
        {
            reader.files.push((file, source, tree));
        }
    }
    reader.names();
    let (events, loose) = reader.events();
    laid_out(&reader, &events, loose)
}

impl Reader<'_> {
    /// The imports, the exports, the routers made, and the values given to names.
    fn names(&mut self) {
        let files = std::mem::take(&mut self.files);
        for (file, source, tree) in &files {
            let here = |name: &str| ((*file).to_owned(), name.to_owned());
            walk(tree.root_node(), &mut |node| match node.kind() {
                "import_statement" => self.import(node, file, source),
                "export_statement" => self.export(node, file, source),
                "variable_declarator" | "public_field_definition" | "field_definition" => {
                    let (Some(name), Some(value)) = (
                        node.child_by_field_name("name")
                            .or_else(|| node.child_by_field_name("property")),
                        node.child_by_field_name("value").map(bare),
                    ) else {
                        return;
                    };
                    let written = text(name, source);
                    if node.kind() != "variable_declarator" {
                        if let Some(made) = made(value, source) {
                            self.made.insert(here(&format!("this.{written}")), made);
                        }
                        return;
                    }
                    if let Some((from, what)) = required(value, source) {
                        self.require(name, file, source, &from, what);
                    } else if let Some(made) = made(value, source) {
                        self.made.insert(here(written), made);
                    } else {
                        self.value(written, literal(value, source));
                    }
                }
                "pair" => {
                    if let (Some(key), Some(value)) = (
                        node.child_by_field_name("key"),
                        node.child_by_field_name("value"),
                    ) {
                        self.value(text(key, source), literal(value, source));
                    }
                }
                "assignment_expression" => {
                    if let (Some(left), Some(right)) = (
                        node.child_by_field_name("left"),
                        node.child_by_field_name("right").map(bare),
                    ) {
                        self.assigned(text(left, source), right, file, source);
                    }
                }
                _ => {}
            });
        }
        self.files = files;
    }

    /// A name given two values, or one that is not plain text, says nothing.
    fn value(&mut self, name: &str, value: Option<String>) {
        self.values
            .entry(name.to_owned())
            .and_modify(|had| {
                if *had != value {
                    *had = None;
                }
            })
            .or_insert(value);
    }

    fn import(&mut self, node: Node, file: &str, source: &str) {
        let Some(from) = node
            .child_by_field_name("source")
            .and_then(|n| literal(n, source))
        else {
            return;
        };
        walk(node, &mut |part| {
            let (here, what) = match part.kind() {
                "import_clause" => match part.named_child(0) {
                    Some(name) if name.kind() == "identifier" => (name, "default"),
                    _ => return,
                },
                "namespace_import" => match part.named_child(0) {
                    Some(name) => (name, "*"),
                    None => return,
                },
                "import_specifier" => {
                    let Some(name) = part.child_by_field_name("name") else {
                        return;
                    };
                    let here = part.child_by_field_name("alias").unwrap_or(name);
                    (here, text(name, source))
                }
                _ => return,
            };
            self.imports.insert(
                (file.to_owned(), text(here, source).to_owned()),
                (from.clone(), what.to_owned()),
            );
        });
    }

    /// `const notes = require('./notes')`, and `const { router: notes } = require('./notes')`.
    fn require(&mut self, name: Node, file: &str, source: &str, from: &str, what: &str) {
        let mut keep = |here: &str, what: &str| {
            self.imports.insert(
                (file.to_owned(), here.to_owned()),
                (from.to_owned(), what.to_owned()),
            );
        };
        if name.kind() == "identifier" {
            keep(text(name, source), what);
            return;
        }
        let mut cursor = name.walk();
        for part in name.named_children(&mut cursor) {
            match part.kind() {
                "shorthand_property_identifier_pattern" => {
                    keep(text(part, source), text(part, source));
                }
                "pair_pattern" => {
                    if let (Some(key), Some(value)) = (
                        part.child_by_field_name("key"),
                        part.child_by_field_name("value"),
                    ) {
                        keep(text(value, source), text(key, source));
                    }
                }
                _ => {}
            }
        }
    }

    fn export(&mut self, node: Node, file: &str, source: &str) {
        let from = node
            .child_by_field_name("source")
            .and_then(|n| literal(n, source));
        let mut cursor = node.walk();
        let children: Vec<Node> = node.children(&mut cursor).collect();
        let mut keep = |what: &str, export: Export| {
            self.exports
                .insert((file.to_owned(), what.to_owned()), export);
        };
        if let Some(value) = node.child_by_field_name("value").map(bare) {
            if value.kind() == "identifier" {
                keep("default", Export::Local(text(value, source).to_owned()));
            }
            return;
        }
        for child in &children {
            match child.kind() {
                "lexical_declaration" | "variable_declaration" => {
                    let mut inside = child.walk();
                    for one in child.named_children(&mut inside) {
                        if let Some(name) = one.child_by_field_name("name") {
                            let name = text(name, source);
                            keep(name, Export::Local(name.to_owned()));
                        }
                    }
                }
                "export_clause" => {
                    let mut inside = child.walk();
                    for one in child.named_children(&mut inside) {
                        let Some(name) = one.child_by_field_name("name") else {
                            continue;
                        };
                        let what = one.child_by_field_name("alias").unwrap_or(name);
                        let name = text(name, source).to_owned();
                        keep(
                            text(what, source),
                            match &from {
                                Some(from) => Export::From(from.clone(), name),
                                None => Export::Local(name),
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        if let Some(from) = from.filter(|_| children.iter().any(|c| c.kind() == "*")) {
            self.all_from.push((file.to_owned(), from));
        }
    }

    /// `module.exports = router`, `exports.router = router`, and `this.router = Router()`.
    fn assigned(&mut self, left: &str, right: Node, file: &str, source: &str) {
        if let Some(made) = made(right, source) {
            self.made.insert((file.to_owned(), left.to_owned()), made);
        }
        let as_export = |value: Node| {
            if value.kind() == "identifier" {
                return Some(Export::Local(text(value, source).to_owned()));
            }
            required(value, source).map(|(from, what)| Export::From(from, what.to_owned()))
        };
        if left == "module.exports" && right.kind() == "object" {
            let mut cursor = right.walk();
            for one in right.named_children(&mut cursor) {
                let (what, export) = match one.kind() {
                    "shorthand_property_identifier" => {
                        let name = text(one, source);
                        (name, Some(Export::Local(name.to_owned())))
                    }
                    "pair" => (
                        one.child_by_field_name("key")
                            .map_or("", |k| text(k, source)),
                        one.child_by_field_name("value").and_then(as_export),
                    ),
                    _ => continue,
                };
                if let Some(export) = export {
                    self.exports
                        .insert((file.to_owned(), what.to_owned()), export);
                }
            }
            return;
        }
        let what = match left {
            "module.exports" => "default",
            _ => match left
                .strip_prefix("module.exports.")
                .or_else(|| left.strip_prefix("exports."))
            {
                Some(what) => what,
                None => return,
            },
        };
        // `module.exports = Router()`, which has no other name.
        let export = as_export(right)
            .or_else(|| made(right, source).map(|_| Export::Local(left.to_owned())));
        if let Some(export) = export {
            self.exports
                .insert((file.to_owned(), what.to_owned()), export);
        }
    }

    /// The file of the app that `from`, written in `file`, means.
    fn module(&self, file: &str, from: &str) -> Option<&str> {
        let mut folder: Vec<&str> = file.split('/').collect();
        folder.pop();
        let near = from.starts_with('.');
        let mut path = from;
        if near {
            for part in from.split('/') {
                match part {
                    "." | "" => {}
                    ".." => {
                        folder.pop()?;
                    }
                    other => folder.push(other),
                }
            }
        } else {
            // `@/routes/notes` and `src/routes/notes`, by the end of the file's name. Anything else is a package.
            path = from
                .strip_prefix("@/")
                .or_else(|| from.strip_prefix("~/"))
                .or_else(|| from.starts_with("src/").then_some(from))?;
        }
        let joined = folder.join("/");
        let wanted = if near { joined.as_str() } else { path };
        // TypeScript names the file that will be built: `./notes.js` for `notes.ts`.
        let without = |name: &str| match name.rsplit_once('.') {
            Some((stem, "js" | "mjs" | "cjs" | "jsx" | "ts" | "mts" | "cts" | "tsx")) => {
                stem.to_owned()
            }
            _ => name.to_owned(),
        };
        let wanted = without(wanted);
        let mut all = self.files.iter().map(|(name, _, _)| *name).filter(|name| {
            let name = without(name);
            [name.as_str(), name.strip_suffix("/index").unwrap_or(&name)]
                .iter()
                .any(|name| {
                    *name == wanted
                        || name.is_empty()
                        || !near && name.ends_with(&format!("/{wanted}"))
                })
        });
        let one = all.next()?;
        all.next().is_none().then_some(one)
    }

    /// Where `name`, used in `file`, was given its value, through the imports.
    fn followed(&self, file: &str, name: &str, deep: u8) -> Option<Name> {
        // Two files that import from each other would go around for ever.
        if deep > 8 {
            return None;
        }
        match self.imports.get(&(file.to_owned(), name.to_owned())) {
            Some((from, what)) => self.exported(self.module(file, from)?, what, deep + 1),
            None => Some((file.to_owned(), name.to_owned())),
        }
    }

    fn exported(&self, file: &str, what: &str, deep: u8) -> Option<Name> {
        if deep > 8 {
            return None;
        }
        match self.exports.get(&(file.to_owned(), what.to_owned())) {
            Some(Export::Local(name)) => self.followed(file, name, deep + 1),
            Some(Export::From(from, what)) => {
                self.exported(self.module(file, from)?, what, deep + 1)
            }
            None => self
                .all_from
                .iter()
                .filter(|(by, _)| by == file)
                .find_map(|(_, from)| self.exported(self.module(file, from)?, what, deep + 1)),
        }
    }

    /// The name an expression leads to: `notes`, `notes.router`, `this.router`, `require('./notes')`.
    fn named(&self, node: Node, file: &str, source: &str) -> Option<Name> {
        if let Some((from, what)) = required(node, source) {
            return self.exported(self.module(file, &from)?, what, 0);
        }
        match node.kind() {
            "identifier" => self.followed(file, text(node, source), 0),
            "member_expression" => {
                let on = node.child_by_field_name("object")?;
                let what = text(node.child_by_field_name("property")?, source);
                let import = self
                    .imports
                    .get(&(file.to_owned(), text(on, source).to_owned()));
                match import {
                    Some((from, _)) => self.exported(self.module(file, from)?, what, 0),
                    None => Some((file.to_owned(), text(node, source).to_owned())),
                }
            }
            _ => None,
        }
    }

    /// The file of the app an expression was imported from: `./notes` for `notes`, `notes.router`, and `notes(db)`.
    fn imported_from(&self, node: Node, file: &str, source: &str) -> Option<&str> {
        let mut now = node;
        loop {
            if let Some((from, _)) = required(now, source) {
                return self.module(file, &from);
            }
            now = match now.kind() {
                "identifier" => {
                    let (from, _) = self
                        .imports
                        .get(&(file.to_owned(), text(now, source).to_owned()))?;
                    return self.module(file, from);
                }
                "member_expression" => now.child_by_field_name("object")?,
                "call_expression" => now.child_by_field_name("function")?,
                "new_expression" => now.child_by_field_name("constructor")?,
                _ => return None,
            };
        }
    }

    /// The router an argument of `use` is, by its name, or as the only one made in the file it comes from.
    fn router(&self, node: Node, file: &str, source: &str) -> Option<Name> {
        if let Some(name) = self
            .named(node, file, source)
            .filter(|name| self.made.contains_key(name))
        {
            return Some(name);
        }
        if is_sign_in(node, source) {
            return None;
        }
        let from = self
            .imported_from(node, file, source)
            .filter(|from| *from != file)?;
        let mut all = self
            .made
            .iter()
            .filter(|((by, _), made)| by == from && **made == Made::Router);
        let (one, _) = all.next()?;
        all.next().is_none().then(|| one.clone())
    }

    /// The text an expression comes to, when the code says.
    fn says(&self, node: Node, source: &str, given: &Given) -> Option<String> {
        let node = bare(node);
        if let Some(plain) = literal(node, source) {
            return Some(plain);
        }
        match node.kind() {
            "identifier" => match given.get(text(node, source)) {
                Some(given) => given.clone(),
                None => self.values.get(text(node, source))?.clone(),
            },
            "member_expression" => self
                .values
                .get(text(node.child_by_field_name("property")?, source))?
                .clone(),
            "binary_expression" => {
                (text(node.child_by_field_name("operator")?, source) == "+").then_some(())?;
                Some(format!(
                    "{}{}",
                    self.says(node.child_by_field_name("left")?, source, given)?,
                    self.says(node.child_by_field_name("right")?, source, given)?
                ))
            }
            "template_string" => {
                let mut out = String::new();
                let mut from = node.start_byte() + 1;
                let mut cursor = node.walk();
                for part in node.named_children(&mut cursor) {
                    if part.kind() == "template_substitution" {
                        out.push_str(&source[from..part.start_byte()]);
                        out.push_str(&self.says(part.named_child(0)?, source, given)?);
                        from = part.end_byte();
                    }
                }
                out.push_str(&source[from..node.end_byte() - 1]);
                Some(out)
            }
            _ => None,
        }
    }

    /// The addresses an argument gives, each `None` when the code does not say it; no list when it is no address.
    fn addresses(&self, node: Node, source: &str, given: &Given) -> Option<Vec<Prefix>> {
        if node.kind() == "array" {
            let mut cursor = node.walk();
            let each: Option<Vec<Prefix>> = node
                .named_children(&mut cursor)
                .map(|one| self.says(one, source, given).map(Some))
                .collect();
            return each.filter(|each| !each.is_empty());
        }
        if let Some(said) = self.says(node, source, given) {
            return Some(vec![Some(said)]);
        }
        let last = text(node, source).rsplit('.').next().unwrap_or("");
        let lower = last.to_lowercase();
        let an_address = match node.kind() {
            "template_string" | "binary_expression" | "regex" => true,
            "identifier" | "member_expression" => {
                ["path", "prefix", "url", "base", "root", "route", "version"]
                    .iter()
                    .any(|word| lower.ends_with(word))
                    || last.len() > 1 && !last.contains(|c: char| c.is_ascii_lowercase())
            }
            _ => false,
        };
        an_address.then(|| vec![None])
    }

    /// Everything written on an app or a router, and the sign-in checks given to something that is not known to be one.
    fn events(&self) -> (Vec<Event>, Vec<Written>) {
        let mut events = Vec::new();
        let mut loose = Vec::new();
        for (file, source, tree) in &self.files {
            let handed = Handed::of(tree.root_node(), source);
            walk(tree.root_node(), &mut |node| {
                if node.kind() == "call_expression" {
                    self.event(node, file, source, &handed, &mut events, &mut loose);
                }
            });
        }
        self.handed_on(&mut events);
        (events, loose)
    }

    fn event<'t>(
        &self,
        call: Node<'t>,
        file: &str,
        source: &str,
        handed: &Handed<'t, '_>,
        events: &mut Vec<Event>,
        loose: &mut Vec<Written>,
    ) {
        let (Some(function), Some(arguments)) = (
            call.child_by_field_name("function"),
            call.child_by_field_name("arguments"),
        ) else {
            return;
        };
        let (Some(object), Some(property)) = (
            function.child_by_field_name("object"),
            function.child_by_field_name("property"),
        ) else {
            return;
        };
        let method = text(property, source);
        let using = method == "use";
        if !using && method != "all" && !METHODS.contains(&method) {
            return;
        }
        let args = arguments_of(arguments);
        let (base, given) = base_of(object, source);
        let on = self.on(base, file, source);
        let times = match &on {
            Some(_) => handed.times(self, call),
            None => vec![Time::default()],
        };
        let args = &args[..];
        for (n, time) in times.iter().enumerate() {
            let written = Call {
                call,
                object,
                property,
                method,
                args,
                given,
                on: on.as_ref(),
            };
            let mut once = Vec::new();
            self.at_one_time(&written, time, file, source, events, &mut once);
            // What is said of it is said once.
            if n == 0 {
                loose.extend(once);
            }
        }
    }

    fn at_one_time(
        &self,
        written: &Call,
        time: &Time,
        file: &str,
        source: &str,
        events: &mut Vec<Event>,
        loose: &mut Vec<Written>,
    ) {
        let Call {
            call,
            object,
            property,
            method,
            args,
            given,
            on,
        } = *written;
        let using = method == "use";
        let (paths, rest) = match given {
            Some(route) if !using => (self.addresses(route, source, &time.given), args),
            _ => match args.split_first() {
                Some((first, rest)) => match self.addresses(*first, source, &time.given) {
                    Some(paths) => (Some(paths), rest),
                    None if using => (Some(vec![Some(String::new())]), args),
                    None => (None, rest),
                },
                None => return,
            },
        };
        let leaves: Vec<Node> = rest.iter().flat_map(|a| in_lists(*a)).collect();
        let known = |leaf: &Node| {
            is_sign_in(*leaf, source) && !(using && self.router(*leaf, file, source).is_some())
        };
        // By its looks alone, the last thing given to a route is what answers, and no check.
        let looks_it = |n: usize, leaf: &Node| {
            (using || n + 1 < leaves.len())
                && looks_like_sign_in(*leaf, source)
                && !(using && self.router(*leaf, file, source).is_some())
        };
        let checks: Vec<Node> = leaves
            .iter()
            .enumerate()
            .filter(|(n, leaf)| known(leaf) || looks_it(*n, leaf))
            .map(|(_, leaf)| *leaf)
            .collect();
        let line = property.start_position().row + 1;
        let whole = object.end_byte()..call.end_byte();
        let mut guard = Guard::default();
        for check in &checks {
            guard.name(file, source, *check);
        }
        let (Some(on), Some(paths)) = (on, paths) else {
            // `client.get(token)` is no route: what is given an address and then a check may be one.
            if using || args.len() > 1 {
                loose.extend(guard.written);
            }
            return;
        };
        if leaves.is_empty() {
            return;
        }
        if checks.len() == leaves.len() {
            guard.replace(file, source, whole);
        } else {
            for check in &checks {
                guard.replace(file, source, with_its_comma(*check));
            }
        }
        for path in paths {
            let mut keep = |at: usize, path: Prefix, what| {
                events.push(Event {
                    on: on.clone(),
                    file: file.to_owned(),
                    at: time.at.iter().copied().chain([at]).collect(),
                    written_at: at,
                    line,
                    path,
                    what,
                });
            };
            let at = property.start_byte();
            if using {
                if !checks.is_empty() {
                    let guard = guard.clone();
                    let what = What::Check {
                        guard,
                        exact: false,
                    };
                    keep(at, path.as_deref().map(without_star), what);
                }
                for leaf in &leaves {
                    if let Some(router) = self.router(*leaf, file, source) {
                        keep(leaf.start_byte(), path.clone(), What::Mount(router));
                    }
                }
                continue;
            }
            if path
                .as_deref()
                .is_some_and(|p| !p.is_empty() && !p.starts_with(['/', '*']))
            {
                loose.extend(guard.written.iter().cloned());
                continue;
            }
            let last = leaves.last().is_some_and(known);
            let what = if last && matches!(method, "all" | "get") {
                let star = path.as_deref().is_some_and(|p| without_star(p) != p);
                keep(
                    at,
                    path.as_deref().map(without_star),
                    What::Check {
                        guard: guard.clone(),
                        exact: !star,
                    },
                );
                continue;
            } else {
                What::Route {
                    method: match method {
                        "all" => "ANY".to_owned(),
                        other => other.to_uppercase(),
                    },
                    guard: guard.clone(),
                }
            };
            keep(at, path, what);
        }
    }

    /// The app or router something is written on.
    fn on(&self, base: Node, file: &str, source: &str) -> Option<Name> {
        // `const notes = Router().get(...)`, whose name is around it.
        if made(base, source).is_some() {
            let mut now = base;
            while let Some(around) = now.parent() {
                match around.kind() {
                    "call_expression" | "member_expression" => now = around,
                    "variable_declarator" => {
                        let name = text(around.child_by_field_name("name")?, source);
                        return Some((file.to_owned(), name.to_owned()));
                    }
                    _ => return None,
                }
            }
            return None;
        }
        if !matches!(base.kind(), "identifier" | "member_expression") {
            return None;
        }
        let name = self
            .named(base, file, source)
            .unwrap_or_else(|| (file.to_owned(), text(base, source).to_owned()));
        let last = name.1.rsplit('.').next().unwrap_or("");
        (self.made.contains_key(&name) || is_app_or_router(last)).then_some(name)
    }

    /// `require('./routes')(app)`: what is written there on the app it is given is written on this one, at this place.
    fn handed_on(&self, events: &mut Vec<Event>) {
        let theirs: BTreeSet<Name> = events
            .iter()
            .map(|e| e.on.clone())
            .filter(|on| !self.made.contains_key(on))
            .collect();
        for (file, source, tree) in &self.files {
            let handed = Handed::of(tree.root_node(), source);
            walk(tree.root_node(), &mut |node| {
                if node.kind() != "call_expression" {
                    return;
                }
                let (Some(function), Some(arguments)) = (
                    node.child_by_field_name("function"),
                    node.child_by_field_name("arguments"),
                ) else {
                    return;
                };
                let Some(given) = arguments_of(arguments)
                    .into_iter()
                    .filter(|a| matches!(a.kind(), "identifier" | "member_expression"))
                    .find_map(|a| self.on(a, file, source))
                else {
                    return;
                };
                let Some(there) = self
                    .imported_from(function, file, source)
                    .filter(|there| there != file)
                else {
                    return;
                };
                let times = handed.times(self, node);
                let mut at = times.first().map(|t| t.at.clone()).unwrap_or_default();
                at.push(node.start_byte());
                for on in theirs.iter().filter(|on| on.0 == there && **on != given) {
                    events.push(Event {
                        on: given.clone(),
                        file: (*file).to_owned(),
                        at: at.clone(),
                        written_at: node.start_byte(),
                        line: node.start_position().row + 1,
                        path: Some(String::new()),
                        what: What::Mount(on.clone()),
                    });
                }
            });
        }
    }
}

/// An expression without what TypeScript or brackets put around it.
fn bare(node: Node) -> Node {
    let mut now = node;
    while matches!(
        now.kind(),
        "as_expression"
            | "satisfies_expression"
            | "parenthesized_expression"
            | "non_null_expression"
            | "await_expression"
    ) {
        match now.named_child(0) {
            Some(inner) => now = inner,
            None => break,
        }
    }
    now
}

/// `require('./notes')`, and `require('./notes').router`: what it is from, and which of its names.
fn required<'s>(node: Node, source: &'s str) -> Option<(String, &'s str)> {
    if node.kind() == "member_expression" {
        let on = node.child_by_field_name("object")?;
        let (from, "default") = required(on, source)? else {
            return None;
        };
        return Some((from, text(node.child_by_field_name("property")?, source)));
    }
    if node.kind() != "call_expression"
        || text(node.child_by_field_name("function")?, source) != "require"
    {
        return None;
    }
    let from = node.child_by_field_name("arguments")?.named_child(0)?;
    Some((literal(from, source)?, "default"))
}

/// Whether an expression makes an app or a router, whatever is then called on it.
fn made(node: Node, source: &str) -> Option<Made> {
    let mut now = node;
    loop {
        let called = match now.kind() {
            "call_expression" => now.child_by_field_name("function")?,
            "new_expression" => now.child_by_field_name("constructor")?,
            "member_expression" => {
                now = now.child_by_field_name("object")?;
                continue;
            }
            _ => return None,
        };
        let written = text(called, source);
        if written == "Router" || written.ends_with(".Router") {
            return Some(Made::Router);
        }
        if written == "express" || required(called, source).is_some_and(|(f, _)| f == "express") {
            return Some(Made::App);
        }
        if called.kind() != "member_expression" {
            return None;
        }
        now = called;
    }
}

/// What a chain of calls begins with, and the address when it is `router.route('/notes')`.
fn base_of<'t>(object: Node<'t>, source: &str) -> (Node<'t>, Option<Node<'t>>) {
    let mut now = object;
    let mut route = None;
    while now.kind() == "call_expression" && route.is_none() {
        let Some(function) = now
            .child_by_field_name("function")
            .filter(|f| f.kind() == "member_expression")
        else {
            break;
        };
        let (Some(on), Some(property)) = (
            function.child_by_field_name("object"),
            function.child_by_field_name("property"),
        ) else {
            break;
        };
        let method = text(property, source);
        if method == "route" {
            route = now
                .child_by_field_name("arguments")
                .and_then(|a| a.named_child(0));
        } else if !METHODS.contains(&method) && !matches!(method, "use" | "all") {
            break;
        }
        now = on;
    }
    (now, route)
}

fn arguments_of(arguments: Node) -> Vec<Node> {
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .filter(|a| a.kind() != "comment")
        .collect()
}

/// What Express runs for an argument: itself, or each thing in a list, and in a list in that.
fn in_lists(node: Node) -> Vec<Node> {
    if node.kind() == "array" {
        arguments_of(node).into_iter().flat_map(in_lists).collect()
    } else {
        vec![node]
    }
}

/// One thing of a list with the comma after it, or the one before it when it is the last.
fn with_its_comma(node: Node) -> std::ops::Range<usize> {
    match (node.next_named_sibling(), node.prev_named_sibling()) {
        (Some(next), _) => node.start_byte()..next.start_byte(),
        (None, Some(before)) => before.end_byte()..node.end_byte(),
        (None, None) => node.byte_range(),
    }
}

/// `/admin` for `/admin/*`, `/admin/*rest`, `/admin/{*rest}`, and `/admin/(.*)`.
fn without_star(path: &str) -> String {
    let (before, last) = path.rsplit_once('/').unwrap_or(("", path));
    let star = last.starts_with('*') || last.starts_with("{*") || last == "(.*)";
    if star { before } else { path }.to_owned()
}

/// The name of something given to a route, or of what is called to make it.
fn name_of<'s>(node: Node, source: &'s str) -> Option<&'s str> {
    let named = |n: &Node| matches!(n.kind(), "identifier" | "member_expression");
    let called = match node.kind() {
        "call_expression" => node.child_by_field_name("function").filter(named)?,
        _ => Some(node).filter(named)?,
    };
    Some(text(called, source))
}

/// Whether something given to a route only looks like a sign-in check, by its name.
fn looks_like_sign_in(node: Node, source: &str) -> bool {
    let Some(name) = name_of(node, source) else {
        return false;
    };
    match name.rsplit_once('.') {
        // `passport.authenticate("google")` begins a sign-in, and `is_sign_in` knows the ways that do not.
        Some((_, "authenticate")) => false,
        Some((_, last)) => names::looks_like_one(last),
        None => names::looks_like_one(name),
    }
}

/// Whether something given to a route is a sign-in check, by its name.
fn is_sign_in(node: Node, source: &str) -> bool {
    let Some(name) = name_of(node, source) else {
        return false;
    };
    let written = name.to_lowercase().replace('_', "");
    let mut names = written.rsplit('.');
    let last = names.next().unwrap_or("");
    let before = names.next();
    if last == "authenticate" && before.is_some() && node.kind() == "call_expression" {
        let mut ways = Vec::new();
        let first = node
            .child_by_field_name("arguments")
            .and_then(|a| a.named_child(0));
        for way in first.map(in_lists).unwrap_or_default() {
            ways.push(literal(way, source).unwrap_or_default().to_lowercase());
        }
        return !ways.is_empty()
            && ways
                .iter()
                .all(|way| EACH_REQUEST.iter().any(|each| way.contains(each)));
    }
    let known = |name: &str| SIGN_IN.contains(&name) || NAMES.contains(&name);
    // `auth.required`
    known(last)
        || before.is_some_and(|before| SIGN_IN.contains(&format!("{before}{last}").as_str()))
}

fn joined(prefix: &str, path: &str) -> String {
    let (prefix, path) = (prefix.trim_end_matches('/'), path.trim_matches('/'));
    match (prefix.is_empty(), path.is_empty()) {
        (true, true) => "/".to_owned(),
        (false, true) => prefix.to_owned(),
        _ => format!("{prefix}/{path}"),
    }
}

/// Whether `path` is under `prefix`, part by part.
pub(super) fn is_under(path: &str, prefix: &str, exact: bool) -> bool {
    let parts = |p: &str| -> Vec<String> {
        p.split('/')
            .filter(|p| !p.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (path, prefix) = (parts(path), parts(prefix));
    if exact {
        path == prefix
    } else {
        path.starts_with(&prefix)
    }
}

/// Lays the routes and checks out in Express's order, and says which check is in front of which.
fn laid_out(reader: &Reader, events: &[Event], loose: Vec<Written>) -> Express {
    let mut by_router: BTreeMap<&Name, Vec<usize>> = BTreeMap::new();
    for (n, event) in events.iter().enumerate() {
        by_router.entry(&event.on).or_default().push(n);
    }
    for (on, all) in &mut by_router {
        // What another file writes on it comes after its own file's.
        all.sort_by_key(|n| (events[*n].file != on.0, &events[*n].file, &events[*n].at));
    }
    let mounted: BTreeSet<&Name> = events
        .iter()
        .filter_map(|e| match &e.what {
            What::Mount(child) if *child != e.on => Some(child),
            _ => None,
        })
        .collect();
    let mut out = Express {
        written: loose,
        ..Express::default()
    };
    for event in events {
        if let What::Route { guard, .. } | What::Check { guard, .. } = &event.what {
            out.written.extend(guard.written.iter().cloned());
        }
    }
    let mut groups: BTreeMap<Place, Group> = BTreeMap::new();
    for root in by_router.keys().filter(|on| !mounted.contains(**on)) {
        let last = root.1.rsplit('.').next().unwrap_or("").to_lowercase();
        let an_app = match reader.made.get(root) {
            Some(made) => *made == Made::App,
            None => !last.ends_with("router") && last != "routes",
        };
        let mut line: Vec<Laid> = Vec::new();
        let begins = an_app.then(String::new);
        lay(events, &by_router, &mut vec![*root], &begins, &mut line);
        in_front(&line, &mut out.pages, &mut groups);
    }
    out.groups = groups.into_values().collect();
    out
}

fn lay<'e>(
    events: &'e [Event],
    by_router: &BTreeMap<&'e Name, Vec<usize>>,
    // The router to lay out, last, after those it is mounted in.
    inside: &mut Vec<&'e Name>,
    prefix: &Prefix,
    out: &mut Vec<Laid<'e>>,
) {
    let Some(on) = inside.last().copied() else {
        return;
    };
    for n in by_router.get(on).into_iter().flatten() {
        if out.len() >= MOST_LAID_OUT {
            return;
        }
        let event = &events[*n];
        let path = prefix
            .as_ref()
            .zip(event.path.as_ref())
            .map(|(prefix, path)| joined(prefix, path));
        match &event.what {
            // Two routers mounted in each other would go around for ever.
            What::Mount(child) if !inside.contains(&child) => {
                inside.push(child);
                lay(events, by_router, inside, &path, out);
                inside.pop();
            }
            What::Mount(_) => {}
            _ => out.push(Laid { event, path }),
        }
    }
}

/// The pages with a check of their own in one app, and what each check on more than one page is in front of.
fn in_front(line: &[Laid], pages: &mut Vec<OnRoute>, groups: &mut BTreeMap<Place, Group>) {
    let mut before: Vec<(Place, &str, bool)> = Vec::new();
    for laid in line {
        let event = laid.event;
        let place = (event.file.clone(), event.written_at);
        let behind: BTreeSet<Place> = laid.path.as_ref().map_or_else(BTreeSet::new, |path| {
            before
                .iter()
                .filter(|(_, prefix, exact)| is_under(path, prefix, *exact))
                .map(|(place, _, _)| place.clone())
                .collect()
        });
        match &event.what {
            What::Route { method, guard } => {
                let route = RouteLine {
                    file: event.file.clone(),
                    line: event.line,
                    method: method.clone(),
                    path: laid
                        .path
                        .clone()
                        .or_else(|| event.path.clone())
                        .unwrap_or_default(),
                    guards: Vec::new(),
                };
                for place in &behind {
                    if let Some(group) = groups.get_mut(place) {
                        group.routes.push(route.clone());
                    }
                }
                if !guard.written.is_empty() {
                    pages.push(OnRoute {
                        route,
                        guard: On::One(guard.clone()),
                        address_known: laid.path.is_some(),
                        behind: !behind.is_empty(),
                    });
                }
            }
            What::Check { guard, exact } => {
                let group = groups.entry(place.clone()).or_insert_with(|| Group {
                    guard: guard.clone(),
                    file: event.file.clone(),
                    line: event.line,
                    places: Vec::new(),
                    routes: Vec::new(),
                });
                group.places.push((laid.path.clone(), !behind.is_empty()));
                if let Some(path) = &laid.path {
                    before.push((place, path, *exact));
                }
            }
            What::Mount(_) => {}
        }
    }
}

#[cfg(test)]
#[path = "express_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "express/more_tests.rs"]
mod more_tests;
