//! Each route Traefik sends requests on by, and what it does with one header there (backlog 1060).
//!
//! A route runs its entry point's middlewares, then its own, then its service's. `forwardAuth` takes out a visitor's own
//! copy of each header its `authResponseHeaders` names, and of no other; `headers` sets or takes out what
//! `customRequestHeaders` names; `basicAuth` and `digestAuth` write whom they let in into `headerField`. Read in the
//! source of 2.0.0, 2.11.0, and 3.8.3 (`pkg/middlewares`, `pkg/server/aggregator.go`, `pkg/provider/docker`) and tried on
//! 3.8.3 on 30 December 2026.

use crate::Folder;
use crate::passed_on::{Kind, Sent, State, To, Written, named_by_another, to};
use crate::traefik::{From, Source, is_image};
use crate::traefik_rules::given_elsewhere;
use crate::unit::Layer;
use std::cell::Cell;

/// Headers Traefik writes itself, over a visitor's own unless it is told to believe them (`XHeadersSet` in 3.8.3).
/// `X-Forwarded-User` is none of them.
const ITS_OWN: [&str; 13] = [
    "x-forwarded-proto",
    "x-forwarded-for",
    "x-forwarded-host",
    "x-forwarded-port",
    "x-forwarded-scheme",
    "x-forwarded-server",
    "x-forwarded-uri",
    "x-forwarded-method",
    "x-forwarded-prefix",
    "x-forwarded-tls-client-cert",
    "x-forwarded-tls-client-cert-info",
    "x-scheme",
    "x-real-ip",
];

/// How deep one middleware or service may name another.
const DEEPEST: usize = 8;

/// How many are followed in all: a few that each name all the others would else take hours.
const MOST: usize = 20_000;

/// What a list of middlewares does with the header.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Does {
    Nothing,
    Sets(Written),
    Unsure(String),
}

struct Reader<'a> {
    folder: &'a Folder,
    header: &'a str,
    /// What Traefik starts with, wherever that is written.
    starts: Vec<&'a Source>,
    /// The files and labels Traefik takes routes from, less the containers it is told to leave alone.
    read: Vec<&'a Source>,
    /// The hosts `forwardAuth` asks who a visitor is.
    sign_in: Vec<String>,
    /// How many more middlewares and services are followed.
    left: Cell<usize>,
}

/// A route's own settings, as far as they are asked here.
struct Route<'a> {
    source: &'a Source,
    line: usize,
    entries: Vec<(Option<String>, usize)>,
    own: Vec<(Option<String>, usize)>,
}

/// The path of one of a middleware's settings.
fn within<'a>(name: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    ["http", "middlewares", name]
        .into_iter()
        .chain(rest.iter().copied())
        .collect()
}

fn host(address: &str) -> Option<String> {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', ':']).next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// A header's name as Go writes it: `x-user` is `X-User`.
fn canonical(header: &str) -> String {
    header
        .split('-')
        .map(|part| {
            let mut letters = part.chars();
            letters.next().map_or(String::new(), |first| {
                first.to_ascii_uppercase().to_string() + &letters.as_str().to_ascii_lowercase()
            })
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// Whether an `authResponseHeadersRegex` made of plain letters, with `^` and `$` or without, holds a header. `None` for
/// any other, which cv does not work out.
fn plain_match(pattern: &str, header: &str) -> Option<bool> {
    let (from_start, rest) = match pattern.strip_prefix('^') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let (rest, to_end) = match rest.strip_suffix('$') {
        Some(rest) => (rest, true),
        None => (rest.strip_suffix(".*").unwrap_or(rest), false),
    };
    if !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let header = canonical(header);
    Some(match (from_start, to_end) {
        (true, true) => header == rest,
        (true, false) => header.starts_with(rest),
        (false, true) => header.ends_with(rest),
        (false, false) => header.contains(rest),
    })
}

impl<'a> Reader<'a> {
    fn new(folder: &'a Folder, header: &'a str) -> Reader<'a> {
        let sign_in = folder
            .traefik
            .iter()
            .flat_map(|s| &s.settings)
            .filter(|s| s.is(&["http", "middlewares", "*", "forwardAuth", "address"]))
            .filter_map(|s| host(s.value.as_deref()?))
            .collect();
        let starts: Vec<&Source> = folder
            .traefik
            .iter()
            .filter(|s| s.starts_traefik())
            .collect();
        let asked = by_default(&starts) == Some(false);
        let read = folder
            .traefik
            .iter()
            .filter(|s| match s.from {
                From::File => true,
                From::Labels => !asked || enabled(s) == Some(true),
                From::Container | From::Object => false,
            })
            .collect();
        Reader {
            folder,
            header,
            starts,
            read,
            sign_in,
            left: Cell::new(MOST),
        }
    }

    /// Whether one more is followed, this deep.
    fn follows(&self, deep: usize) -> bool {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        left > 0 && deep <= DEEPEST
    }

    /// The places that hold something of this name, and the name without what says which provider it is from: for labels,
    /// its own compose file's when that holds it. `None` for a provider cv does not read.
    fn holding(&self, kind: &str, named: &str, near: &Source) -> Option<(Vec<&'a Source>, String)> {
        let (name, from) = match named.rsplit_once('@') {
            None => (named, near.from),
            Some((name, "file")) => (name, From::File),
            Some((name, "docker" | "swarm")) => (name, From::Labels),
            Some(_) => return None,
        };
        let mut found: Vec<&Source> = self
            .read
            .iter()
            .copied()
            .filter(|s| s.from == from && s.has(&["http", kind, name]))
            .collect();
        // Two compose files are often two set-ups. Traefik takes a folder of files as one, and of two alike in name keeps
        // the one it reads first.
        if from == From::Labels && found.iter().any(|s| s.file == near.file) {
            found.retain(|s| s.file == near.file);
        }
        Some((found, name.to_owned()))
    }

    /// The middlewares of a list, in order: the last that speaks of the header decides, and one that cannot be read may
    /// have undone what came before it.
    fn all(&self, names: &[(Option<String>, usize)], near: &Source, deep: usize) -> Does {
        let mut does = Does::Nothing;
        for (name, line) in names {
            let one = match name {
                Some(name) => self.middleware(name, near, deep),
                None => Does::Unsure(format!(
                    "{} line {line} names a middleware that is filled in from somewhere else",
                    near.file
                )),
            };
            if one != Does::Nothing {
                does = one;
            }
        }
        does
    }

    fn middleware(&self, named: &str, near: &Source, deep: usize) -> Does {
        if !self.follows(deep) {
            return Does::Unsure(format!(
                "the middleware `{named}` is named too deep, or after too many others, to follow"
            ));
        }
        let found = self.holding("middlewares", named, near);
        let Some((sources, name)) = found.filter(|(sources, _)| !sources.is_empty()) else {
            return Does::Unsure(format!(
                "it goes through the middleware `{named}`, which no file here that cv reads holds"
            ));
        };
        let mut all = sources
            .into_iter()
            .map(|source| self.one(source, &name, deep));
        let first = all.next().unwrap_or(Does::Nothing);
        let alike = |other: &Does| {
            matches!(
                (&first, other),
                (Does::Nothing, Does::Nothing) | (Does::Sets(_), Does::Sets(_))
            )
        };
        if all.all(|other| alike(&other)) {
            first
        } else {
            Does::Unsure(format!(
                "the middleware `{named}` is written more than once here, and not alike"
            ))
        }
    }

    fn one(&self, source: &Source, name: &str, deep: usize) -> Does {
        if source.from == From::File
            && let Some(doubt) = source.doubts.first()
        {
            return Does::Unsure(why(doubt));
        }
        let sets = |value: String, line: usize| {
            Does::Sets(Written {
                value,
                file: source.file.clone(),
                line,
            })
        };
        if let Some(s) = source.under(&within(name, &["plugin"])).next() {
            return Does::Unsure(format!(
                "{} line {} has a plugin in its way (`{name}`), which can change a request's headers in a way cv does \
                 not read",
                source.file, s.line
            ));
        }
        let chain = source.list(&within(name, &["chain", "middlewares"]));
        if !chain.is_empty() {
            return self.all(&chain, source, deep + 1);
        }
        for (item, line) in source.list(&within(name, &["forwardAuth", "authResponseHeaders"])) {
            match item {
                Some(item) if item.eq_ignore_ascii_case(self.header) => {
                    return sets(self.answer(source, name), line);
                }
                Some(_) => {}
                None => {
                    return Does::Unsure(format!(
                        "the headers `{name}` takes are filled in from somewhere else ({} line {line})",
                        source.file
                    ));
                }
            }
        }
        if let Some(s) = source.last(&within(name, &["forwardAuth", "authResponseHeadersRegex"])) {
            match s.value.as_deref().map(|p| plain_match(p, self.header)) {
                Some(Some(true)) => return sets(self.answer(source, name), s.line),
                Some(Some(false)) => {}
                _ => {
                    return Does::Unsure(format!(
                        "whether the headers `{name}` takes hold `{}` is decided by a pattern cv does not work out ({} \
                         line {})",
                        self.header, source.file, s.line
                    ));
                }
            }
        }
        let custom = within(name, &["headers", "customRequestHeaders", self.header]);
        if let Some(s) = source.last(&custom) {
            let value = s.value.clone().unwrap_or_else(|| "a variable".to_owned());
            return sets(value, s.line);
        }
        for kind in ["basicAuth", "digestAuth"] {
            let Some(s) = source.last(&within(name, &[kind, "headerField"])) else {
                continue;
            };
            match s.value.as_deref() {
                Some(field) if field == canonical(self.header) => {
                    return sets(format!("whom `{name}` lets in"), s.line);
                }
                // Traefik writes the name as it is given, and a visitor's own copy can stand beside it.
                Some(field) if field.eq_ignore_ascii_case(self.header) => {
                    return Does::Unsure(format!(
                        "{} line {} writes the name as `{field}`, beside which some versions of Traefik keep a \
                         visitor's own `{}`",
                        source.file,
                        s.line,
                        canonical(self.header)
                    ));
                }
                Some(_) => {}
                None => {
                    return Does::Unsure(format!(
                        "the header `{name}` writes is filled in from somewhere else ({} line {})",
                        source.file, s.line
                    ));
                }
            }
        }
        Does::Nothing
    }

    fn answer(&self, source: &Source, name: &str) -> String {
        source
            .last(&["http", "middlewares", name, "forwardAuth", "address"])
            .and_then(|s| s.value.clone())
            .map_or_else(
                || format!("what `{name}` answers"),
                |address| format!("what {address} answers"),
            )
    }

    /// What is done to a request on this route: through each entry point it is served on, and then its service's own
    /// middlewares.
    fn state(&self, route: &Route, service: &Does) -> State {
        let mut through: Vec<Does> = Vec::new();
        for start in &self.starts {
            let mut names: Vec<String> = Vec::new();
            for (entry, line) in &route.entries {
                match entry {
                    Some(entry) => names.push(entry.clone()),
                    None => through.push(Does::Unsure(format!(
                        "the entry points it is served on are filled in from somewhere else ({} line {line})",
                        route.source.file
                    ))),
                }
            }
            if route.entries.is_empty() {
                names = entry_points(start);
            }
            if names.is_empty() {
                names.push(String::new());
            }
            for name in names {
                let first = start.list(&["entryPoints", &name, "http", "middlewares"]);
                let mut does = self.all(&first, route.source, 0);
                let own = self.all(&route.own, route.source, 0);
                if own != Does::Nothing {
                    does = own;
                }
                through.push(match (does, start.doubts.first()) {
                    (Does::Nothing, Some(doubt)) => Does::Unsure(why(doubt)),
                    (does, _) => does,
                });
            }
        }
        if self.starts.is_empty() {
            through.push(match self.all(&route.own, route.source, 0) {
                Does::Nothing => Does::Unsure(format!(
                    "nothing sets `{}` on that route, and no file here says how Traefik is started, where every route \
                     can be given a middleware",
                    self.header
                )),
                does => does,
            });
        }
        if *service != Does::Nothing {
            through = vec![service.clone()];
        }
        let bare = through.contains(&Does::Nothing);
        let unsure = through.iter().find_map(|does| match does {
            Does::Unsure(why) => Some(why.clone()),
            _ => None,
        });
        match (bare, unsure, through.into_iter().next()) {
            (true, _, _) => self.bare(),
            (_, Some(why), _) => State::Unsure(why),
            (_, _, Some(Does::Sets(written))) => State::Set(self.alias(written)),
            _ => self.bare(),
        }
    }

    /// Nothing sets the header.
    fn bare(&self) -> State {
        let header = self.header;
        if ITS_OWN.iter().any(|own| own.eq_ignore_ascii_case(header)) {
            return State::Unsure(format!(
                "`{header}` is one Traefik can write itself, over a visitor's own unless it is told to believe them"
            ));
        }
        if let Some(who) = named_by_another(header) {
            return State::Unsure(format!(
                "nothing sets `{header}` there, which is right only if {who} is in front of Traefik: its setup is in no \
                 file cv reads"
            ));
        }
        State::Passed(String::new())
    }

    /// With what a credit leaves open: Traefik passes on `X_User` beside `X-User`, and some programs read the two as one.
    fn alias(&self, mut written: Written) -> Written {
        let told = |start: &&Source| {
            let names = entry_points(start);
            !names.is_empty()
                && names.iter().all(|name| {
                    let strategy = ["entryPoints", name, "http", "aliasHeadersStrategy"];
                    start
                        .last(&strategy)
                        .and_then(|s| s.value.as_deref())
                        .is_some_and(|s| matches!(s, "delete" | "reject"))
                })
        };
        if self.header.contains('-') && !(self.starts.iter().all(told) && !self.starts.is_empty()) {
            if written.value.is_empty() {
                written.value = "taken out".to_owned();
            }
            written.value += &format!(
                " (a visitor's `{}` still passes, which some programs read as the same header; \
                 `aliasHeadersStrategy: delete`, in Traefik 3.7.12 and later, stops it)",
                self.header.replace('-', "_")
            );
        }
        written
    }

    /// What is at these addresses, with what signs people in known by its being asked.
    fn to(&self, addresses: &[String]) -> To {
        let mut to = to(self.folder, addresses);
        let asked = |address: &String| host(address).is_some_and(|h| self.sign_in.contains(&h));
        if to.kind == Kind::Unknown && !addresses.is_empty() && addresses.iter().all(asked) {
            to.kind = Kind::SignIn;
        }
        // One service is one app, by whichever of its ports it is reached.
        if to.kind == Kind::App
            && let [one] = addresses
            && let Some(name) = host(one)
        {
            to.address = format!("compose service `{name}`");
        }
        to
    }

    /// The container a service's labels are for.
    fn container(&self, source: &Source) -> To {
        let name = source.service().unwrap_or_default();
        let port = source
            .settings
            .iter()
            .find(|s| s.is(&["http", "services", "*", "loadBalancer", "server", "port"]))
            .and_then(|s| s.value.clone());
        let mut to = self.to(&[format!("{name}:{}", port.as_deref().unwrap_or("80"))]);
        if port.is_none() && to.kind != Kind::App {
            to.address = format!("compose service `{name}`");
        }
        to
    }

    /// Every place a service leads to, and what its own middlewares do on the way.
    fn places(
        &self,
        named: &str,
        near: &Source,
        before: &Does,
        deep: usize,
        out: &mut Vec<(To, Does)>,
    ) {
        // Traefik's own: its dashboard, and the like.
        if named.ends_with("@internal") {
            return;
        }
        let not_shown = |out: &mut Vec<(To, Does)>| {
            let to = To {
                address: format!("the service `{named}`"),
                kind: Kind::Unknown,
            };
            out.push((to, before.clone()));
        };
        if !self.follows(deep) {
            return not_shown(out);
        }
        let found = self.holding("services", named, near);
        let Some((sources, name)) = found.filter(|(sources, _)| !sources.is_empty()) else {
            return not_shown(out);
        };
        for source in sources {
            let own = source.list(&["http", "services", &name, "middlewares"]);
            let does = match self.all(&own, source, 0) {
                Does::Nothing => before.clone(),
                does => does,
            };
            if source.from == From::Labels {
                out.push((self.container(source), does));
                continue;
            }
            let of_it = ["http", "services", &name];
            let mut servers = Vec::new();
            for s in source.under(&of_it) {
                let rest: Vec<&str> = s.path[3..].iter().map(String::as_str).collect();
                let is = |path: &[&str]| {
                    rest.len() == path.len()
                        && rest
                            .iter()
                            .zip(path)
                            .all(|(own, asked)| *asked == "*" || own.eq_ignore_ascii_case(asked))
                };
                let another = is(&["weighted", "services", "*", "name"])
                    || is(&["highestRandomWeight", "services", "*", "name"])
                    || is(&["mirroring", "service"])
                    || is(&["mirroring", "mirrors", "*", "name"])
                    || is(&["failover", "service"])
                    || is(&["failover", "fallback"]);
                let value = s
                    .value
                    .clone()
                    .unwrap_or_else(|| "${a variable}".to_owned());
                if is(&["loadBalancer", "servers", "*", "url"]) {
                    servers.push(value);
                } else if another {
                    self.places(&value, source, &does, deep + 1, out);
                }
            }
            if !servers.is_empty() {
                out.push((self.to(&servers), does));
            }
        }
    }

    fn routes(&self, out: &mut Vec<Sent>) {
        // Each route labels give: its name, its service, and where it stands in `out`.
        let mut labelled: Vec<(String, Option<&str>, usize)> = Vec::new();
        for source in &self.read {
            for name in source.names(&["http", "routers"]) {
                let of_it = |last| ["http", "routers", name, last];
                let service = source.last(&of_it("service"));
                let route = Route {
                    source,
                    line: source
                        .under(&["http", "routers", name])
                        .next()
                        .map_or(source.line, |s| s.line),
                    entries: source.list(&of_it("entryPoints")),
                    own: source.list(&of_it("middlewares")),
                };
                let mut places = Vec::new();
                match service.map(|s| s.value.as_deref()) {
                    Some(Some(named)) => {
                        self.places(named, source, &Does::Nothing, 0, &mut places);
                    }
                    Some(None) => places.push((
                        To {
                            address: "a service filled in from somewhere else".to_owned(),
                            kind: Kind::Unknown,
                        },
                        Does::Nothing,
                    )),
                    None if source.from == From::Labels => {
                        places.push((self.container(source), Does::Nothing));
                    }
                    // A route with no service leads only to the routes that name it as theirs.
                    None => {}
                }
                let above = source.list(&of_it("parentRefs"));
                for (to, does) in places {
                    let mut state = self.state(&route, &does);
                    if let State::Passed(_) = state {
                        if !above.is_empty() {
                            state = State::Unsure(
                                "it comes after another route (`parentRefs`), whose middlewares cv does not follow"
                                    .to_owned(),
                            );
                        } else if let (From::File, Some(doubt)) =
                            (source.from, source.doubts.first())
                        {
                            state = State::Unsure(why(doubt));
                        }
                    }
                    if source.from == From::Labels {
                        labelled.push((name.to_ascii_lowercase(), source.service(), out.len()));
                    }
                    out.push(Sent {
                        file: source.file.clone(),
                        line: route.line,
                        to,
                        state,
                    });
                }
            }
            self.connections(source, out);
        }
        settle_files(&labelled, out);
    }

    /// A TCP route sends whole connections on, with whatever is in them.
    fn connections(&self, source: &Source, out: &mut Vec<Sent>) {
        for name in source.names(&["tcp", "routers"]) {
            let to = match (
                source.from,
                source.last(&["tcp", "routers", name, "service"]),
            ) {
                (From::Labels, _) => self.container(source),
                (_, Some(service)) => {
                    let service = service.value.as_deref().unwrap_or_default();
                    let servers = [
                        "tcp",
                        "services",
                        service,
                        "loadBalancer",
                        "servers",
                        "*",
                        "address",
                    ];
                    let addresses: Vec<String> = source
                        .settings
                        .iter()
                        .filter(|s| s.is(&servers))
                        .filter_map(|s| s.value.clone())
                        .collect();
                    self.to(&addresses)
                }
                _ => continue,
            };
            if to.kind == Kind::App {
                out.push(Sent {
                    file: source.file.clone(),
                    line: source
                        .under(&["tcp", "routers", name])
                        .next()
                        .map_or(source.line, |s| s.line),
                    to,
                    state: State::Unsure(
                        "it is a TCP route, which passes on whatever is sent, and cv cannot tell whether that is web \
                         requests"
                            .to_owned(),
                    ),
                });
            }
        }
    }

    /// Traefik gives a container that names no route one of its own, unless `exposedByDefault` is off.
    fn unasked(&self, out: &mut Vec<Sent>) {
        let Some(all) = by_default(&self.starts) else {
            return;
        };
        let built = self.folder.units.iter().filter(|u| {
            u.layer == Layer::Compose
                && u.build.is_some()
                && !u.image.as_deref().is_some_and(is_image)
        });
        for unit in built {
            let own = unit.name.split('`').nth(1).unwrap_or_default();
            let labels = || {
                self.folder
                    .traefik
                    .iter()
                    .filter(|s| s.from == From::Labels && s.service() == Some(own))
            };
            let asks = labels().any(|s| enabled(s) == Some(true));
            let spoken_for = labels().any(|s| {
                enabled(s) == Some(false)
                    || ["http", "tcp", "udp"]
                        .iter()
                        .any(|kind| s.has(&[kind, "routers"]))
            });
            if spoken_for || !(all || asks) {
                continue;
            }
            let bare = Source {
                from: From::Labels,
                file: unit.file.clone(),
                line: unit.line,
                layer: Layer::Compose,
                name: String::new(),
                settings: Vec::new(),
                doubts: Vec::new(),
                image: None,
            };
            let route = Route {
                source: &bare,
                line: unit.line,
                entries: Vec::new(),
                own: Vec::new(),
            };
            let state = match self.state(&route, &Does::Nothing) {
                State::Passed(_) if asks => State::Passed(
                    " (its labels turn Traefik on and name no route, and Traefik then makes one)"
                        .to_owned(),
                ),
                State::Passed(_) => State::Unsure(
                    "Traefik gives a container that names no route one of its own, with no sign-in in front of it, \
                     unless `exposedByDefault` is off, and cv cannot tell whether it does here"
                        .to_owned(),
                ),
                state => state,
            };
            let to = self.to(&[format!("{own}:80")]);
            out.push(Sent {
                file: unit.file.clone(),
                line: unit.line,
                to,
                state,
            });
        }
    }

    /// Why there may be more routes than this folder shows.
    fn more(&self, out: &mut Vec<Sent>) {
        let mut unsure = |file: &str, line: usize, why: String| {
            out.push(Sent {
                file: file.to_owned(),
                line,
                to: To {
                    address: String::new(),
                    kind: Kind::NotShown,
                },
                state: State::Unsure(why),
            });
        };
        for source in &self.folder.traefik {
            match source.from {
                From::Object if source.has(&["http", "routers"]) => unsure(
                    &source.file,
                    source.line,
                    format!(
                        "{} is a route, and cv does not read what stands in front of one written there",
                        source.name
                    ),
                ),
                From::Labels => {
                    if let Some(doubt) = source.doubts.first() {
                        unsure(&source.file, source.line, why(doubt));
                    }
                }
                _ => {}
            }
        }
        if let Some(why) = given_elsewhere(self.folder, &["docker", "swarm"]) {
            unsure("", 0, why);
        }
    }
}

fn why(doubt: &crate::terraform_source::Doubt) -> String {
    use crate::terraform_source::Doubt;
    let (Doubt::Replaced(why) | Doubt::Open(why) | Doubt::Unsure(why) | Doubt::Environment(why)) =
        doubt;
    why.clone()
}

/// Whether a container's labels turn Traefik on for it, or off.
fn enabled(source: &Source) -> Option<bool> {
    source.last(&["enable"]).and_then(|s| s.flag())
}

/// Whether Traefik serves containers that do not ask it to: `None` when nothing here has it read them.
fn by_default(starts: &[&Source]) -> Option<bool> {
    let mut out = None;
    for start in starts {
        for provider in ["docker", "swarm"] {
            if start.has(&["providers", provider]) {
                let set = start.last(&["providers", provider, "exposedByDefault"]);
                let on = set.is_none_or(|s| s.flag() != Some(false));
                out = Some(out.unwrap_or(false) || on);
            }
        }
    }
    out
}

/// The entry points that serve a route naming none: those marked for it, or else all but the dashboard's own.
fn entry_points(start: &Source) -> Vec<String> {
    let all = start.names(&["entryPoints"]);
    let marked: Vec<String> = all
        .iter()
        .filter(|name| {
            start
                .last(&["entryPoints", name, "asDefault"])
                .is_some_and(|s| s.flag() == Some(true))
        })
        .map(|name| (*name).to_owned())
        .collect();
    if !marked.is_empty() {
        return marked;
    }
    all.into_iter()
        .filter(|name| !name.eq_ignore_ascii_case("traefik"))
        .map(str::to_owned)
        .collect()
}

/// One route of one service in two compose files is one route, where compose reads both, and which says what it does is
/// then not known here.
fn settle_files(labelled: &[(String, Option<&str>, usize)], out: &mut [Sent]) {
    let mut unlike: Vec<(usize, String)> = Vec::new();
    for (name, service, at) in labelled {
        for (other_name, other_service, other) in labelled {
            let same = name == other_name && service == other_service;
            let (one, two) = (&out[*at], &out[*other]);
            if same
                && one.file != two.file
                && std::mem::discriminant(&one.state) != std::mem::discriminant(&two.state)
            {
                unlike.push((*at, two.file.clone()));
            }
        }
    }
    for (at, other) in unlike {
        out[at].state = State::Unsure(format!(
            "{other} gives the same route other middlewares, and which of the two files counts is decided when compose runs"
        ));
    }
}

pub fn sent(folder: &Folder, header: &str) -> Vec<Sent> {
    let reader = Reader::new(folder, header);
    let mut out = Vec::new();
    reader.routes(&mut out);
    reader.unasked(&mut out);
    // One middleware is often given to many routes, so its being in front of a program run from an image does not say that
    // program is the app, where another is known to be, or where one is built here and no route to it is shown.
    if out.iter().any(|s| s.to.kind == Kind::App) {
        out.retain(|s| s.to.kind != Kind::Another);
    } else if folder
        .units
        .iter()
        .any(|u| u.layer == Layer::Compose && u.build.is_some())
    {
        for s in &mut out {
            if s.to.kind == Kind::Another && matches!(s.state, State::Passed(_)) {
                s.state = State::Unsure(format!(
                    "nothing sets `{header}` for them, and cv cannot tell whether that is the app: the one built here has no \
                     route"
                ));
            }
        }
    }
    reader.more(&mut out);
    out
}
