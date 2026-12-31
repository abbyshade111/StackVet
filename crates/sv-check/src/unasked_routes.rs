//! The routes in the app's code that no request of the run reached (backlog 0887; ADR-173).
//!
//! The checks of who may see what ask for the pages `stackvet.toml` lists, and the AI coding tool writes that list, so a
//! page it left out was never tried and nothing said so. This sets the routes `route_guards` reads beside the requests
//! that were sent to the running app and answered, and asks for the rest once, after everything else. It makes no finding
//! and credits nothing: a route here may be meant for everybody, and only the owner knows which are. While any is left,
//! what the other checks credit for V8.2.1 is in part (`credit_in_part`). A page the owner confirmed as meant for everybody,
//! and that a stranger was shown in the run, is not one of those left (`public_word`; ADR-176).
//!
//! # When a route was asked about
//!
//! When a request of its method, to an address its pattern fits, was answered. Being named in `stackvet.toml` is not
//! enough. Of several patterns that fit one address, the one with the most plain words is the one it reached: `/notes/new`
//! is not a request for `/notes/<id>`.
//!
//! A router or a blueprint is often put under a prefix somewhere else in the code, so `/notes` may be served as
//! `/api/notes`. An address no pattern fits whole is therefore compared by its end. Where that is a guess, it is the kind
//! of guess that calls a route asked about, never one that calls a page guarded.
//!
//! An answer of 405 says the app takes no request of that method there, and one of 429 that its limiter stopped the
//! request on the way, so neither is a route's answer. One of 404 says there is no such page, so it is no answer from a route written in plain words, nor from one that
//! takes any address at all. From `/notes/<id>` it may be, for a note that is not there.

use crate::route_guards::{EVERY_ROUTE, RouteLine, shown_path};
use crate::{Tier, Verified};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

/// A request that was sent to the running app and answered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reached {
    pub method: String,
    /// As sent, with any query.
    pub path: String,
    pub status: u16,
}

/// The most routes listed; `UnaskedRoutes::unasked` counts them all.
pub const MOST_LISTED: usize = 60;

/// The routes nothing asked about, and what they are out of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct UnaskedRoutes {
    /// Whether the app was started and asked anything. When it was not, nothing below but `read` is filled: every route
    /// would be in the list, which says nothing of any of them.
    pub app_ran: bool,
    /// How many routes were read in the code.
    pub read: usize,
    /// How many of them, or some method of them, no request reached.
    pub unasked: usize,
    /// Those: the ones to look at first, then the ones with no check written on them, and then in file and line order.
    /// Each has the methods nothing was sent with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
    /// How many of them a plain request could have reached and were not asked for, past `MOST_ASKED`.
    #[serde(skip_serializing_if = "is_zero")]
    pub past_the_limit: usize,
    /// Those left out of `routes` because the owner confirmed a page there as meant for everybody, and somebody not
    /// signed in was shown it (ADR-176). Each has the methods that only read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub everybody: Vec<Route>,
    /// The checks written on every route at once, which may cover any of these.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub everywhere: Vec<Route>,
}

/// A route as the code declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Route {
    pub method: String,
    pub path: String,
    pub file: String,
    pub line: usize,
    /// What is written on it to decide who may use it; empty when nothing was found.
    pub guards: Vec<String>,
    /// What it answered when it was asked for after everything else, as somebody not signed in; `None` when it was not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<Answer>,
    /// The code writes a check on it, and somebody not signed in got a page all the same.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub look_first: bool,
    /// The page `stackvet.toml` lists as meant for everybody that this route serves, when it lists one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public: Option<PublicPage>,
}

/// A page `[stack.run.users] public` lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PublicPage {
    /// Its address, with anything in it that may be a key cut short.
    pub page: String,
    /// Whether the app's owner confirmed it through `sv review`.
    pub confirmed: bool,
}

/// What a run showed of the app's routes, and which pages are said to be for everybody.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shown<'a> {
    /// What the run's questions reached.
    pub reached: &'a [Reached],
    /// What somebody not signed in was answered after them (`ask`).
    pub answered: &'a [Answered],
    /// The pages `stackvet.toml` lists as meant for everybody (`public_word::listed`).
    pub listed: &'a [String],
    /// Those of them the app's owner confirmed (`public_word::confirmed`).
    pub confirmed: &'a [String],
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The pages a browser opened, from what it was told to do and what it answered: each address asked for, and the one it
/// was sent on to. What a form it submitted came to is left out, since the answer does not say with which method.
pub fn opened(actions: &[crate::browser::Action], answers: &[serde_json::Value]) -> Vec<Reached> {
    use crate::browser::Action;
    let mut out = Vec::new();
    for (action, answer) in actions.iter().zip(answers) {
        let (Action::Goto(asked) | Action::Fill { page: asked, .. }) = action else {
            continue;
        };
        let status = answer.get("status").and_then(serde_json::Value::as_u64);
        let Some(status) = status.and_then(|s| u16::try_from(s).ok()) else {
            continue;
        };
        let landed = answer.get("path").and_then(serde_json::Value::as_str);
        for path in std::iter::once(asked.as_str()).chain(landed.filter(|p| p != asked)) {
            out.push(Reached {
                method: "GET".to_owned(),
                path: path.to_owned(),
                status,
            });
        }
    }
    out
}

/// Sets `routes` beside what the run showed, `None` when the app was not started.
pub fn compare(routes: &[RouteLine], shown: Option<Shown>) -> UnaskedRoutes {
    let Some(shown) = shown else {
        return UnaskedRoutes {
            read: routes.iter().filter(|r| r.method != EVERY_ROUTE).count(),
            ..UnaskedRoutes::default()
        };
    };
    let as_said = |r: &RouteLine, method: String| Route {
        method,
        path: shown_path(&r.path),
        file: r.file.clone(),
        line: r.line,
        guards: r.guards.clone(),
        answered: None,
        look_first: false,
        public: None,
    };
    let Settled {
        read,
        left,
        everybody,
    } = settled(routes, shown);
    let with_page = |l: &Left| {
        let mut said = as_said(l.route, l.methods.join(", "));
        if let Some(named) = &l.named {
            said.public = Some(PublicPage {
                page: shown_path(named.page),
                confirmed: named.confirmed,
            });
            said.answered = named.answer.cloned();
        }
        said
    };
    let mut out = UnaskedRoutes {
        app_ran: true,
        read,
        unasked: left.len(),
        everybody: everybody.iter().map(with_page).collect(),
        everywhere: routes
            .iter()
            .filter(|r| r.method == EVERY_ROUTE)
            .map(|r| as_said(r, r.method.clone()))
            .collect(),
        ..UnaskedRoutes::default()
    };
    for one in &left {
        let mut said = with_page(one);
        if said.answered.is_none()
            && let Some(address) = plain_address(one.route, &one.methods)
        {
            said.answered = answer_from(shown.answered, &address).cloned();
            out.past_the_limit += usize::from(said.answered.is_none());
        }
        // The code writes a check on it, and somebody not signed in got a page that does not ask for a password.
        said.look_first =
            !said.guards.is_empty() && said.answered.as_ref().is_some_and(Answer::opened);
        out.routes.push(said);
    }
    out.routes.sort_by_key(|r| !r.look_first);
    out.routes.truncate(MOST_LISTED);
    out
}

fn answer_from<'a>(answered: &'a [Answered], address: &str) -> Option<&'a Answer> {
    answered
        .iter()
        .find(|a| a.address == address)
        .map(|a| &a.answer)
}

/// A route left, or taken off, with the methods it is so for.
struct Left<'a> {
    route: &'a RouteLine,
    methods: Vec<&'a str>,
    /// The page listed as meant for everybody that it serves.
    named: Option<Named<'a>>,
}

struct Named<'a> {
    page: &'a str,
    confirmed: bool,
    answer: Option<&'a Answer>,
}

impl Named<'_> {
    /// Whether it counts: the owner said the page is for everybody, and in this run a stranger was shown it. Neither is
    /// enough alone, since a private page left open answers a stranger just the same.
    fn counts(&self) -> bool {
        self.confirmed && self.answer.is_some_and(Answer::opened)
    }
}

struct Settled<'a> {
    /// How many routes were read.
    read: usize,
    left: Vec<Left<'a>>,
    /// Those a page confirmed as meant for everybody, and shown to a stranger, takes off `left`.
    everybody: Vec<Left<'a>>,
}

/// The routes no question of the run reached, and those of them that are pages meant for everybody.
fn settled<'a>(routes: &'a [RouteLine], shown: Shown<'a>) -> Settled<'a> {
    let (read, unreached) = unreached(routes, shown.reached);
    let taken = taken(routes);
    let pages: Vec<(&'a str, Vec<usize>)> = shown
        .listed
        .iter()
        .map(|page| (page.as_str(), served_by(&taken, page)))
        .collect();
    let mut out = Settled {
        read,
        left: Vec::new(),
        everybody: Vec::new(),
    };
    for (route, mut methods) in unreached {
        // Only reading is what a page shown says anything of. A route the code writes without a method counts as one
        // for reading, as it does for any other question.
        let reads = |m: &&str| matches!(*m, "GET" | "ANY" | "ALL");
        let named = methods
            .iter()
            .any(reads)
            .then(|| {
                pages
                    .iter()
                    .filter(|(_, serves)| serves.iter().any(|i| std::ptr::eq(taken[*i].0, route)))
                    .map(|(page, _)| Named {
                        page,
                        confirmed: shown.confirmed.iter().any(|c| c == page),
                        answer: answer_from(shown.answered, page),
                    })
                    .max_by_key(|named| (named.counts(), named.confirmed))
            })
            .flatten();
        let named = match named {
            Some(named) if named.counts() => {
                out.everybody.push(Left {
                    route,
                    methods: methods.iter().copied().filter(reads).collect(),
                    named: Some(named),
                });
                methods.retain(|m| !reads(m));
                if methods.is_empty() {
                    continue;
                }
                None
            }
            other => other,
        };
        out.left.push(Left {
            route,
            methods,
            named,
        });
    }
    out
}

/// The routes a page at `address` is served by, never one that takes any address there is: one page says nothing of the
/// rest of those.
fn served_by(taken: &[Taken], address: &str) -> Vec<usize> {
    let path = address.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let mut found = reached_by(taken, &parts, 200);
    found.retain(|i| !taken[*i].1.0.iter().any(|p| matches!(p, Part::Rest(_))));
    found
}

/// The routes of the code each page of `pages` is served by, for a person to see what a page listed as meant for
/// everybody stands for (`sv review`): none for one no route read serves.
pub fn serving<'r>(routes: &'r [RouteLine], page: &str) -> Vec<&'r RouteLine> {
    let taken = taken(routes);
    served_by(&taken, page)
        .into_iter()
        .map(|i| taken[i].0)
        .collect()
}

/// The requirement that each function of the app is only for those with permission to use it.
const FUNCTION_ACCESS: &str = "V8.2.1";

/// Makes every credit a check gives for V8.2.1 one in part when any of `routes` was `reached` by no request, and says
/// why, as a requirement and a reason; `None` when no such credit is there, or no route was left (backlog 1002; ADR-173,
/// Later). The requirement asks about each function of the app, and one nothing asked about is one nothing is known of.
/// What was asked last, as somebody not signed in (`ask`), is not among what was reached: it says nothing of who else gets
/// in. A page meant for everybody is not one left, and the credit then says whose word that is (ADR-176).
pub fn credit_in_part(
    routes: &[RouteLine],
    shown: Shown,
    verified: &mut Vec<Verified>,
) -> Option<(String, String)> {
    let Settled {
        read,
        left,
        everybody,
    } = settled(routes, shown);
    let about = |v: &Verified| {
        v.tier == Tier::Checked && v.requirement_ids.iter().any(|id| id == FUNCTION_ACCESS)
    };
    if !everybody.is_empty() {
        for credit in verified.iter_mut().filter(|v| about(v)) {
            credit.scope.push_str(&format!(
                "; {} {} meant for everybody, on the owner's word through `sv review`, and shown to somebody not signed in",
                everybody.len(),
                if everybody.len() == 1 { "route is" } else { "routes are" }
            ));
        }
    }
    if left.is_empty() || !verified.iter().any(about) {
        return None;
    }
    let unconfirmed = left
        .iter()
        .filter(|l| l.named.as_ref().is_some_and(|n| !n.confirmed))
        .count();
    let left = format!(
        "{} of the {read} {} StackVet read in the code",
        left.len(),
        if read == 1 { "route" } else { "routes" }
    );
    let mut out = Vec::with_capacity(verified.len() + 1);
    for mut credit in std::mem::take(verified) {
        if about(&credit) {
            // Made as a credit of its own, not copied, so the suite's count of credits made and marked in part
            // (`tools/coverage.py --credits`) holds one of each for it.
            let scope = format!("{}; {left} had no question sent to them", credit.scope);
            out.push(
                Verified::new(&credit.check_id, &[FUNCTION_ACCESS], scope)
                    .with_evidence(credit.evidence.clone())
                    .in_part(),
            );
            // What else the same check is evidence of is as it was.
            credit.requirement_ids.retain(|id| id != FUNCTION_ACCESS);
            if credit.requirement_ids.is_empty() {
                continue;
            }
        }
        out.push(credit);
    }
    *verified = out;
    Some((
        FUNCTION_ACCESS.to_owned(),
        format!(
            "Who may use every part of the app: no question reached {left}, so this is checked in part at most. The \
             report's section \"Routes in the code that nothing asked about\" names them.{}",
            match unconfirmed {
                0 => String::new(),
                n => format!(
                    " {n} of them {} in stackvet.toml under `public`, as meant for everybody, which counts only once the \
                     app's owner confirms it: run `sv review`, and confirm the list if it is right.",
                    if n == 1 { "is listed" } else { "are listed" }
                ),
            }
        ),
    ))
}

/// A route no request reached, with the methods nothing was sent with.
type Unreached<'r> = (&'r RouteLine, Vec<&'r str>);

/// A route, its pattern, and the methods it takes that are its own to answer.
type Taken<'r> = (&'r RouteLine, Pattern, Vec<&'r str>);

/// Those of `routes` that are routes and not checks on all of them.
fn taken(routes: &[RouteLine]) -> Vec<Taken<'_>> {
    routes
        .iter()
        .filter(|r| r.method != EVERY_ROUTE)
        .filter_map(|r| {
            // What a framework answers by itself for a route is not a way in of its own.
            let methods: Vec<&str> = r
                .method
                .split(", ")
                .filter(|m| !matches!(*m, "HEAD" | "OPTIONS"))
                .collect();
            (!methods.is_empty()).then(|| (r, Pattern::of(r), methods))
        })
        .collect()
}

/// How many of `routes` are routes and not checks on all of them, and those no request reached: the ones with no check
/// written on them first, and then in the order given.
fn unreached<'r>(routes: &'r [RouteLine], reached: &[Reached]) -> (usize, Vec<Unreached<'r>>) {
    let routes = taken(routes);
    let mut asked: Vec<Vec<bool>> = routes
        .iter()
        .map(|(_, _, m)| vec![false; m.len()])
        .collect();
    for request in reached.iter().filter(|r| !matches!(r.status, 405 | 429)) {
        let path = request.path.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        for i in reached_by(&routes, &parts, request.status) {
            for (n, method) in routes[i].2.iter().enumerate() {
                if method.eq_ignore_ascii_case(&request.method)
                    || matches!(*method, "ANY" | "ALL" | RESOURCES)
                {
                    asked[i][n] = true;
                }
            }
        }
    }
    let read = routes.len();
    let mut left: Vec<Unreached> = routes
        .into_iter()
        .zip(asked)
        .map(|((route, _, methods), asked)| {
            let left = methods.into_iter().zip(asked).filter(|(_, asked)| !asked);
            (route, left.map(|(m, _)| m).collect())
        })
        .filter(|(_, left): &Unreached| !left.is_empty())
        .collect();
    left.sort_by_key(|(r, _)| !r.guards.is_empty());
    (read, left)
}

/// The most routes asked for, each once.
pub const MOST_ASKED: usize = 30;

/// What a route's address came back with, when it was asked for as somebody not signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// The address asked for, which is written in no file: it may hold a key.
    address: String,
    answer: Answer,
}

/// What somebody not signed in was answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Answer {
    /// `None` when there was no answer.
    pub status: Option<u16>,
    /// Where it sent them on to, without any query.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_to: Option<String>,
    /// Whether the page has a box to type a password in, as a sign-in page does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub password_box: bool,
}

impl Answer {
    /// Whether it was a page, and not one that asks for a password.
    pub(crate) fn opened(&self) -> bool {
        self.status.is_some_and(|s| (200..300).contains(&s)) && !self.password_box
    }
}

/// The address a plain `GET` can be sent to for a route: `None` for one not left for `GET`, and for one whose address has
/// a part to fill in.
pub(crate) fn plain_address(route: &RouteLine, left: &[&str]) -> Option<String> {
    let pattern = Pattern::of(route);
    if !left.iter().any(|m| matches!(*m, "GET" | "ANY" | "ALL"))
        || pattern.words() < pattern.0.len()
    {
        return None;
    }
    let path = route.path.trim_end_matches("{$}").trim_end_matches('$');
    let plain = path
        .chars()
        .all(|c| c.is_ascii_graphic() && !"?#\\^\"'<>".contains(c));
    plain.then(|| format!("/{}", path.trim_start_matches('/')))
}

/// Asks once, as somebody not signed in, for each page `listed` as meant for everybody, at most `MOST_LISTED`, and then for
/// each other route no request reached and a plain `GET` can, at most `MOST_ASKED`.
/// For after everything else the run does: a route nobody named may change what the app holds, or stop it. Sent in one go
/// and not waited for when the app's limiter says no, since nothing rests on the answers.
pub fn ask(
    http: &mut dyn crate::signed_in::Http,
    routes: &[RouteLine],
    reached: &[Reached],
    listed: &[String],
) -> Vec<Answered> {
    let mut addresses: Vec<String> = Vec::new();
    for page in listed {
        if !addresses.contains(page) && addresses.len() < MOST_LISTED {
            addresses.push(page.clone());
        }
    }
    let pages = addresses.len();
    let left = settled(
        routes,
        Shown {
            reached,
            listed: &addresses.clone(),
            ..Shown::default()
        },
    )
    .left
    .into_iter()
    .filter(|l| l.named.is_none())
    .filter_map(|l| plain_address(l.route, &l.methods))
    .collect::<Vec<_>>();
    for address in left {
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    addresses.truncate(pages + MOST_ASKED);
    if addresses.is_empty() {
        return Vec::new();
    }
    let requests: Vec<crate::probes::ProbeRequest> = addresses
        .iter()
        .enumerate()
        .map(|(n, address)| crate::probes::ProbeRequest {
            id: format!("unasked-route:{}", n + 1),
            method: "GET".to_owned(),
            path: address.clone(),
            headers: Vec::new(),
            body: None,
        })
        .collect();
    let mut answers = http.send_in_turn(&requests).unwrap_or_default().into_iter();
    addresses
        .into_iter()
        .map(|address| Answered {
            address,
            answer: answers
                .next()
                .flatten()
                .map(|a| read(&a))
                .unwrap_or_default(),
        })
        .collect()
}

/// What an answer to somebody not signed in comes to.
pub(crate) fn read(response: &crate::probes::ProbeResponse) -> Answer {
    static PASSWORD_BOX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)<input\b[^>]*\btype\s*=\s*["']?password\b"#).expect("a fixed pattern")
    });
    let sent_to = (300..400).contains(&response.status).then(|| {
        let location = response.header("location").unwrap_or("");
        shown_path(location.split(['?', '#']).next().unwrap_or(""))
    });
    Answer {
        status: Some(response.status),
        sent_to: sent_to.filter(|to| !to.is_empty()),
        password_box: PASSWORD_BOX.is_match(&response.body),
    }
}

/// What Rails calls the routes `resources :notes` makes: `/notes`, and those under it.
const RESOURCES: &str = "RESOURCES";

/// The routes a request for the address of `parts` reached: those of the pattern that fits it best, compared whole, and
/// by its end when none fits whole.
fn reached_by(routes: &[Taken], parts: &[&str], status: u16) -> Vec<usize> {
    let best = |fits: &dyn Fn(&Pattern) -> bool| -> Vec<usize> {
        let fitting: Vec<usize> = (0..routes.len()).filter(|i| fits(&routes[*i].1)).collect();
        let most = fitting.iter().map(|i| routes[*i].1.closeness()).max();
        fitting
            .into_iter()
            .filter(|i| Some(routes[*i].1.closeness()) == most)
            .collect()
    };
    let whole = best(&|p| p.fits(parts));
    // A pattern with no plain word in it (`*`, `/:page`) fits an address without saying it is the one meant, so the end
    // is compared beside it too: `app.get('*')` answers for no page of a router under `/api`.
    let mut found = whole;
    if found.iter().all(|i| routes[*i].1.words() == 0) {
        // Of a pattern with a plain word in it: one with none would be the end of any address.
        found.extend(best(&|p| {
            p.words() > 0 && (1..parts.len()).any(|from| p.fits(&parts[from..]))
        }));
    }
    found
        .into_iter()
        .filter(|i| {
            let pattern = &routes[*i].1;
            status != 404 || pattern.words() > 0 && pattern.words() < pattern.0.len()
        })
        .collect()
}

/// One part of a route's path, between two slashes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    /// These words.
    Word(String),
    /// Anything, and something.
    One,
    /// Anything, or nothing.
    Maybe,
    /// Everything that is left, and at least this many parts.
    Rest(usize),
}

/// A route's path, as any of the frameworks writes one: `/notes/<int:id>`, `/notes/{id}`, `/notes/:id`, `/notes/[id]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pattern(Vec<Part>);

impl Pattern {
    fn of(route: &RouteLine) -> Pattern {
        let path = route.path.replace("(.:format)", "");
        let mut parts: Vec<Part> = path.split('/').filter_map(part).collect();
        if route.method == RESOURCES {
            parts.push(Part::Rest(0));
        }
        Pattern(parts)
    }

    /// How many of its parts are plain words.
    fn words(&self) -> usize {
        let word = |p: &&Part| matches!(p, Part::Word(_));
        self.0.iter().filter(word).count()
    }

    /// How closely it says which addresses it takes: by its plain words, and then by not taking all that is left.
    fn closeness(&self) -> (usize, bool) {
        let takes_all = self.0.iter().any(|p| matches!(p, Part::Rest(_)));
        (self.words(), !takes_all)
    }

    fn fits(&self, address: &[&str]) -> bool {
        fits(&self.0, address)
    }
}

fn fits(pattern: &[Part], address: &[&str]) -> bool {
    let Some((first, rest)) = pattern.split_first() else {
        return address.is_empty();
    };
    match first {
        Part::Word(word) => address
            .split_first()
            .is_some_and(|(a, left)| a.eq_ignore_ascii_case(word) && fits(rest, left)),
        Part::One => !address.is_empty() && fits(rest, &address[1..]),
        Part::Maybe => fits(rest, address) || !address.is_empty() && fits(rest, &address[1..]),
        Part::Rest(least) => (*least..=address.len()).any(|taken| fits(rest, &address[taken..])),
    }
}

/// What stands between two slashes of a route's path; `None` for nothing, and for what only marks the end.
fn part(written: &str) -> Option<Part> {
    // Go's `{$}`, and the `$` and `/?$` that end one of Django's patterns.
    let written = if written == "{$}" { "" } else { written };
    let written = written.strip_suffix('$').unwrap_or(written);
    if written.is_empty() || written == "?" {
        return None;
    }
    let all = written.starts_with('*')
        || written.starts_with("{*")
        || written.starts_with("[...")
        || written.starts_with("<path:")
        || written.ends_with("...}")
        || written.ends_with(":path}")
        || written.contains(".*")
        || written.starts_with(':') && written.ends_with(['*', '+']);
    Some(if written.starts_with("[[...") {
        Part::Rest(0)
    } else if all {
        Part::Rest(1)
    } else if written.starts_with("[[")
        || written.ends_with("?}")
        || written.starts_with(':') && written.ends_with('?')
    {
        Part::Maybe
    } else if written.contains(['{', '<', '[', '(', '\\', '*']) || written.contains(':') {
        Part::One
    } else {
        Part::Word(written.to_owned())
    })
}

#[cfg(test)]
#[path = "unasked_routes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "unasked_routes_credit_tests.rs"]
mod credit_tests;

#[cfg(test)]
#[path = "unasked_routes_public_tests.rs"]
mod public_tests;

#[cfg(test)]
#[path = "unasked_routes_asked_tests.rs"]
mod asked_tests;
