//! A page meant for everybody takes its route off those nothing asked about, only when the app's owner confirmed it and
//! somebody not signed in was shown it (backlog 1003; ADR-176).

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

fn answered(address: &str, status: Option<u16>, password_box: bool) -> Answered {
    Answered {
        address: address.to_owned(),
        answer: Answer {
            status,
            sent_to: None,
            password_box,
        },
    }
}

/// The routes left and those taken off, as `METHOD path`, and whether V8.2.1's credit is then in part.
fn left(
    routes: &[(&str, &str)],
    listed: &[&str],
    confirmed: &[&str],
    answered: &[Answered],
) -> (Vec<String>, Vec<String>, bool) {
    let routes: Vec<RouteLine> = routes.iter().map(|(m, p)| route(m, p)).collect();
    let owned = |pages: &[&str]| pages.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
    let (listed, confirmed) = (owned(listed), owned(confirmed));
    let shown = Shown {
        reached: &[],
        answered,
        listed: &listed,
        confirmed: &confirmed,
    };
    let found = compare(&routes, Some(shown));
    assert_eq!(found.unasked, found.routes.len());
    let mut verified = vec![Verified::new(
        "probe.private-page-anonymous",
        &[FUNCTION_ACCESS],
        "2 pages".to_owned(),
    )];
    let why = credit_in_part(&routes, shown, &mut verified);
    assert_eq!(why.is_some(), verified[0].in_part);
    assert_eq!(
        found.unasked > 0,
        verified[0].in_part,
        "the report and the credit agree"
    );
    assert_eq!(
        !found.everybody.is_empty(),
        verified[0]
            .scope
            .contains("on the owner's word through `sv review`"),
        "{}",
        verified[0].scope
    );
    let said = |routes: &[Route]| {
        routes
            .iter()
            .map(|r| format!("{} {}", r.method, r.path))
            .collect()
    };
    (
        said(&found.routes),
        said(&found.everybody),
        verified[0].in_part,
    )
}

const NONE: &[String] = &[];

#[test]
fn confirmed_and_shown_to_a_stranger_it_is_not_one_left_and_the_credit_is_whole() {
    let shown = [answered("/prices", Some(200), false)];
    assert_eq!(
        left(&[("GET", "/prices")], &["/prices"], &["/prices"], &shown),
        (NONE.to_vec(), vec!["GET /prices".to_owned()], false)
    );
    // A route written with no method, and one whose address has a part to fill in, by the page that serves it.
    let shown = [answered("/blog/hello", Some(200), false)];
    for written in [
        ("ANY", "/blog/<slug>"),
        ("GET", "/blog/:slug"),
        ("GET", "/blog/[slug]"),
    ] {
        let (left, _, in_part) = left(&[written], &["/blog/hello"], &["/blog/hello"], &shown);
        assert!(left.is_empty() && !in_part, "{written:?}: {left:?}");
    }
}

/// Each of these looks like a page meant for everybody, and is not known to be one.
#[test]
fn neither_the_list_nor_the_answer_nor_the_owners_word_is_enough_alone() {
    let prices = [("GET", "/prices")];
    let open = [answered("/prices", Some(200), false)];
    // Not listed, and listed by the AI coding tool with nobody's word on it: a private page left open answers so too.
    assert!(left(&prices, &[], &[], &open).2);
    assert!(left(&prices, &["/prices"], &[], &open).2);
    // Confirmed for another page.
    assert!(left(&prices, &["/prices", "/about"], &["/about"], &open).2);
    // Confirmed, and not shown to a stranger in this run: refused, sent on, a sign-in page, an error, and no answer.
    for (status, password_box) in [
        (Some(403), false),
        (Some(302), false),
        (Some(200), true),
        (Some(404), false),
        (Some(429), false),
        (Some(500), false),
        (None, false),
    ] {
        let answer = [answered("/prices", status, password_box)];
        let (still, _, in_part) = left(&prices, &["/prices"], &["/prices"], &answer);
        assert!(in_part, "{status:?} {password_box}");
        assert_eq!(still, ["GET /prices"]);
    }
    assert!(left(&prices, &["/prices"], &["/prices"], &[]).2);
}

#[test]
fn a_page_takes_off_reading_its_own_route_and_nothing_more() {
    let (page, shown) = (["/prices"], [answered("/prices", Some(200), false)]);
    // What changes something is still left, on the same route and on one beside it.
    assert_eq!(
        left(&[("GET, POST", "/prices")], &page, &page, &shown),
        (
            vec!["POST /prices".to_owned()],
            vec!["GET /prices".to_owned()],
            true
        )
    );
    assert_eq!(
        left(
            &[("GET", "/prices"), ("DELETE", "/prices")],
            &page,
            &page,
            &shown
        )
        .0,
        ["DELETE /prices"]
    );
    // The route that fits it best, not another that would take it too.
    assert_eq!(
        left(
            &[("GET", "/prices"), ("GET", "/<name>")],
            &page,
            &page,
            &shown
        )
        .0,
        ["GET /<name>"]
    );
    // One page says nothing of a route that takes any address there is, nor of all that `resources` makes.
    for all in [
        ("GET", "*"),
        ("GET", "/<path:rest>"),
        ("GET", "/[...rest]"),
        ("RESOURCES", "/prices"),
    ] {
        assert!(left(&[all], &page, &page, &shown).2, "{all:?}");
    }
}

#[test]
fn a_route_left_says_which_page_was_listed_for_it_and_whether_it_was_confirmed() {
    let routes = [
        route("GET", "/prices"),
        route("POST", "/order"),
        route("GET", "/about"),
        route("GET", "/team"),
    ];
    let listed = ["/prices", "/about", "/team"].map(str::to_owned);
    let shown = Shown {
        answered: &[
            answered("/prices", Some(200), false),
            answered("/about", Some(403), false),
        ],
        listed: &listed,
        confirmed: &listed[1..2],
        ..Shown::default()
    };
    let found = compare(&routes, Some(shown));
    let said: Vec<_> = found
        .routes
        .iter()
        .map(|r| {
            let public = r.public.as_ref().map(|p| (p.page.as_str(), p.confirmed));
            (
                r.path.as_str(),
                public,
                r.answered.as_ref().and_then(|a| a.status),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("/prices", Some(("/prices", false)), Some(200)),
            ("/order", None, None),
            ("/about", Some(("/about", true)), Some(403)),
            ("/team", Some(("/team", false)), None),
        ]
    );
    let mut verified = vec![Verified::new(
        "probe.private-page-anonymous",
        &[FUNCTION_ACCESS],
        String::new(),
    )];
    let (_, why) = credit_in_part(&routes, shown, &mut verified).expect("said");
    assert!(
        why.contains("2 of them are listed in stackvet.toml under `public`"),
        "{why}"
    );
    assert!(why.contains("run `sv review`"), "{why}");
}

#[test]
fn a_person_is_shown_the_route_a_page_stands_for() {
    let routes = [route("GET", "/blog/<slug>"), route("GET", "/<path:rest>")];
    let served = |page: &str| {
        serving(&routes, page)
            .iter()
            .map(|r| r.path.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(served("/blog/hello"), ["/blog/<slug>"]);
    assert!(served("/prices").is_empty());
}
