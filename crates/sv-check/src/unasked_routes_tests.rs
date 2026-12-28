//! Which routes in the code the run reached (backlog 0887; ADR-173).

use super::*;

fn route(method: &str, path: &str) -> RouteLine {
    RouteLine {
        file: "app.py".to_owned(),
        line: 1,
        method: method.to_owned(),
        path: path.to_owned(),
        guards: Vec::new(),
    }
}

fn asked(method: &str, path: &str, status: u16) -> Reached {
    Reached {
        method: method.to_owned(),
        path: path.to_owned(),
        status,
    }
}

/// A run whose questions reached `reached`, and nothing more.
pub(super) fn having(reached: &[Reached]) -> Shown<'_> {
    Shown {
        reached,
        ..Shown::default()
    }
}

/// The routes left, as `METHOD path`, when `requests` were answered.
fn left(routes: &[(&str, &str)], requests: &[(&str, &str, u16)]) -> Vec<String> {
    let routes: Vec<RouteLine> = routes.iter().map(|(m, p)| route(m, p)).collect();
    let requests: Vec<Reached> = requests.iter().map(|(m, p, s)| asked(m, p, *s)).collect();
    let found = compare(&routes, Some(having(&requests)));
    assert!(found.app_ran);
    assert_eq!(found.unasked, found.routes.len());
    let said = |r: &Route| format!("{} {}", r.method, r.path);
    found.routes.iter().map(said).collect()
}

#[test]
fn a_route_is_asked_about_by_a_request_of_its_method_to_its_address() {
    let routes = [("GET", "/notes"), ("POST", "/notes"), ("GET", "/admin")];
    assert_eq!(
        left(&routes, &[("GET", "/notes?page=2", 200)]),
        ["POST /notes", "GET /admin"]
    );
    assert_eq!(
        left(&routes, &[("get", "/notes/", 302), ("POST", "/notes", 403)]),
        ["GET /admin"]
    );
    // One declared with several methods is listed with those left, and one for any with none.
    assert_eq!(
        left(
            &[("GET, POST", "/a"), ("ANY", "/b")],
            &[("GET", "/a", 200), ("GET", "/b", 200)]
        ),
        ["POST /a"]
    );
    // HEAD and OPTIONS are the framework's own to answer.
    assert_eq!(
        left(&[("HEAD, OPTIONS", "/a"), ("GET, HEAD", "/c")], &[]),
        ["GET /c"]
    );
}

#[test]
fn every_way_of_writing_a_part_to_fill_in_fits_what_was_sent() {
    for pattern in [
        "/notes/<id>",
        "/notes/<int:id>",
        "/notes/{id}",
        "/notes/{id:int}",
        "/notes/:id",
        "/notes/[id]",
        "/notes/:id/",
        "/notes/:id(.:format)",
        "notes/<int:pk>/",
        "/notes/(?P<pk>[0-9]+)/$",
        "/notes/{id?}",
        "/notes/:id?",
        "/notes/[[id]]",
        "/notes/*",
        "/notes/{*rest}",
        "/notes/{path...}",
        "/notes/[...rest]",
        "/notes/[[...rest]]",
        "/notes/<path:rest>",
        "/notes/{rest:path}",
    ] {
        assert!(
            left(&[("GET", pattern)], &[("GET", "/notes/7", 200)]).is_empty(),
            "{pattern}"
        );
        // Another page is no request for it, nor is what lies past it.
        assert_eq!(
            left(&[("GET", pattern)], &[("GET", "/other/7", 200)]).len(),
            1,
            "{pattern}"
        );
    }
    // Nothing in the last part reaches only the ones that allow it.
    let reached = |p: &str| left(&[("GET", p)], &[("GET", "/notes", 200)]).is_empty();
    for (pattern, reaches) in [
        ("/notes/:id?", true),
        ("/notes/{id?}", true),
        ("/notes/[[...rest]]", true),
        ("/notes/{$}", true),
        ("/notes/:id", false),
        ("/notes/[...rest]", false),
        ("/notes/*", false),
    ] {
        assert_eq!(reached(pattern), reaches, "{pattern}");
    }
    // One part takes one; the rest takes all.
    let deep = |p: &str| left(&[("GET", p)], &[("GET", "/notes/7/edit", 200)]).is_empty();
    assert!(!deep("/notes/:id") && !deep("/notes") && deep("/notes/*") && deep("/notes/:id/edit"));
    for all in [
        "/notes/{*rest}",
        "/notes/{path...}",
        "/notes/[...rest]",
        "/notes/[[...rest]]",
        "/notes/<path:rest>",
        "/notes/{rest:path}",
        "/notes/(?P<rest>.*)$",
        "/notes/:rest*",
        "/notes/:rest+",
    ] {
        assert!(deep(all), "{all}");
    }
    for one in [
        "/notes/{id}",
        "/notes/<id>",
        "/notes/[id]",
        "/notes/:id?",
        "/notes/{id:int}",
    ] {
        assert!(!deep(one), "{one}");
    }
    assert!(!left(&[("GET", "/")], &[("GET", "/notes", 200)]).is_empty());
    assert!(left(&[("GET", "/")], &[("GET", "/", 200)]).is_empty());
    assert!(left(&[("RESOURCES", "/notes")], &[("GET", "/notes/7", 200)]).is_empty());
}

#[test]
fn a_page_of_its_own_is_not_reached_by_a_request_a_wider_pattern_also_fits() {
    let routes = [
        ("GET", "/notes/<id>"),
        ("GET", "/notes/new"),
        ("GET", "/<page>"),
    ];
    assert_eq!(
        left(&routes, &[("GET", "/notes/new", 200)]),
        ["GET /notes/<id>", "GET /<page>"]
    );
    assert_eq!(
        left(&routes, &[("GET", "/notes/7", 200)]),
        ["GET /notes/new", "GET /<page>"]
    );
    // One part is closer than all that is left.
    assert_eq!(
        left(
            &[("GET", "/a/*"), ("GET", "/a/:id")],
            &[("GET", "/a/1", 200)]
        ),
        ["GET /a/*"]
    );
}

#[test]
fn a_route_under_a_prefix_written_elsewhere_is_known_by_the_end_of_its_address() {
    let notes = [("GET", "/notes"), ("GET", "/notes/:id"), ("GET", "/admin")];
    assert_eq!(
        left(&notes, &[("GET", "/api/v1/notes", 200)]),
        ["GET /notes/:id", "GET /admin"]
    );
    assert_eq!(
        left(&notes, &[("GET", "/api/notes/7", 200)]),
        ["GET /notes", "GET /admin"]
    );
    // An end that is not whole parts is not one.
    assert_eq!(left(&notes, &[("GET", "/api/mynotes", 200)]).len(), 3);
    // Not when a route is written with the whole address, and not for a pattern with no word of its own.
    assert_eq!(
        left(
            &[("GET", "/users/notes"), ("GET", "/notes")],
            &[("GET", "/users/notes", 200)]
        ),
        ["GET /notes"]
    );
    assert_eq!(
        left(&[("GET", "/:id")], &[("GET", "/api/7", 200)]),
        ["GET /:id"]
    );
    // A page for any address there is does not stand in the way.
    assert_eq!(
        left(
            &[("GET", "*"), ("GET", "/notes")],
            &[("GET", "/api/notes", 200)]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn an_answer_that_no_route_gave_reaches_none() {
    let routes = [("GET", "/notes"), ("GET", "/notes/:id"), ("GET", "*")];
    // No such page: `/notes` is served elsewhere, and `*` may be the page that says so.
    assert_eq!(
        left(&routes, &[("GET", "/notes", 404), ("GET", "/x", 404)]).len(),
        3
    );
    // No such note.
    assert_eq!(
        left(&routes, &[("GET", "/notes/7", 404)]),
        ["GET /notes", "GET *"]
    );
    // The app's limiter, and a method the app does not take there.
    assert_eq!(
        left(&routes, &[("GET", "/notes", 429), ("GET", "/notes", 405)]).len(),
        3
    );
    assert_eq!(left(&routes, &[("GET", "/notes", 500)]).len(), 2);
}

#[test]
fn what_is_listed_is_ordered_and_counted_and_checks_on_every_route_are_apart() {
    let mut routes: Vec<RouteLine> = (0..MOST_LISTED + 5)
        .map(|n| route("GET", &format!("/p{n}")))
        .collect();
    routes[0].guards = vec!["@login_required".to_owned()];
    routes.push(route(EVERY_ROUTE, "/admin/*"));
    let found = compare(&routes, Some(having(&[asked("GET", "/p1", 200)])));
    assert_eq!(
        (found.read, found.unasked),
        (MOST_LISTED + 5, MOST_LISTED + 4)
    );
    assert_eq!(found.routes.len(), MOST_LISTED);
    // The one with a check on it is the last to be listed, so it is among those left out.
    assert_eq!(found.routes[0].path, "/p2");
    assert!(found.routes.iter().all(|r| r.guards.is_empty()));
    assert_eq!(found.everywhere.len(), 1);
    assert_eq!(found.everywhere[0].path, "/admin/*");
}

#[test]
fn an_app_that_was_not_started_has_its_routes_counted_and_none_listed() {
    let routes = [
        route("GET", "/a"),
        route("GET", "/b"),
        route(EVERY_ROUTE, "*"),
    ];
    let found = compare(&routes, None);
    assert_eq!(
        found,
        UnaskedRoutes {
            read: 2,
            ..Default::default()
        }
    );
    assert_eq!(
        serde_json::to_value(&found).expect("as data"),
        serde_json::json!({ "app_ran": false, "read": 2, "unasked": 0 })
    );
    // Started and asked nothing is another thing.
    assert_eq!(compare(&routes, Some(having(&[]))).unasked, 2);
}

#[test]
fn the_pages_a_browser_opened_were_asked_for() {
    use crate::browser::Action;
    use serde_json::json;
    let actions = [
        Action::Goto("/notes".to_owned()),
        Action::Eval("1".to_owned()),
        Action::Fill {
            page: "/search".to_owned(),
            text: "x".to_owned(),
        },
        Action::Goto("/gone".to_owned()),
    ];
    let answers = [
        json!({ "status": 200, "path": "/sign-in" }),
        json!({ "value": 1, "status": 200, "path": "/made-up" }),
        json!({ "status": 200, "path": "/search", "after": { "status": 200, "path": "/results" } }),
        json!({ "path": "/gone" }),
    ];
    assert_eq!(
        opened(&actions, &answers),
        [
            asked("GET", "/notes", 200),
            asked("GET", "/sign-in", 200),
            asked("GET", "/search", 200)
        ]
    );
}
