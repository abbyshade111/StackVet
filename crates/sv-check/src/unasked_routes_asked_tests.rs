//! Asking for the routes nothing else reached, and what is said of the answers (backlog 0887; ADR-173).

use super::*;
use crate::probes::{ProbeRequest, ProbeResponse};

fn route(method: &str, path: &str, guards: &[&str]) -> RouteLine {
    RouteLine {
        file: "app.py".to_owned(),
        line: 1,
        method: method.to_owned(),
        path: path.to_owned(),
        guards: guards.iter().map(|g| (*g).to_owned()).collect(),
    }
}

/// An app that gives `answers` by address, and nothing for one not among them. Each request it gets is kept.
#[derive(Default)]
struct App {
    answers: Vec<(&'static str, u16, &'static str, &'static str)>,
    asked: Vec<ProbeRequest>,
    calls: usize,
}

impl crate::signed_in::Http for App {
    fn send(&mut self, _: &ProbeRequest) -> Option<ProbeResponse> {
        panic!("the routes are asked for in one go");
    }
    fn send_in_turn(&mut self, requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        self.calls += 1;
        self.asked.extend(requests.iter().cloned());
        let answer = |r: &ProbeRequest| {
            let (_, status, location, body) = self.answers.iter().find(|a| a.0 == r.path)?;
            Some(ProbeResponse {
                id: r.id.clone(),
                status: *status,
                headers: vec![("location".to_owned(), (*location).to_owned())],
                body: (*body).to_owned(),
            })
        };
        Some(requests.iter().map(answer).collect())
    }
}

#[test]
fn only_what_a_plain_get_can_reach_and_nothing_else_did_is_asked_for_once_and_as_nobody() {
    let routes = [
        route("GET", "/export", &[]),
        route("GET", "/export", &["@again"]),
        route("GET, POST", "reports/", &[]),
        route("ANY", "/api/all", &[]),
        route("GET", "/done$", &[]),
        route("GET", "/", &[]),
        route("GET", "/asked", &[]),
        route("POST", "/delete", &[]),
        route("GET", "/notes/<id>", &[]),
        route("GET", "/feed/:page?", &[]),
        route("GET", "*", &[]),
        route("GET", "/od d", &[]),
        route("RESOURCES", "/things", &[]),
        route(EVERY_ROUTE, "/admin", &["requireAdmin"]),
    ];
    let reached = [Reached {
        method: "GET".to_owned(),
        path: "/asked".to_owned(),
        status: 200,
    }];
    let mut app = App::default();
    let answered = ask(&mut app, &routes, &reached, &[]);
    let asked: Vec<&str> = app.asked.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(asked, ["/export", "/reports/", "/api/all", "/done", "/"]);
    assert_eq!(answered.len(), 5, "one that gets no answer is kept as that");
    assert!(answered.iter().all(|a| a.answer == Answer::default()));
    for request in &app.asked {
        assert_eq!(request.method, "GET");
        assert!(
            request.headers.is_empty() && request.body.is_none(),
            "{request:?}"
        );
        assert!(request.id.starts_with("unasked-route:"), "{request:?}");
    }
    // Nothing to ask for sends nothing.
    let mut app = App::default();
    assert!(ask(&mut app, &routes[6..], &reached, &[]).is_empty());
    assert_eq!(app.calls, 0);
}

#[test]
fn what_is_past_the_limit_is_counted_and_not_asked_for() {
    let routes: Vec<RouteLine> = (0..MOST_ASKED + 2)
        .map(|n| route("GET", &format!("/p{n}"), &[]))
        .collect();
    let mut app = App::default();
    let answered = ask(&mut app, &routes, &[], &[]);
    assert_eq!(app.asked.len(), MOST_ASKED);
    let found = compare(
        &routes,
        Some(Shown {
            answered: &answered,
            ..Shown::default()
        }),
    );
    assert_eq!((found.unasked, found.past_the_limit), (MOST_ASKED + 2, 2));
    let json = serde_json::to_value(&found).expect("as data");
    assert_eq!(json["past_the_limit"], 2);
    assert!(found.routes[0].answered.is_some());
    assert!(found.routes[MOST_ASKED].answered.is_none());
}

#[test]
fn a_page_given_to_nobody_though_the_code_writes_a_check_on_it_comes_first() {
    let guard: &[&str] = &["@login_required"];
    let routes = [
        route("GET", "/open", &[]),
        route("GET", "/refused", guard),
        route("GET", "/sent-on", guard),
        route("GET", "/sign-in-page", guard),
        route("GET", "/broken", guard),
        route("GET", "/leaky", guard),
        route("GET", "/notes/<id>", guard),
    ];
    let mut app = App {
        answers: vec![
            ("/open", 200, "", "hello"),
            ("/refused", 401, "", "no"),
            ("/sent-on", 302, "/login?next=/sent-on&t=1#x", ""),
            (
                "/sign-in-page",
                200,
                "",
                "<form><INPUT name=p type = 'password'></form>",
            ),
            (
                "/leaky",
                200,
                "/not-a-redirect",
                "everybody's notes, <input type=text>",
            ),
        ],
        ..App::default()
    };
    let answered = ask(&mut app, &routes, &[], &[]);
    let found = compare(
        &routes,
        Some(Shown {
            answered: &answered,
            ..Shown::default()
        }),
    );
    let first: Vec<&str> = found
        .routes
        .iter()
        .filter(|r| r.look_first)
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(first, ["/leaky"]);
    let order: Vec<&str> = found.routes.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(
        order,
        [
            "/leaky",
            "/open",
            "/refused",
            "/sent-on",
            "/sign-in-page",
            "/broken",
            "/notes/<id>"
        ]
    );
    let answer = |path: &str| {
        let of = found
            .routes
            .iter()
            .find(|r| r.path == path)
            .expect("listed");
        of.answered.clone()
    };
    let said = |status, sent_to: Option<&str>, password_box| {
        Some(Answer {
            status,
            sent_to: sent_to.map(str::to_owned),
            password_box,
        })
    };
    assert_eq!(answer("/open"), said(Some(200), None, false));
    assert_eq!(answer("/sent-on"), said(Some(302), Some("/login"), false));
    assert_eq!(answer("/sign-in-page"), said(Some(200), None, true));
    assert_eq!(answer("/leaky"), said(Some(200), None, false));
    assert_eq!(answer("/broken"), said(None, None, false));
    assert_eq!(answer("/notes/<id>"), None);
    assert_eq!(
        found.past_the_limit, 0,
        "one with a part to fill in is not past the limit"
    );
}

#[test]
fn a_key_in_an_address_is_sent_whole_and_written_down_cut_short() {
    // Built from pieces, so that no scanner takes this file to hold a key.
    let key = format!("sk_{}_{}", "live", "4eC39HqLyjWDarjtT1zdp7dc");
    let path = format!("/hook/{key}");
    let to: &'static str = Box::leak(format!("/to/{key}").into_boxed_str());
    let at: &'static str = Box::leak(path.clone().into_boxed_str());
    let routes = [route("GET", &path, &[])];
    let mut app = App {
        answers: vec![(at, 302, to, "")],
        ..App::default()
    };
    let answered = ask(&mut app, &routes, &[], &[]);
    assert_eq!(app.asked[0].path, path);
    let found = compare(
        &routes,
        Some(Shown {
            answered: &answered,
            ..Shown::default()
        }),
    );
    let json = serde_json::to_string(&found).expect("as data");
    assert!(json.contains("\"sent_to\":\"/to/[redacted: sk_l"), "{json}");
    assert!(!json.contains(&key[..12]), "{json}");
}

#[test]
fn the_pages_listed_as_meant_for_everybody_are_asked_for_first_and_once() {
    let routes = [
        route("GET", "/export", &[]),
        route("GET", "/prices", &[]),
        route("GET", "/blog/<slug>", &[]),
        // The code writes this address with a slash at its end, and the page is listed without.
        route("GET", "/about/", &[]),
    ];
    let listed: Vec<String> = ["/blog/hello", "/prices", "/prices", "/about"]
        .map(str::to_owned)
        .to_vec();
    let mut app = App::default();
    let answered = ask(&mut app, &routes, &[], &listed);
    let asked: Vec<&str> = app.asked.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(asked, ["/blog/hello", "/prices", "/about", "/export"]);
    assert_eq!(answered.len(), 4);
    // `sv run` hands over no routes, and the pages are still asked for, so it and `sv report` say the same.
    let mut app = App::default();
    ask(&mut app, &[], &[], &listed);
    assert_eq!(app.asked.len(), 3);
    // However many are listed, only so many are asked for, and the others' own share is left to them.
    let many: Vec<String> = (0..MOST_LISTED + 5).map(|n| format!("/p{n}")).collect();
    let mut app = App::default();
    ask(&mut app, &routes[..1], &[], &many);
    assert_eq!(app.asked.len(), MOST_LISTED + 1);
}
