//! The section naming the routes in the code that no request of the run reached (backlog 0887; ADR-173): where to look,
//! never a finding, and counted toward nothing.

use crate::html::escape;
use crate::markdown::{cell, code};
use sv_check::route_guards::NONE_FOUND;
use sv_check::unasked_routes::{Route, UnaskedRoutes};

/// The section's heading, by which `pages::not_examined` picks it.
pub const HEADING: &str = "Routes in the code that nothing asked about";

/// What the list is, and what it rests on.
pub const WHAT_IT_IS: &str = "StackVet asked the running app for the pages stackvet.toml names, and the ones it finds \
     for itself. No request it sent reached the routes below, so nothing in this report says who can use them, and a \
     requirement about who may see what, such as V8.2.1, was credited, if it was, from the pages that were asked \
     for. None of this is a finding, and it counts toward nothing: a route here may be guarded well, or meant for \
     everybody. Look first at any that shows or changes somebody's data. To have one tried, name it in stackvet.toml.";

/// How the list may be wrong.
pub const HOW_READ: &str = "The routes are read from the code, as written beside each, so one in a group that adds \
     something in front of its address is listed by the shorter one. A route the code builds as it runs is not in the \
     list, and a check on who is asking that is written in another file may not be shown.";

/// How many there are, or that the app was not started.
fn how_many(u: &UnaskedRoutes) -> String {
    let routes = if u.read == 1 { "route" } else { "routes" };
    if !u.app_ran {
        return format!(
            "StackVet read {} {routes} in the code. The app was not started for this report, so none of them was asked \
             for anything, and nothing here says who can use them.",
            u.read
        );
    }
    if u.unasked == 0 {
        return format!(
            "StackVet read {} {routes} in the code, and at least one request it sent reached each.",
            u.read
        );
    }
    format!("{} of the {} {routes} read:", u.unasked, u.read)
}

/// The routes past the most listed.
fn more(u: &UnaskedRoutes) -> Option<String> {
    let more = u.unasked - u.routes.len();
    (more > 0).then(|| {
        format!(
            "And {more} more {}, not listed.",
            if more == 1 { "route" } else { "routes" }
        )
    })
}

fn everywhere(u: &UnaskedRoutes) -> Option<&'static str> {
    (!u.everywhere.is_empty()).then_some(
        "These checks are written on many routes at once, and may cover some of the routes above:",
    )
}

pub fn markdown(u: &UnaskedRoutes) -> String {
    let mut out = format!("## {HEADING}\n\n");
    if u.routes.is_empty() {
        out.push_str(&format!("{}\n\n", how_many(u)));
        return out;
    }
    out.push_str(&format!(
        "{WHAT_IT_IS}\n\n{HOW_READ}\n\n{}\n\n",
        how_many(u)
    ));
    let guards = |r: &Route| {
        let each: Vec<String> = r.guards.iter().map(|g| code(g)).collect();
        if each.is_empty() {
            NONE_FOUND.to_owned()
        } else {
            each.join(", ")
        }
    };
    let row = |r: &Route| {
        format!(
            "| {} | {} | {} | {} |\n",
            cell(&code(&format!("{} {}", r.method, r.path))),
            cell(&guards(r)),
            cell(&code(&r.file)),
            r.line
        )
    };
    let head = "| route | who may use it, as the code says | file | line |\n|---|---|---|---:|\n";
    out.push_str(head);
    out.extend(u.routes.iter().map(row));
    out.push('\n');
    if let Some(more) = more(u) {
        out.push_str(&format!("{more}\n\n"));
    }
    if let Some(says) = everywhere(u) {
        out.push_str(&format!("{says}\n\n{head}"));
        out.extend(u.everywhere.iter().map(row));
        out.push('\n');
    }
    out
}

pub fn html(u: &UnaskedRoutes) -> String {
    let mut b = format!("<h2>{HEADING}</h2>\n");
    if u.routes.is_empty() {
        b.push_str(&format!("<p>{}</p>\n", escape(&how_many(u))));
        return b;
    }
    for says in [WHAT_IT_IS, HOW_READ, &how_many(u)] {
        b.push_str(&format!("<p>{}</p>\n", escape(says)));
    }
    let table = |routes: &[Route]| {
        let mut b = String::from(
            "<table>\n<tr><th>route</th><th>who may use it, as the code says</th><th>file</th><th class=\"n\">line</th></tr>\n",
        );
        for r in routes {
            let guards: Vec<String> = r
                .guards
                .iter()
                .map(|g| format!("<code>{}</code>", escape(g)))
                .collect();
            b.push_str(&format!(
                "<tr><td><code>{} {}</code></td><td>{}</td><td><code>{}</code></td><td class=\"n\">{}</td></tr>\n",
                escape(&r.method),
                escape(&r.path),
                if guards.is_empty() {
                    format!("<em>{NONE_FOUND}</em>")
                } else {
                    guards.join(", ")
                },
                escape(&r.file),
                r.line
            ));
        }
        b.push_str("</table>\n");
        b
    };
    b.push_str(&table(&u.routes));
    if let Some(more) = more(u) {
        b.push_str(&format!("<p>{more}</p>\n"));
    }
    if let Some(says) = everywhere(u) {
        b.push_str(&format!("<p>{says}</p>\n{}", table(&u.everywhere)));
    }
    b
}

#[cfg(test)]
#[path = "unasked_routes_tests.rs"]
mod tests;
