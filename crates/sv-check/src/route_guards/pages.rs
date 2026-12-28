//! The routes of frameworks that name a route by where its file is (backlog 0887; ADR-173): Next.js's `app` and `pages`
//! folders, SvelteKit's `src/routes`, and Remix's `app/routes`. Like the rest of the table, where to look and never
//! evidence.
//!
//! A folder named `pages` says nothing by itself, since many apps keep their components in one, so each is read only
//! beside a `package.json` that names the framework.
//!
//! What is written on a route here is the calls in its own file whose name says they check who is asking
//! (`getServerSession()`, `requireUser(request)`). A check kept elsewhere (Next.js's middleware, SvelteKit's hooks, a
//! layout) is not seen.

use super::wider::names_a_check;
use super::{RouteLine, shown};
use regex::Regex;
use std::sync::LazyLock;
use sv_scan::files::{Entry, Listing};

/// Which of the three a folder's `package.json` names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Uses {
    next: bool,
    sveltekit: bool,
    remix: bool,
}

/// The most checks shown of one file.
const MOST_CHECKS: usize = 3;

pub(super) fn read(listing: &Listing) -> Vec<RouteLine> {
    let mut out = Vec::new();
    let ours = |e: &&Entry| !listing.is_test_code(&e.relative);
    for package in listing.app_files().filter(ours) {
        let Some(folder) = package.relative.strip_suffix("package.json") else {
            continue;
        };
        if !folder.is_empty() && !folder.ends_with('/') {
            continue;
        }
        let Ok(text) = package.read_text() else {
            continue;
        };
        let uses = uses(&text, listing, folder);
        if uses == Uses::default() {
            continue;
        }
        for entry in listing.app_files().filter(ours) {
            let Some(inside) = entry.relative.strip_prefix(folder) else {
                continue;
            };
            let Some(place) = place(uses, inside) else {
                continue;
            };
            // A page is one by where its file is, so it is listed when the file cannot be read, with nothing found on it.
            let source = entry.read_text().unwrap_or_default();
            out.extend(routes_of(&place, &entry.relative, &source));
        }
    }
    out
}

fn uses(package: &str, listing: &Listing, folder: &str) -> Uses {
    let Ok(package) = serde_json::from_str::<serde_json::Value>(package) else {
        return Uses::default();
    };
    let names = |wanted: &dyn Fn(&str) -> bool| {
        ["dependencies", "devDependencies"]
            .iter()
            .filter_map(|block| package.get(block)?.as_object())
            .any(|block| block.keys().any(|k| wanted(k)))
    };
    Uses {
        next: names(&|k| k == "next"),
        sveltekit: names(&|k| k == "@sveltejs/kit"),
        // React Router 7 took over Remix's way of naming files, for an app that asks for it in `app/routes.ts`.
        remix: names(&|k| k.starts_with("@remix-run/"))
            || names(&|k| k == "@react-router/dev")
                && listing.files.iter().any(|e| {
                    ["ts", "js"]
                        .iter()
                        .any(|x| e.relative == format!("{folder}app/routes.{x}"))
                        && e.read_text().is_ok_and(|t| t.contains("flatRoutes"))
                }),
    }
}

/// What kind of file a route's file is, and the route's path.
#[derive(Debug, PartialEq, Eq)]
enum Kind {
    /// A page: asked for with `GET`.
    Page,
    /// Next.js's `route.ts` and SvelteKit's `+server.ts`: one exported function for each method.
    Methods,
    /// Next.js's `pages/api`: one function for every method.
    Any,
    /// SvelteKit's `+page.server.ts`: a `POST` when it exports `actions`.
    Actions,
    /// Remix: a `GET` when it has a page or a `loader`, a `POST` when it has an `action`.
    Remix,
}

fn place(uses: Uses, inside: &str) -> Option<(Kind, String)> {
    if uses.next {
        let inside = inside.strip_prefix("src/").unwrap_or(inside);
        if let Some(found) = next_app(inside).or_else(|| next_pages(inside)) {
            return Some(found);
        }
    }
    if uses.sveltekit
        && let Some(found) = sveltekit(inside)
    {
        return Some(found);
    }
    if uses.remix {
        return remix(inside);
    }
    None
}

/// A file's name without the ending a script has.
fn script_stem(name: &str) -> Option<&str> {
    [".tsx", ".jsx", ".ts", ".js"]
        .iter()
        .find_map(|x| name.strip_suffix(x))
}

/// `app/(shop)/notes/[id]/page.tsx` is `/notes/[id]`: a folder in round brackets groups and a `@slot` places, and neither
/// is in the address; one that starts with `_` is private.
fn next_app(inside: &str) -> Option<(Kind, String)> {
    let rest = inside.strip_prefix("app/")?;
    let (folders, name) = rest.rsplit_once('/').unwrap_or(("", rest));
    let kind = match script_stem(name)? {
        "page" => Kind::Page,
        "route" => Kind::Methods,
        _ => return None,
    };
    let mut path = Vec::new();
    for folder in folders.split('/').filter(|f| !f.is_empty()) {
        // `(.)photo` shows another route's page in place, and has no address of its own.
        if folder.starts_with('_') || folder.starts_with("(.") {
            return None;
        }
        if !(folder.starts_with('(') && folder.ends_with(')') || folder.starts_with('@')) {
            path.push(folder);
        }
    }
    Some((kind, format!("/{}", path.join("/"))))
}

/// `pages/notes/index.tsx` is `/notes`, and `pages/api/notes.ts` is `/api/notes` for every method.
fn next_pages(inside: &str) -> Option<(Kind, String)> {
    let path = script_stem(inside.strip_prefix("pages/")?)?;
    if path.ends_with(".d") || matches!(path, "_app" | "_document" | "_error" | "404" | "500") {
        return None;
    }
    let path = match path.strip_suffix("index") {
        Some(folder) if folder.is_empty() || folder.ends_with('/') => folder.trim_end_matches('/'),
        _ => path,
    };
    let kind = if path == "api" || path.starts_with("api/") {
        Kind::Any
    } else {
        Kind::Page
    };
    Some((kind, format!("/{path}")))
}

/// `src/routes/(app)/notes/[id]/+page.svelte` is `/notes/[id]`.
fn sveltekit(inside: &str) -> Option<(Kind, String)> {
    let rest = inside.strip_prefix("src/routes/")?;
    let (folders, name) = rest.rsplit_once('/').unwrap_or(("", rest));
    // `+page@.svelte` is a page that starts from another layout.
    let kind = if name.starts_with("+page") && name.ends_with(".svelte") {
        Kind::Page
    } else {
        match script_stem(name)? {
            "+server" => Kind::Methods,
            "+page.server" => Kind::Actions,
            _ => return None,
        }
    };
    let path: Vec<&str> = folders
        .split('/')
        .filter(|f| !f.is_empty() && !(f.starts_with('(') && f.ends_with(')')))
        .collect();
    Some((kind, format!("/{}", path.join("/"))))
}

/// `app/routes/_shop.notes.$id.tsx` is `/notes/:id`, as Remix has named files since its second version: a dot is a
/// slash, a part that starts with `_` is not in the address, one that ends with `_` is without it, `$` alone is all that
/// is left, `(lang)` may be left out, and what stands in square brackets is as written.
fn remix(inside: &str) -> Option<(Kind, String)> {
    let rest = inside.strip_prefix("app/routes/")?;
    // A route may have a folder of its own, and then only `route` in it is one.
    let name = match rest.split_once('/') {
        Some((folder, file)) if script_stem(file) == Some("route") => folder,
        Some(_) => return None,
        None => script_stem(rest)?,
    };
    let mut parts = vec![String::new()];
    let mut as_written = false;
    for c in name.chars() {
        match c {
            '[' => as_written = true,
            ']' => as_written = false,
            '.' if !as_written => parts.push(String::new()),
            _ => parts.last_mut()?.push(c),
        }
    }
    let path: Vec<String> = parts
        .iter()
        .filter(|p| !p.starts_with('_') && !p.is_empty())
        .map(|p| {
            let optional = p.strip_prefix('(').and_then(|p| p.strip_suffix(')'));
            let part = optional.unwrap_or(p).trim_end_matches('_');
            let part = match part.strip_prefix('$') {
                Some("") => "*".to_owned(),
                Some(name) => format!(":{name}"),
                None => part.to_owned(),
            };
            match optional {
                // A part of plain words that may be left out is one of any words, to be compared with.
                Some(_) => format!(":{}?", part.trim_start_matches(':')),
                None => part,
            }
        })
        .collect();
    Some((Kind::Remix, format!("/{}", path.join("/"))))
}

/// `export async function GET`, `export const GET =`: the name, on a line that starts with `export`.
static EXPORTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?m)^[ \t]*export\s+(?:async\s+)?(?:function\s*\*?|const|let|var)\s+([A-Za-z_$][\w$]*)",
    )
    .expect("a fixed pattern")
});

/// `export { handler as GET, handler as POST }` and `export const { GET, POST } = handlers`: what is in the brackets.
static EXPORTED_LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*export\s+(?:const\s+|let\s+|var\s+)?\{([^}]*)\}")
        .expect("a fixed pattern")
});

/// `export default`.
static DEFAULT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*export\s+default\b").expect("a fixed pattern"));

/// A call: `getServerSession(`, `auth.protect(`, and not a function being made.
static CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\bfunction\s+)?\b([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\s*\(")
        .expect("a fixed pattern")
});

/// Each name a file exports, with the line it does so on.
fn exports(source: &str) -> Vec<(String, usize)> {
    let line = |at: usize| source[..at].matches('\n').count() + 1;
    let mut out: Vec<(String, usize)> = EXPORTED
        .captures_iter(source)
        .filter_map(|c| c.get(1))
        .map(|m| (m.as_str().to_owned(), line(m.start())))
        .collect();
    for found in EXPORTED_LIST.captures_iter(source) {
        let Some(list) = found.get(1) else { continue };
        for name in list.as_str().split(',') {
            // The name it is known by outside: the last word of `handler as GET`, and of `GET: get` the first.
            let known = name.split(':').next().unwrap_or(name);
            if let Some(name) = known.split_whitespace().last() {
                out.push((name.to_owned(), line(list.start())));
            }
        }
    }
    out
}

/// The calls in a file whose name says they check who is asking, each once.
fn checks(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("/*") {
            continue;
        }
        for call in CALL.captures_iter(line).filter(|c| c.get(1).is_none()) {
            let said = format!("in the file: {}()", shown(&call[2]));
            if names_a_check(&call[2]) && !out.contains(&said) {
                out.push(said);
            }
        }
    }
    out.truncate(MOST_CHECKS);
    out
}

fn routes_of((kind, path): &(Kind, String), file: &str, source: &str) -> Vec<RouteLine> {
    let exports = exports(source);
    let exported = |name: &str| exports.iter().find(|(n, _)| n == name).map(|(_, l)| *l);
    let default = || {
        DEFAULT
            .find(source)
            .map(|m| source[..m.start()].matches('\n').count() + 1)
    };
    let found: Vec<(&str, usize)> = match kind {
        Kind::Page => vec![("GET", default().unwrap_or(1))],
        Kind::Any => vec![("ANY", default().unwrap_or(1))],
        Kind::Methods => ["GET", "POST", "PUT", "PATCH", "DELETE"]
            .iter()
            .filter_map(|m| Some((*m, exported(m)?)))
            .chain(exported("fallback").map(|line| ("ANY", line)))
            .collect(),
        Kind::Actions => exported("actions")
            .map(|line| ("POST", line))
            .into_iter()
            .collect(),
        Kind::Remix => default()
            .or_else(|| exported("loader"))
            .map(|line| ("GET", line))
            .into_iter()
            .chain(exported("action").map(|line| ("POST", line)))
            .collect(),
    };
    let guards = checks(source);
    found
        .into_iter()
        .map(|(method, line)| RouteLine {
            file: file.to_owned(),
            line,
            method: method.to_owned(),
            path: path.clone(),
            guards: guards.clone(),
        })
        .collect()
}
