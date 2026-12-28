//! The routes in the app's code that no request of the run reached (backlog 0887; ADR-173).
//!
//! The checks of who may see what ask for the pages `stackvet.toml` lists, and the AI coding tool writes that list, so a
//! page it left out was never tried and nothing said so. This sets the routes `route_guards` reads beside the requests
//! that were sent to the running app and answered. It makes no finding and credits nothing: a route here may be meant
//! for everybody, and only the owner knows which are.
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
use serde::Serialize;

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
    /// Those, the ones with no check written on them first, and then in file and line order; each with the methods nothing was sent with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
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

/// Sets `routes` beside what was `reached`: `None` when the app was not started.
pub fn compare(routes: &[RouteLine], reached: Option<&[Reached]>) -> UnaskedRoutes {
    let Some(reached) = reached else {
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
    };
    let everywhere = routes
        .iter()
        .filter(|r| r.method == EVERY_ROUTE)
        .map(|r| as_said(r, r.method.clone()))
        .collect();
    let routes: Vec<(&RouteLine, Pattern, Vec<&str>)> = routes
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
        .collect();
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
    let mut out = UnaskedRoutes {
        app_ran: true,
        read: routes.len(),
        everywhere,
        ..UnaskedRoutes::default()
    };
    for ((route, _, methods), asked) in routes.iter().zip(&asked) {
        let left: Vec<&str> = methods
            .iter()
            .zip(asked)
            .filter(|(_, asked)| !**asked)
            .map(|(m, _)| *m)
            .collect();
        if left.is_empty() {
            continue;
        }
        out.routes.push(as_said(route, left.join(", ")));
    }
    out.unasked = out.routes.len();
    out.routes.sort_by_key(|r| !r.guards.is_empty());
    out.routes.truncate(MOST_LISTED);
    out
}

/// What Rails calls the routes `resources :notes` makes: `/notes`, and those under it.
const RESOURCES: &str = "RESOURCES";

/// The routes a request for the address of `parts` reached: those of the pattern that fits it best, compared whole, and
/// by its end when none fits whole.
fn reached_by(
    routes: &[(&RouteLine, Pattern, Vec<&str>)],
    parts: &[&str],
    status: u16,
) -> Vec<usize> {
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
