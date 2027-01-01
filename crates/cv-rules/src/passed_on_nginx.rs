//! Each place an nginx file sends requests on, and what it does with one header there (backlog 0965).
//!
//! `proxy_set_header` is inherited only by a block that has none of its own: one line for another header drops every
//! one set above it. A header's name with an underscore is dropped by nginx unless it is told otherwise. Both, and
//! what each variable holds, were tried on nginx 1.24.0 on 30 December 2026.

use crate::Folder;
use crate::passed_on::{Kind, Sent, State, To, Written, named_by_another, to};
use crate::proxies::{Node, PARAMETERS, nginx_files};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

/// The blocks around a place, the innermost last.
type Levels<'a> = Vec<&'a [Node]>;

struct Reader<'a> {
    folder: &'a Folder,
    header: &'a str,
    /// Each line that gives a variable its value, by the variable's name, with the value.
    set: HashMap<&'a str, Vec<(&'a Node, &'a str)>>,
    /// Each `upstream` block's servers, by its name.
    upstreams: HashMap<&'a str, Vec<String>>,
    /// The paths of the locations that `auth_request` asks: a request to one is nginx's own question.
    asks: HashSet<&'a str>,
    /// The hosts those locations send to: they sign people in, whatever they are called.
    sign_in: HashSet<String>,
    /// A directive of a module that can change a request's headers, wherever it stands.
    module: Option<&'a Node>,
    /// `underscores_in_headers on`, wherever it stands.
    underscores: Option<&'a Node>,
    /// How many variables have been followed in all, so that ones that name each other over and over come to an end.
    followed: Cell<usize>,
}

pub fn sent(folder: &Folder, header: &str) -> Vec<Sent> {
    let files = nginx_files(folder);
    let mut all = Vec::new();
    for (_, nodes) in &files {
        flat(nodes, &mut all);
    }
    let mut set: HashMap<&str, Vec<(&Node, &str)>> = HashMap::new();
    let mut upstreams: HashMap<&str, Vec<String>> = HashMap::new();
    let mut asks = HashSet::new();
    for n in &all {
        let first = n.args.first().map(String::as_str);
        let given = match (&n.block, n.name.as_str()) {
            (Some(_), "map" | "geo" | "split_clients") => n.args.last().map(String::as_str),
            (None, "set" | "auth_request_set") => first,
            _ => None,
        };
        if let Some(name) = given.and_then(|g| g.strip_prefix('$')) {
            set.entry(name.trim_matches(['{', '}']))
                .or_default()
                .push((n, n.args.get(1).map_or("", String::as_str)));
        }
        match (n.name.as_str(), first) {
            ("auth_request", Some(path)) => {
                asks.insert(path);
            }
            ("upstream", Some(name)) => upstreams.entry(name).or_default().extend(
                n.block
                    .iter()
                    .flatten()
                    .filter(|s| s.name == "server")
                    .filter_map(|s| s.args.first().cloned()),
            ),
            _ => {}
        }
    }
    let sign_in = all
        .iter()
        .filter(|n| is_asked(n, &asks))
        .flat_map(|n| n.block.iter().flatten())
        .filter(|n| n.name == "proxy_pass")
        .filter_map(|n| n.args.first().map(|a| host(a)))
        .collect();
    let reader = Reader {
        folder,
        header,
        set,
        upstreams,
        asks,
        sign_in,
        module: all.iter().copied().find(|n| changes_headers(&n.name)),
        underscores: all.iter().copied().find(|n| {
            n.name == "underscores_in_headers" && n.args.first().is_some_and(|a| a != "off")
        }),
        followed: Cell::new(0),
    };
    let mut out = Vec::new();
    for (file, nodes) in &files {
        // Around `http` nothing can set a header, and what is included there is modules.
        let main = nodes.iter().any(|n| n.name == "http" && n.block.is_some());
        let above = (!main).then(|| {
            format!(
                "{file} has no `http` block, so nginx's main configuration, which could set it, is not in this folder"
            )
        });
        let mut levels = if main {
            Vec::new()
        } else {
            vec![nodes.as_slice()]
        };
        reader.walk(nodes, &mut levels, above.as_deref(), &mut out);
    }
    out
}

fn is_asked(n: &Node, asks: &HashSet<&str>) -> bool {
    n.name == "location"
        && n.args
            .last()
            .is_some_and(|path| asks.contains(path.as_str()))
}

/// The host and port as the file writes them, without the scheme and the path.
fn host(address: &str) -> String {
    address
        .split_once("://")
        .map_or(address, |(_, rest)| rest)
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn flat<'a>(nodes: &'a [Node], out: &mut Vec<&'a Node>) {
    for n in nodes {
        out.push(n);
        flat(n.block.as_deref().unwrap_or(&[]), out);
    }
}

/// Lua, JavaScript, Perl, and the `headers-more` module can each change a request's headers in ways this does not read.
fn changes_headers(name: &str) -> bool {
    name.starts_with("more_")
        || name.contains("_by_lua")
        || name.starts_with("js_")
        || name.starts_with("perl")
        || name.contains("oidc")
}

/// A value taken apart: words of its own, and each `$name` or `${name}` in it.
enum Part<'a> {
    Words(&'a str),
    Variable(&'a str),
}

fn parts(value: &str) -> Vec<Part<'_>> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once('$') {
        out.push(Part::Words(before));
        let (after, braced) = match after.strip_prefix('{') {
            Some(after) => (after, true),
            None => (after, false),
        };
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(after.len());
        let (name, left) = after.split_at_checked(end).unwrap_or((after, ""));
        out.push(Part::Variable(name));
        rest = left;
        if braced {
            rest = rest.strip_prefix('}').unwrap_or(rest);
        }
    }
    out.push(Part::Words(rest));
    out
}

/// What a value holds, as far as who wrote it goes.
enum Holds {
    /// Words of the file's own, or what a sign-in service answered.
    NotTheVisitor,
    Visitor,
    /// `$remote_user`: the name in the request's own sign-in line, which nginx has checked only under `auth_basic`.
    BasicUser,
    Unsure(String),
}

/// How many variables are followed from one to the next.
const FOLLOWED: usize = 8;
const MOST_FOLLOWED: usize = 100_000;

impl Reader<'_> {
    fn walk<'n>(
        &self,
        here: &'n [Node],
        levels: &mut Levels<'n>,
        above: Option<&str>,
        out: &mut Vec<Sent>,
    ) {
        // The same for every line of one block, so it is worked out once.
        let mut state: Option<State> = None;
        for n in here {
            if let Some(block) = &n.block {
                if !is_asked(n, &self.asks)
                    && matches!(
                        n.name.as_str(),
                        "http" | "server" | "location" | "if" | "limit_except"
                    )
                {
                    levels.push(block);
                    self.walk(block, levels, above, out);
                    levels.pop();
                }
                continue;
            }
            let address = n.args.first().map_or("", String::as_str);
            if n.name == "include" {
                out.push(Sent {
                    file: n.file.clone(),
                    line: n.line,
                    to: To {
                        address: String::new(),
                        kind: Kind::NotShown,
                    },
                    state: State::Unsure(brought_in(n)),
                });
                continue;
            }
            let state = match n.name.as_str() {
                "proxy_pass" => state
                    .get_or_insert_with(|| self.state(levels, above))
                    .clone(),
                "fastcgi_pass" | "uwsgi_pass" | "scgi_pass" | "grpc_pass" => {
                    State::Unsure(format!(
                        "cv does not read what a place that uses `{}` does with a header",
                        n.name
                    ))
                }
                _ => continue,
            };
            out.push(Sent {
                file: n.file.clone(),
                line: n.line,
                to: self.to(address),
                state,
            });
        }
    }

    /// Where a `proxy_pass` sends, with an `upstream` block's servers in place of its name, and a variable that is set
    /// once, to plain words, in place of itself.
    fn to(&self, address: &str) -> To {
        let address: String = parts(address)
            .into_iter()
            .map(|part| match part {
                Part::Words(words) => words.to_owned(),
                Part::Variable(name) => match self.set.get(name).map(Vec::as_slice) {
                    Some([(node, value)])
                        if node.name == "set" && !value.contains('$') && value.len() < 256 =>
                    {
                        (*value).to_owned()
                    }
                    _ => format!("${name}"),
                },
            })
            .collect();
        let host = host(&address);
        let mut to = match self.upstreams.get(host.as_str()) {
            Some(servers) if !servers.is_empty() => to(self.folder, servers),
            _ => to(self.folder, std::slice::from_ref(&address)),
        };
        if to.kind == Kind::Unknown && self.sign_in.contains(&host) {
            to.kind = Kind::SignIn;
        }
        to
    }

    fn holds(&self, value: &str, asked: bool, deep: usize) -> Holds {
        let mut out = Holds::NotTheVisitor;
        for part in parts(value) {
            let Part::Variable(name) = part else { continue };
            let one = self.variable(name, asked, deep);
            out = match (out, one) {
                (Holds::Visitor, _) | (_, Holds::Visitor) => Holds::Visitor,
                (Holds::Unsure(why), _) | (_, Holds::Unsure(why)) => Holds::Unsure(why),
                (Holds::BasicUser, _) | (_, Holds::BasicUser) => Holds::BasicUser,
                _ => Holds::NotTheVisitor,
            };
        }
        out
    }

    /// `asked` when the value is one `auth_request_set` takes, where `$upstream_http_*` is the sign-in service's answer.
    fn variable(&self, name: &str, asked: bool, deep: usize) -> Holds {
        if let Some(from) = name.strip_prefix("http_") {
            return match named_by_another(from) {
                Some(who) => Holds::Unsure(format!(
                    "it is set from `${name}`, a header {who} writes when it is in front of nginx, which is in no \
                     file cv reads"
                )),
                None => Holds::Visitor,
            };
        }
        if name.starts_with("arg_")
            || name.starts_with("cookie_")
            || matches!(name, "args" | "query_string")
        {
            return Holds::Visitor;
        }
        if name == "remote_user" {
            return Holds::BasicUser;
        }
        if asked && name.starts_with("upstream_http_") {
            return Holds::NotTheVisitor;
        }
        let untraced = || {
            Holds::Unsure(format!(
                "it is set from `${name}`, and cv cannot tell what that holds"
            ))
        };
        let Some(set) = self.set.get(name) else {
            return untraced();
        };
        self.followed.set(self.followed.get() + set.len());
        if deep >= FOLLOWED || self.followed.get() > MOST_FOLLOWED {
            return untraced();
        }
        let (mut visitor, mut basic, mut not) = (0, 0, 0);
        for (node, value) in set {
            if node.block.is_some() {
                return untraced();
            }
            match self.holds(value, node.name == "auth_request_set", deep + 1) {
                Holds::Visitor => visitor += 1,
                Holds::BasicUser => basic += 1,
                Holds::NotTheVisitor => not += 1,
                Holds::Unsure(why) => return Holds::Unsure(why),
            }
        }
        match (visitor, basic, not) {
            (_, 0, 0) => Holds::Visitor,
            (0, 0, _) => Holds::NotTheVisitor,
            (0, _, _) => Holds::BasicUser,
            _ => untraced(),
        }
    }

    fn state(&self, levels: &Levels, above: Option<&str>) -> State {
        let state = self.set_in(levels, above);
        match (&state, self.underscores) {
            (State::Set(_), Some(on)) if self.header.contains('-') => State::Unsure(format!(
                "{} line {} lets a visitor send `{}`, which many apps read as the same header",
                on.file,
                on.line,
                self.header.replace('-', "_")
            )),
            _ => state,
        }
    }

    fn set_in(&self, levels: &Levels, above: Option<&str>) -> State {
        let mut dropped: Option<&Node> = None;
        for level in levels.iter().rev() {
            let own: Vec<&Node> = plain(level, "proxy_set_header").collect();
            let ours: Vec<&&Node> = own
                .iter()
                .filter(|n| {
                    n.args
                        .first()
                        .is_some_and(|a| a.eq_ignore_ascii_case(self.header))
                })
                .collect();
            if let Some(by) = dropped {
                // Set further out, and dropped by the block inside it.
                if let Some(lost) = ours.first() {
                    return self.passed(
                        levels,
                        format!(
                            " ({} line {} does, and nginx drops it here because {} line {} sets a header of its own)",
                            lost.file, lost.line, by.file, by.line
                        ),
                    );
                }
                continue;
            }
            if let Some(n) = plain(level, "include").next() {
                return State::Unsure(brought_in(n));
            }
            if !ours.is_empty() {
                return self.judged(&ours, levels, above);
            }
            if let Some(n) = plain(level, PARAMETERS).next() {
                return State::Unsure(format!(
                    "{} line {} includes `{}`, which this folder does not hold and which sets headers of its own",
                    n.file,
                    n.line,
                    n.args.join(" ")
                ));
            }
            dropped = own.first().copied();
        }
        match above {
            Some(why) if dropped.is_none() => State::Unsure(why.to_owned()),
            _ => self.passed(levels, String::new()),
        }
    }

    /// Nothing sets it here: what a visitor sent goes on, unless none of their headers do or something else may act.
    fn passed(&self, levels: &Levels, more: String) -> State {
        if let Some(n) = innermost(levels, "proxy_pass_request_headers")
            && n.args.first().is_some_and(|a| a == "off")
        {
            return State::Set(Written {
                value: "proxy_pass_request_headers off".to_owned(),
                file: n.file.clone(),
                line: n.line,
            });
        }
        if let Some(n) = self.module {
            return State::Unsure(format!(
                "{} line {} (`{}`) can change a request's headers in a way cv does not read",
                n.file, n.line, n.name
            ));
        }
        if let Some(who) = named_by_another(self.header) {
            return State::Unsure(format!(
                "nothing sets `{}` there, which is right only if {who} is in front of nginx: its setup is in no file cv \
                 reads",
                self.header
            ));
        }
        State::Passed(more)
    }

    fn judged(&self, ours: &[&&Node], levels: &Levels, above: Option<&str>) -> State {
        let mut set = None;
        let mut unsure = None;
        for n in ours {
            let written = Written {
                value: n.args.get(1).cloned().unwrap_or_default(),
                file: n.file.clone(),
                line: n.line,
            };
            let holds = match self.holds(&written.value, false, 0) {
                Holds::BasicUser => basic_user(levels, above),
                other => other,
            };
            match holds {
                Holds::Visitor => return State::Visitor(written),
                Holds::Unsure(why) => unsure = unsure.or(Some(why)),
                Holds::NotTheVisitor | Holds::BasicUser => set = set.or(Some(written)),
            }
        }
        match (unsure, set) {
            (None, Some(written)) => State::Set(written),
            (why, _) => State::Unsure(why.unwrap_or_default()),
        }
    }
}

fn brought_in(n: &Node) -> String {
    format!(
        "{} line {} includes `{}`, which this folder does not hold and which could set the header, or send requests to \
         the app too",
        n.file,
        n.line,
        n.args.join(" ")
    )
}

fn plain<'a>(level: &'a [Node], name: &'a str) -> impl Iterator<Item = &'a Node> {
    level
        .iter()
        .filter(move |n| n.name == name && n.block.is_none())
}

/// The value in force of a directive that a block takes from the one around it.
fn innermost<'a>(levels: &Levels<'a>, name: &'a str) -> Option<&'a Node> {
    levels
        .iter()
        .rev()
        .find_map(|level| plain(level, name).last())
}

/// Whether nginx has checked the name in `$remote_user`. It is read from the request whether or not anything checks it.
fn basic_user(levels: &Levels, above: Option<&str>) -> Holds {
    let on = |name: &'static str| innermost(levels, name).and_then(|n| n.args.first());
    let anyone = on("satisfy").is_some_and(|a| a == "any");
    let realm = on("auth_basic");
    if realm.is_some_and(|a| a != "off" && !a.contains('$')) && on("auth_basic_user_file").is_some()
    {
        if !anyone {
            return Holds::NotTheVisitor;
        }
        return Holds::Unsure(
            "`satisfy any` lets a request in without the sign-in that checks `$remote_user`"
                .to_owned(),
        );
    }
    let other = levels.iter().flat_map(|level| level.iter()).find(|n| {
        n.name == "include" || (n.name.starts_with("auth_") && !n.name.starts_with("auth_basic"))
    });
    if let Some(n) = other {
        return Holds::Unsure(format!(
            "it is set from `$remote_user`, and cv cannot tell whether {} line {} (`{}`) checks that name",
            n.file, n.line, n.name
        ));
    }
    match (realm, above) {
        (None, Some(why)) => Holds::Unsure(format!("it is set from `$remote_user`, and {why}")),
        _ if realm.is_some_and(|a| a.contains('$')) => Holds::Unsure(
            "it is set from `$remote_user`, and a variable decides whether `auth_basic` checks it"
                .to_owned(),
        ),
        _ => Holds::Visitor,
    }
}
