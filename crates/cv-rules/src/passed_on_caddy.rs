//! Each place a Caddyfile sends requests on, and what it does with one header there (backlog 0965).
//!
//! Caddy runs a site's directives in an order of its own, not the order they are written in, unless they stand in a
//! `route`. `forward_auth` comes before `request_header`, and both before `handle` and `reverse_proxy`. Read from
//! Caddy's source (`caddyconfig/httpcaddyfile/directives.go` of 2.11.9) on 30 December 2026.
//!
//! `forward_auth` with `copy_headers` copies a header from the sign-in service's answer. From 2.9.0 to 2.11.1 Caddy
//! left a visitor's own header in place when that answer did not hold it; 2.11.2 takes it out first. Read from
//! `modules/caddyhttp/reverseproxy/forwardauth/caddyfile.go` of 2.7.6, 2.8.4, 2.9.0, 2.9.1, 2.10.0, 2.10.2, 2.11.1,
//! 2.11.2, and 2.11.9 that day, and tried on 2.11.1 and 2.11.9.

use crate::passed_on::{Kind, Sent, State, To, Written, named_by_another, to};
use crate::proxies::DEEPEST;
use crate::unit::Image;
use crate::{Directive, Folder};
use std::cell::RefCell;
use std::collections::HashMap;

/// Caddy's own directives, by its source: any other is a plugin's, which can change a request's headers.
const OWN: [&str; 45] = [
    "abort",
    "acme_server",
    "basic_auth",
    "basicauth",
    "bind",
    "copy_response",
    "copy_response_headers",
    "encode",
    "error",
    "file_server",
    "forward_auth",
    "fs",
    "handle",
    "handle_errors",
    "handle_path",
    "header",
    "import",
    "intercept",
    "invoke",
    "log",
    "log_append",
    "log_level",
    "log_name",
    "log_skip",
    "map",
    "method",
    "metrics",
    "php_fastcgi",
    "push",
    "redir",
    "request_body",
    "request_header",
    "respond",
    "reverse_proxy",
    "rewrite",
    "root",
    "route",
    "skip_log",
    "templates",
    "timeouts",
    "tls",
    "tracing",
    "try_files",
    "uri",
    "vars",
];

/// Where a directive comes among those this reads, outside a `route`.
fn rank(name: &str) -> usize {
    match name {
        "forward_auth" => 1,
        "request_header" => 2,
        "invoke" => 3,
        "handle" => 4,
        "handle_path" => 5,
        "route" => 6,
        "reverse_proxy" => 7,
        "php_fastcgi" => 8,
        "handle_errors" => 9,
        _ => 0,
    }
}

struct Reader<'a> {
    folder: &'a Folder,
    file: &'a str,
    header: &'a str,
    /// Whether the Caddy the folder's images name takes a visitor's header out before it copies one.
    copies: Copies,
    /// Each `request_header`'s words, and each header a `forward_auth` copies to, in the whole file.
    changes: Vec<Vec<String>>,
    /// Whether one of them changes a header, by its name, once that was asked.
    touched: RefCell<HashMap<String, bool>>,
    /// Said of what holds before a `reverse_proxy` where the file changes the order: what it sets itself still counts.
    reordered: Option<State>,
}

/// Each header a `forward_auth` copies from a sign-in service's answer, as it is called on the request, with its line.
fn copied_to(d: &Directive) -> impl Iterator<Item = (&str, usize)> {
    d.block
        .iter()
        .flatten()
        .filter(|i| i.name == "copy_headers")
        .flat_map(|i| {
            let inside = i
                .block
                .iter()
                .flatten()
                .flat_map(|l| std::iter::once(&l.name).chain(&l.args).map(|w| (w, l.line)));
            i.args.iter().map(|w| (w, i.line)).chain(inside)
        })
        .map(|(word, line)| (word.rsplit('>').next().unwrap_or(word), line))
}

fn changes_in(block: &[Directive], out: &mut Vec<Vec<String>>) {
    for d in block {
        match d.name.as_str() {
            "request_header" => out.push(of_request_header(d).1),
            "forward_auth" => out.extend(copied_to(d).map(|(to, _)| vec![to.to_owned()])),
            _ => {}
        }
        changes_in(d.block.as_deref().unwrap_or(&[]), out);
    }
}

/// The most directives a Caddyfile's `import`s may come to.
const MOST_IMPORTED: usize = 20_000;

pub fn sent(folder: &Folder, file: &str, top: &[Directive], header: &str) -> Vec<Sent> {
    let mut snippets: HashMap<&str, &[Directive]> = HashMap::new();
    for d in top {
        if let (Some(name), Some(block)) = (
            d.name.strip_prefix('(').and_then(|n| n.strip_suffix(')')),
            d.block.as_deref(),
        ) {
            snippets.entry(name).or_insert(block);
        }
    }
    let mut changes = Vec::new();
    changes_in(top, &mut changes);
    let reader = Reader {
        folder,
        file,
        header,
        copies: copies(folder),
        changes,
        touched: RefCell::new(HashMap::new()),
        reordered: top
            .iter()
            .filter(|d| d.name.is_empty())
            .flat_map(|d| d.block.iter().flatten())
            .find(|d| d.name == "order" && d.args.iter().any(|a| rank(a) > 0))
            .map(|d| {
                State::Unsure(format!(
                    "{file} line {} changes the order Caddy runs its directives in",
                    d.line
                ))
            }),
    };
    let mut out = Vec::new();
    let mut left = MOST_IMPORTED;
    // A file brought in at the top may hold more sites, and so more ways to the app.
    for d in top.iter().filter(|d| d.name == "import") {
        out.push(reader.place(d, State::Unsure(reader.brought_in(d))));
    }
    for site in top
        .iter()
        .filter(|d| !d.name.is_empty() && !d.name.starts_with('('))
    {
        let Some(block) = &site.block else { continue };
        let block = pasted(block, &snippets, &[], 0, &mut left);
        if site.name.starts_with("&(") {
            // A named route runs where `invoke` names it.
            if holds_a_place(&block) {
                out.push(
                    reader.place(
                        site,
                        State::Unsure(
                            "it is a named route, whose place in the order cv does not follow"
                                .to_owned(),
                        ),
                    ),
                );
            }
            continue;
        }
        reader.walk(&block, State::Passed(String::new()), false, &mut out);
    }
    out
}

fn holds_a_place(block: &[Directive]) -> bool {
    block.iter().any(|d| {
        matches!(d.name.as_str(), "reverse_proxy" | "php_fastcgi" | "import")
            || d.block.as_deref().is_some_and(holds_a_place)
    })
}

/// The longest word an argument is put into. One left as it is reads as a value cv cannot tell.
const LONGEST: usize = 4_096;

/// A word with each `{args[0]}` of a snippet filled in, once: what is put in is not read for more.
fn filled(text: &str, given: &[String]) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{args") {
        out.push_str(before);
        let value = after.split_once('}').and_then(|(index, after)| {
            let index: usize = index
                .trim_start_matches(['[', '.'])
                .trim_end_matches(']')
                .parse()
                .ok()?;
            Some((given.get(index)?, after))
        });
        match value {
            Some((value, after)) if out.len() + value.len() <= LONGEST => {
                out.push_str(value);
                rest = after;
            }
            _ => {
                out.push_str("{args");
                rest = after;
            }
        }
    }
    out + rest
}

/// A block with each `import` of one of the file's snippets put in place, its arguments filled in. An `import` of
/// anything else is left, so that the block is known to hold more than the file shows.
fn pasted(
    block: &[Directive],
    snippets: &HashMap<&str, &[Directive]>,
    given: &[String],
    depth: usize,
    left: &mut usize,
) -> Vec<Directive> {
    let fill = |text: &String| filled(text, given);
    let mut out = Vec::new();
    for d in block {
        let args: Vec<String> = d.args.iter().map(fill).collect();
        if d.name == "import"
            && d.block.is_none()
            && depth < DEEPEST
            && let Some((name, given)) = args.split_first()
            && let Some(inner) = snippets.get(name.as_str())
            && *left > inner.len()
        {
            *left -= inner.len();
            out.extend(pasted(inner, snippets, given, depth + 1, left));
            continue;
        }
        out.push(Directive {
            name: fill(&d.name),
            args,
            line: d.line,
            block: d
                .block
                .as_ref()
                .map(|b| pasted(b, snippets, given, depth, left)),
        });
    }
    out
}

/// A directive's words after its matcher (`/path`, `*`, or `@name`), and whether it has one that leaves requests out.
fn after_matcher(args: &[String]) -> (bool, &[String]) {
    match args.split_first() {
        Some((first, rest)) if first.starts_with(['/', '@']) => (true, rest),
        Some((first, rest)) if first == "*" => (false, rest),
        _ => (false, args),
    }
}

/// The same of a `request_header`, whose first word may end in a colon, as `header_up`'s may not.
fn of_request_header(d: &Directive) -> (bool, Vec<String>) {
    let (some, words) = after_matcher(&d.args);
    let mut words = words.to_vec();
    if let Some(field) = words.first_mut()
        && let Some(bare) = field.strip_suffix(':')
    {
        *field = bare.to_owned();
    }
    (some, words)
}

/// What one `header_up` or `request_header` does to the header.
enum Does {
    Set(String),
    Add(String),
    TakesOut,
    /// `-*`, which Caddy does before anything is added or set.
    TakesAllOutFirst,
    Changes,
    Unread,
}

fn does(args: &[String], header: &str) -> Option<Does> {
    let field = args.first()?.to_ascii_lowercase();
    let header = header.to_ascii_lowercase();
    // Caddy cannot send a request on with a colon in a header's name, so what was meant is not known.
    if field.contains('{') || field.trim_end_matches(':').ends_with(&header) && field.ends_with(':')
    {
        return Some(Does::Unread);
    }
    let bare = field.trim_start_matches(['+', '-', '?', '>']);
    let value = || args.get(1).cloned().unwrap_or_default();
    if args.len() > 2 {
        return (bare == header || bare == "*").then_some(Does::Changes);
    }
    if field == "-*" {
        return Some(Does::TakesAllOutFirst);
    }
    if let Some(name) = field.strip_prefix('-') {
        let named = match (name.strip_prefix('*'), name.strip_suffix('*')) {
            (Some(end), Some(_)) => header.contains(end.trim_end_matches('*')),
            (Some(end), None) => header.ends_with(end),
            (None, Some(start)) => header.starts_with(start),
            (None, None) => name == header,
        };
        return named.then_some(Does::TakesOut);
    }
    if bare != header {
        return None;
    }
    Some(if field.starts_with('+') {
        Does::Add(value())
    } else {
        Does::Set(value())
    })
}

/// How the Caddy the folder names copies a header from a sign-in service's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Copies {
    Safely,
    /// It leaves a visitor's own when the answer holds none.
    Leaves(String),
    NotKnown,
}

fn copies(folder: &Folder) -> Copies {
    let images = folder
        .dockerfiles
        .iter()
        .flat_map(|d| d.stages.iter().map(|s| s.from.as_str()))
        .chain(
            folder
                .units
                .iter()
                .filter(|u| !u.helper)
                .filter_map(|u| u.image.as_deref()),
        );
    let mut safe = false;
    for name in images {
        let image = Image::parse(name);
        if image.repository.rsplit('/').next() != Some("caddy") {
            continue;
        }
        let tag = image.tag.unwrap_or_default();
        let parts: Vec<u32> = tag
            .split(['-', '+'])
            .next()
            .unwrap_or_default()
            .split('.')
            .map_while(|p| p.parse().ok())
            .collect();
        match parts.as_slice() {
            [2, 9 | 10, ..] | [2, 11, 0 | 1, ..] => return Copies::Leaves(name.to_owned()),
            [2, 11, _, ..] => safe = true,
            [2, minor, ..] if *minor != 11 => safe = true,
            _ => return Copies::NotKnown,
        }
    }
    if safe {
        Copies::Safely
    } else {
        Copies::NotKnown
    }
}

impl Reader<'_> {
    /// Goes through one block in the order Caddy runs it, with what holds of the header so far, and gives what holds
    /// after it.
    fn walk(&self, block: &[Directive], start: State, route: bool, out: &mut Vec<Sent>) -> State {
        let mut order: Vec<&Directive> = block.iter().collect();
        if !route {
            order.sort_by_key(|d| rank(&d.name));
        }
        // Caddy also sorts lines of one directive by their matchers, so two that differ are not followed.
        let changes: Vec<bool> = block
            .iter()
            .filter(|d| d.name == "request_header")
            .map(of_request_header)
            .filter(|(_, words)| does(words, self.header).is_some())
            .map(|(some, _)| some)
            .collect();
        let sorted = !route && changes.len() > 1 && changes.contains(&true);
        let mut state = start;
        // At most one `handle` of a block answers a request, so each begins from what held before the first of them.
        let mut handled: Option<State> = None;
        for d in order {
            if d.name.starts_with('@') {
                continue;
            }
            if matches!(d.name.as_str(), "handle" | "handle_path") {
                let inside = d.block.as_deref().unwrap_or(&[]);
                if self.walk(inside, state.clone(), false, out) != state {
                    handled = Some(State::Unsure(format!(
                        "{} line {} changes it for some requests and not for others",
                        self.file, d.line
                    )));
                }
                continue;
            }
            state = handled.take().unwrap_or(state);
            let (some, words) = of_request_header(d);
            let after = match d.name.as_str() {
                "request_header" => match does(&words, self.header) {
                    None => continue,
                    Some(_) if sorted => State::Unsure(format!(
                        "{} line {} and others change it for some requests and not for others",
                        self.file, d.line
                    )),
                    Some(what) => self.changed(&state, &[(what, d.line)]),
                },
                "forward_auth" => match self.copied(d) {
                    Some(from) => self.signed_in(&state, d, from),
                    None => continue,
                },
                "route" => self.walk(d.block.as_deref().unwrap_or(&[]), state.clone(), true, out),
                "handle_errors" => {
                    let inside =
                        State::Unsure("it answers an error, which cv does not follow".to_owned());
                    self.walk(d.block.as_deref().unwrap_or(&[]), inside, false, out);
                    continue;
                }
                "reverse_proxy" => {
                    let inside = d.block.as_deref().unwrap_or(&[]);
                    let sent = if inside.iter().any(|i| {
                        matches!(
                            i.name.as_str(),
                            "handle_response" | "import" | "replace_status"
                        )
                    }) {
                        State::Unsure(format!(
                            "{} line {} does more with the request than cv reads",
                            self.file, d.line
                        ))
                    } else {
                        let ops: Vec<(Does, usize)> = inside
                            .iter()
                            .filter(|i| i.name == "header_up")
                            .filter_map(|i| does(&i.args, self.header).map(|what| (what, i.line)))
                            .collect();
                        self.changed(self.reordered.as_ref().unwrap_or(&state), &ops)
                    };
                    let sent = self.passed(sent);
                    out.push(self.place(d, sent));
                    continue;
                }
                "php_fastcgi" => {
                    out.push(self.place(
                        d,
                        State::Unsure(
                            "cv does not read what `php_fastcgi` does with a header".to_owned(),
                        ),
                    ));
                    continue;
                }
                "import" | "invoke" => {
                    let why = self.brought_in(d);
                    out.push(self.place(d, State::Unsure(why.clone())));
                    State::Unsure(why)
                }
                name if !OWN.contains(&name) => State::Unsure(format!(
                    "{} line {} (`{name}`) is no directive of Caddy's own, and could set it",
                    self.file, d.line
                )),
                _ => continue,
            };
            state = if after == state || !some {
                after
            } else {
                State::Unsure(format!(
                    "{} line {} changes it for some requests and not for others",
                    self.file, d.line
                ))
            };
        }
        state
    }

    fn brought_in(&self, d: &Directive) -> String {
        format!(
            "{} line {} brings in `{}`, which cv does not follow and which could set the header, or send requests to the \
             app too",
            self.file,
            d.line,
            d.args.join(" ")
        )
    }

    fn place(&self, d: &Directive, state: State) -> Sent {
        let mut addresses: Vec<String> = Vec::new();
        if d.name == "reverse_proxy" {
            addresses.extend_from_slice(after_matcher(&d.args).1);
            for i in d.block.iter().flatten() {
                match i.name.as_str() {
                    "to" => addresses.extend_from_slice(&i.args),
                    "dynamic" => addresses.push("{an address it looks up}".to_owned()),
                    _ => {}
                }
            }
        }
        let to = if addresses.is_empty() {
            To {
                address: format!("what `{}` names", d.name),
                kind: match d.name.as_str() {
                    "import" | "invoke" => Kind::NotShown,
                    _ => Kind::Unknown,
                },
            }
        } else {
            to(self.folder, &addresses)
        };
        Sent {
            file: self.file.to_owned(),
            line: d.line,
            to,
            state,
        }
    }

    /// With nothing setting it, whether something in front of Caddy is meant to.
    fn passed(&self, state: State) -> State {
        match (&state, named_by_another(self.header)) {
            (State::Passed(_), Some(who)) => State::Unsure(format!(
                "nothing sets `{}` there, which is right only if {who} is in front of Caddy: its setup is in no file \
                 cv reads",
                self.header
            )),
            _ => state,
        }
    }

    /// What several changes made together come to. Caddy adds first, then sets, then takes out, then replaces.
    fn changed(&self, state: &State, ops: &[(Does, usize)]) -> State {
        let written = |value: &str, line: usize| Written {
            value: value.to_owned(),
            file: self.file.to_owned(),
            line,
        };
        // A value that names a header takes it as it was before any of these.
        let before = state;
        let mut state = state.clone();
        for (what, line) in ops {
            if matches!(what, Does::TakesAllOutFirst) {
                state = State::Set(written("", *line));
            }
        }
        for (what, line) in ops {
            if let Does::Add(value) = what {
                state = match (state, self.holds(value, *line, before)) {
                    // What the visitor sent stays beside what is added.
                    (State::Passed(_), _) => State::Visitor(written(&format!("+{value}"), *line)),
                    (State::Set(_), new) => new,
                    (other, _) => other,
                };
            }
        }
        for (what, line) in ops {
            if let Does::Set(value) = what {
                state = self.holds(value, *line, before);
            }
        }
        for (what, line) in ops {
            if matches!(what, Does::TakesOut) {
                state = State::Set(written("", *line));
            }
        }
        for (what, line) in ops {
            let settled = matches!(&state, State::Set(w) if w.value.is_empty());
            if matches!(what, Does::Unread) || (matches!(what, Does::Changes) && !settled) {
                state = State::Unsure(format!(
                    "{} line {line} changes it in a way cv does not read",
                    self.file
                ));
            }
        }
        state
    }

    /// Whether the file changes another header, so that it may not be what a visitor sent.
    fn is_touched(&self, header: &str) -> bool {
        *self
            .touched
            .borrow_mut()
            .entry(header.to_owned())
            .or_insert_with(|| {
                self.changes
                    .iter()
                    .any(|words| does(words, header).is_some())
            })
    }

    /// What a value leaves the header holding.
    fn holds(&self, value: &str, line: usize, before: &State) -> State {
        let mut unsure = None;
        let mut rest = value;
        while let Some((_, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}').unwrap_or((after, ""));
            rest = after;
            let name = name.to_ascii_lowercase();
            let sent = ["header.", "http.request.header."]
                .iter()
                .find_map(|start| name.strip_prefix(start));
            let cookie = name.starts_with("cookie.") || name.starts_with("http.request.cookie.");
            let sent = sent.or(cookie.then_some("cookie"));
            let own = sent.is_some_and(|sent| sent.eq_ignore_ascii_case(self.header));
            if own && matches!(before, State::Set(_)) {
                continue;
            }
            if own && let State::Unsure(why) = before {
                unsure = Some(why.clone());
            } else if let Some(sent) = sent.filter(|sent| !own && self.is_touched(sent)) {
                unsure = Some(format!(
                    "it is set from the visitor's `{sent}` header, which this file changes too, and cv does not follow that one"
                ));
            } else if let Some(who) = sent.and_then(named_by_another) {
                unsure = Some(format!(
                    "it is set from `{{{name}}}`, a header {who} writes when it is in front of Caddy, which is in no \
                     file cv reads"
                ));
            } else if sent.is_some()
                || [
                    "query.",
                    "cookie.",
                    "http.request.uri.query",
                    "http.request.cookie.",
                ]
                .iter()
                .any(|start| name.starts_with(start))
                || name == "query"
            {
                return State::Visitor(Written {
                    value: value.to_owned(),
                    file: self.file.to_owned(),
                    line,
                });
            } else if !name.starts_with("http.auth.user.") {
                // `http.auth.user.id` is set only once Caddy has checked who it is.
                unsure = Some(format!(
                    "it is set from `{{{name}}}`, and cv cannot tell what that holds"
                ));
            }
        }
        match unsure {
            Some(why) => State::Unsure(why),
            None => State::Set(Written {
                value: value.to_owned(),
                file: self.file.to_owned(),
                line,
            }),
        }
    }

    /// The line of `copy_headers` that copies the header, if one does.
    fn copied(&self, d: &Directive) -> Option<usize> {
        copied_to(d)
            .find(|(to, _)| to.eq_ignore_ascii_case(self.header))
            .map(|(_, line)| line)
    }

    /// After `forward_auth` has copied the header.
    fn signed_in(&self, state: &State, d: &Directive, line: usize) -> State {
        let copied = State::Set(Written {
            value: format!("copied from {}", after_matcher(&d.args).1.join(" ")),
            file: self.file.to_owned(),
            line,
        });
        if matches!(state, State::Set(_)) {
            return copied;
        }
        let says = match &self.copies {
            Copies::Safely => return copied,
            Copies::Leaves(image) => format!("this folder's image is `{image}`"),
            Copies::NotKnown => "no image in this folder says which version this is".to_owned(),
        };
        State::Unsure(format!(
            "{} line {line} copies it from the sign-in service's answer, but Caddy 2.9.0 to 2.11.1 passes on a \
             visitor's own when that answer holds none, and {says}",
            self.file
        ))
    }
}
