//! The section naming the routes in the code that no request of the run reached (backlog 0887; ADR-173): where to look,
//! never a finding. While it lists any, V8.2.1 is checked in part at most (`sv_check::unasked_routes::credit_in_part`).

use crate::dashboard::prose;
use crate::html::escape;
use crate::markdown::{cell, code};
use crate::written::{Section, Written};
use sv_check::route_guards::NONE_FOUND;
use sv_check::unasked_routes::{Answer, MOST_ASKED, Route, UnaskedRoutes};

/// The section's heading, by which `pages::not_examined` picks it.
pub const HEADING: &str = "Routes in the code that nothing asked about";

/// What the list is, and what it rests on.
pub const WHAT_IT_IS: &str = "StackVet asked the running app for the pages stackvet.toml names, and the ones it finds \
     for itself. None of its questions reached the routes below. V8.2.1 asks that each part of the app is open only to \
     those with permission, so while a route is listed here it is checked in part at most. None of this is a finding: \
     a route here may be guarded well, or meant for everybody. Look first at any that shows or changes somebody's data.";

/// How to have one asked about, true only of what stackvet.toml has a place for.
pub const TO_HAVE_ONE_ASKED: &str = "To have a page asked about, name it in stackvet.toml under `[stack.run.users]`: \
     under `private` when any signed-in user may see it, `admin` when only an admin may, or `public` when it is meant for \
     everybody. A page under `public` leaves this list once the app's owner confirms it in `sv review` and a run shows it \
     to somebody not signed in.";

/// Whose word the pages meant for everybody rest on, and what was seen of them.
pub const FOR_EVERYBODY: &str = "These are meant for everybody, on the word of the app's owner, who confirmed them in \
     `sv review`, and in this run each was shown to somebody not signed in. What they show was not judged:";

/// What was then asked, and of which.
pub const THEN_ASKED: &str = "After everything else, StackVet asked once for each that a plain request can reach, as \
     somebody not signed in, and the table says what it answered. A route whose address has a part to fill in, such as a \
     note's number, or that takes only requests that change something, was not asked for. One marked \"look at this \
     first\" has a check written on it in the code, and gave somebody not signed in a page all the same.";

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
            "StackVet read {} {routes} in the code, and at least one request it sent reached each{}.",
            u.read,
            if u.everybody.is_empty() {
                ""
            } else {
                ", or it is a page meant for everybody"
            }
        );
    }
    format!("{} of the {} {routes} read:", u.unasked, u.read)
}

/// The routes past the most listed, and those past the most asked for.
fn more(u: &UnaskedRoutes) -> Option<String> {
    let routes = |n: usize| if n == 1 { "route" } else { "routes" };
    let more = u.unasked - u.routes.len();
    let mut out = Vec::new();
    if more > 0 {
        out.push(format!("And {more} more {}, not listed.", routes(more)));
    }
    if u.past_the_limit > 0 {
        out.push(format!(
            "{} {} a plain request can reach {} not asked for: StackVet asks for {MOST_ASKED} at most.",
            u.past_the_limit,
            routes(u.past_the_limit),
            if u.past_the_limit == 1 { "was" } else { "were" }
        ));
    }
    (!out.is_empty()).then(|| out.join(" "))
}

/// What the page listed as public that `route` serves comes to, before what it answered.
fn listed_as(route: &Route, quote: &dyn Fn(&str) -> String) -> String {
    match &route.public {
        None => String::new(),
        Some(p) if p.confirmed => format!("{}, confirmed as meant for everybody: ", quote(&p.page)),
        Some(p) => format!(
            "{}, listed as meant for everybody, and not confirmed by the owner: ",
            quote(&p.page)
        ),
    }
}

/// What somebody not signed in was answered, in words; the address sent on to is the app's text, through `quote`.
fn answered(route: &Route, quote: &dyn Fn(&str) -> String) -> String {
    format!("{}{}", listed_as(route, quote), answer(route, quote))
}

fn answer(route: &Route, quote: &dyn Fn(&str) -> String) -> String {
    let Some(Answer {
        status,
        sent_to,
        password_box,
    }) = &route.answered
    else {
        return "not asked".to_owned();
    };
    let Some(status) = status else {
        return "no answer".to_owned();
    };
    let what = match status {
        200..300 if *password_box => "a page with a password box".to_owned(),
        200..300 if route.look_first => "look at this first: a page".to_owned(),
        200..300 => "a page".to_owned(),
        300..=399 => sent_to.as_ref().map_or_else(
            || "sent on elsewhere".to_owned(),
            |to| format!("sent on to {}", quote(to)),
        ),
        401 | 403 => "refused".to_owned(),
        404 => "no such page, so it may be served under a longer address".to_owned(),
        405 => "takes no such request".to_owned(),
        429 => "stopped by the app's own limit on requests".to_owned(),
        500.. => "an error of the app's own".to_owned(),
        _ => "not a page".to_owned(),
    };
    format!("{what} ({status})")
}

fn everywhere(u: &UnaskedRoutes) -> Option<&'static str> {
    (!u.everywhere.is_empty()).then_some(
        "These checks are written on many routes at once, and may cover some of the routes above:",
    )
}

pub(crate) fn markdown(out: &mut Written, u: &UnaskedRoutes) {
    out.begin(Section::UnaskedRoutes, HEADING);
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
            "| {} | {} | {} | {} |",
            cell(&code(&format!("{} {}", r.method, r.path))),
            cell(&guards(r)),
            cell(&code(&r.file)),
            r.line
        )
    };
    let head = "| route | who may use it, as the code says | file | line |";
    let with_answers = |routes: &[Route]| {
        let mut table =
            format!("{head} what it answered somebody not signed in |\n|---|---|---|---:|---|\n");
        for r in routes {
            table.push_str(&format!("{} {} |\n", row(r), cell(&answered(r, &code))));
        }
        table + "\n"
    };
    let everybody = if u.everybody.is_empty() {
        String::new()
    } else {
        format!("{FOR_EVERYBODY}\n\n{}", with_answers(&u.everybody))
    };
    if u.routes.is_empty() {
        out.push_str(&format!("{}\n\n{everybody}", how_many(u)));
        return;
    }
    out.push_str(&format!(
        "{WHAT_IT_IS}\n\n{TO_HAVE_ONE_ASKED}\n\n{THEN_ASKED}\n\n{HOW_READ}\n\n{}\n\n",
        how_many(u)
    ));
    out.push_str(&with_answers(&u.routes));
    if let Some(more) = more(u) {
        out.push_str(&format!("{more}\n\n"));
    }
    if let Some(says) = everywhere(u) {
        out.push_str(&format!("{says}\n\n{head}\n|---|---|---|---:|\n"));
        for r in &u.everywhere {
            out.push_str(&format!("{}\n", row(r)));
        }
        out.push('\n');
    }
    out.push_str(&everybody);
}

pub fn html(u: &UnaskedRoutes) -> String {
    let mut b = format!("<h2>{HEADING}</h2>\n");
    let table = |routes: &[Route], with_answers: bool| {
        let mut b = format!(
            "<table>\n<tr><th>route</th><th>who may use it, as the code says</th><th>file</th><th class=\"n\">line</th>{}</tr>\n",
            if with_answers {
                "<th>what it answered somebody not signed in</th>"
            } else {
                ""
            }
        );
        for r in routes {
            let guards: Vec<String> = r
                .guards
                .iter()
                .map(|g| format!("<code>{}</code>", escape(g)))
                .collect();
            b.push_str(&format!(
                "<tr><td><code>{} {}</code></td><td>{}</td><td><code>{}</code></td><td class=\"n\">{}</td>{}</tr>\n",
                escape(&r.method),
                escape(&r.path),
                if guards.is_empty() {
                    format!("<em>{NONE_FOUND}</em>")
                } else {
                    guards.join(", ")
                },
                escape(&r.file),
                r.line,
                if with_answers {
                    let quote = |to: &str| format!("<code>{}</code>", escape(to));
                    format!("<td>{}</td>", answered(r, &quote))
                } else {
                    String::new()
                }
            ));
        }
        b.push_str("</table>\n");
        b
    };
    let everybody = if u.everybody.is_empty() {
        String::new()
    } else {
        format!(
            "<p>{}</p>\n{}",
            prose(FOR_EVERYBODY),
            table(&u.everybody, true)
        )
    };
    if u.routes.is_empty() {
        b.push_str(&format!("<p>{}</p>\n{everybody}", escape(&how_many(u))));
        return b;
    }
    for says in [
        WHAT_IT_IS,
        TO_HAVE_ONE_ASKED,
        THEN_ASKED,
        HOW_READ,
        &how_many(u),
    ] {
        b.push_str(&format!("<p>{}</p>\n", prose(says)));
    }
    b.push_str(&table(&u.routes, true));
    if let Some(more) = more(u) {
        b.push_str(&format!("<p>{more}</p>\n"));
    }
    if let Some(says) = everywhere(u) {
        b.push_str(&format!("<p>{says}</p>\n{}", table(&u.everywhere, false)));
    }
    b + &everybody
}

#[cfg(test)]
#[path = "unasked_routes_tests.rs"]
mod tests;
