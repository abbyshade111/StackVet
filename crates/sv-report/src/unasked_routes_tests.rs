use super::*;

fn route(path: &str, guards: &[&str]) -> Route {
    Route {
        method: "GET".to_owned(),
        path: path.to_owned(),
        file: "app.py".to_owned(),
        line: 7,
        guards: guards.iter().map(|g| (*g).to_owned()).collect(),
        answered: None,
        look_first: false,
        public: None,
    }
}

/// The section as it reads in the Markdown report.
fn markdown(u: &UnaskedRoutes) -> String {
    let mut out = Written::default();
    super::markdown(&mut out, u);
    out.text()
}

#[test]
fn each_route_is_a_line_and_the_apps_own_text_is_only_text() {
    let u = UnaskedRoutes {
        app_ran: true,
        read: 9,
        unasked: 3,
        past_the_limit: 0,
        routes: vec![route("/a|b", &[]), route("/<id>", &["@needs(\"<b>\")"])],
        everybody: Vec::new(),
        everywhere: vec![route("/admin/*", &["requireAdmin"])],
    };
    let m = markdown(&u);
    assert!(
        m.starts_with("## Routes in the code that nothing asked about\n\n"),
        "{m}"
    );
    assert!(m.contains("3 of the 9 routes read:"), "{m}");
    assert!(
        m.contains(&format!("| `GET /a\\|b` | {NONE_FOUND} | `app.py` | 7 |")),
        "{m}"
    );
    assert!(
        m.contains("| `GET /<id>` | `@needs(\"<b>\")` | `app.py` | 7 |"),
        "{m}"
    );
    assert!(m.contains("And 1 more route, not listed."), "{m}");
    let (_, wide) = m
        .split_once("written on many routes at once")
        .expect("said");
    assert!(wide.contains("requireAdmin"), "{m}");
    let h = html(&u);
    assert!(h.contains("<td><code>GET /&lt;id&gt;</code></td><td><code>@needs(&quot;&lt;b&gt;&quot;)</code></td>"), "{h}");
    assert!(
        h.contains(&format!("<td><em>{NONE_FOUND}</em></td>")),
        "{h}"
    );
    assert!(
        h.contains("And 1 more route, not listed.") && h.contains("requireAdmin"),
        "{h}"
    );
    // What it is, and what it is not, in both.
    for says in [
        "None of this is a finding",
        "checked in part at most",
        "when it is meant for everybody",
    ] {
        assert!(m.contains(says) && h.contains(says), "{says}");
    }
    // The setting names are code in both, never backticks on the page.
    assert!(m.contains("under `[stack.run.users]`"), "{m}");
    assert!(
        h.contains("under <code>[stack.run.users]</code>") && !h.contains('`'),
        "{h}"
    );
}

#[test]
fn what_each_route_answered_is_said_in_words_and_only_the_one_to_look_at_first_says_so() {
    let answer = |status: Option<u16>, sent_to: Option<&str>, password_box| {
        Some(Answer {
            status,
            sent_to: sent_to.map(str::to_owned),
            password_box,
        })
    };
    let said = |answered, look_first| {
        let route = Route {
            answered,
            look_first,
            ..route("/a", &[])
        };
        super::answered(&route, &|to| format!("<{to}>"))
    };
    for (given, first, words) in [
        (None, false, "not asked"),
        (answer(None, None, false), false, "no answer"),
        (answer(Some(200), None, false), false, "a page (200)"),
        (
            answer(Some(200), None, false),
            true,
            "look at this first: a page (200)",
        ),
        (
            answer(Some(200), None, true),
            false,
            "a page with a password box (200)",
        ),
        (
            answer(Some(302), Some("/login"), false),
            false,
            "sent on to </login> (302)",
        ),
        (
            answer(Some(302), None, false),
            false,
            "sent on elsewhere (302)",
        ),
        (answer(Some(401), None, false), false, "refused (401)"),
        (answer(Some(403), None, false), false, "refused (403)"),
        (
            answer(Some(404), None, false),
            false,
            "no such page, so it may be served under a longer address (404)",
        ),
        (
            answer(Some(405), None, false),
            false,
            "takes no such request (405)",
        ),
        (
            answer(Some(429), None, false),
            false,
            "stopped by the app's own limit on requests (429)",
        ),
        (
            answer(Some(500), None, false),
            false,
            "an error of the app's own (500)",
        ),
        (answer(Some(400), None, false), false, "not a page (400)"),
    ] {
        assert_eq!(said(given, first), words);
    }
    // Beside each route in both, with what was sent on to as only text, and the limit said.
    let u = UnaskedRoutes {
        app_ran: true,
        read: 5,
        unasked: 1,
        past_the_limit: 2,
        routes: vec![Route {
            answered: answer(Some(302), Some("/<b>|x"), false),
            ..route("/a", &[])
        }],
        ..Default::default()
    };
    let (m, h) = (markdown(&u), html(&u));
    assert!(m.contains("| 7 | sent on to `/<b>\\|x` (302) |"), "{m}");
    assert!(
        h.contains("<td>sent on to <code>/&lt;b&gt;|x</code> (302)</td>"),
        "{h}"
    );
    for text in [m, h] {
        assert!(
            text.contains(
                "2 routes a plain request can reach were not asked for: StackVet asks for 30"
            ),
            "{text}"
        );
        assert!(text.contains("After everything else"), "{text}");
    }
}

#[test]
fn nothing_left_and_nothing_started_are_said_apart() {
    let started = UnaskedRoutes {
        app_ran: true,
        read: 2,
        ..Default::default()
    };
    let not = UnaskedRoutes {
        read: 1,
        ..Default::default()
    };
    for text in [markdown(&started), html(&started)] {
        assert!(
            text.contains("read 2 routes in the code, and at least one request"),
            "{text}"
        );
        assert!(
            !text.contains("not started") && !text.contains("<table>"),
            "{text}"
        );
    }
    for text in [markdown(&not), html(&not)] {
        assert!(
            text.contains("read 1 route in the code. The app was not started"),
            "{text}"
        );
        assert!(!text.contains("reached each"), "{text}");
    }
}

#[test]
fn a_page_meant_for_everybody_is_said_to_be_so_on_the_owners_word_and_one_nobody_confirmed_is_not()
{
    let page = |path: &str, confirmed: bool| Route {
        answered: Some(Answer {
            status: Some(200),
            ..Answer::default()
        }),
        public: Some(sv_check::unasked_routes::PublicPage {
            page: path.to_owned(),
            confirmed,
        }),
        ..route(path, &[])
    };
    let mut u = UnaskedRoutes {
        app_ran: true,
        read: 3,
        unasked: 1,
        routes: vec![page("/about", false)],
        everybody: vec![page("/prices", true)],
        ..UnaskedRoutes::default()
    };
    for text in [markdown(&u), html(&u)] {
        let (left, everybody) = text
            .split_once("These are meant for everybody, on the word of the app")
            .expect("both parts");
        assert!(
            left.contains("/about") && !left.contains("GET /prices"),
            "{left}"
        );
        assert!(
            left.contains(
                "listed as meant for everybody, and not confirmed by the owner: a page (200)"
            ),
            "{left}"
        );
        assert!(
            everybody.contains("GET /prices") && !everybody.contains("/about"),
            "{everybody}"
        );
        assert!(
            everybody.contains("What they show was not judged"),
            "{everybody}"
        );
    }
    // With nothing left, the count says why, and they are still named.
    u.routes.clear();
    u.unasked = 0;
    for text in [markdown(&u), html(&u)] {
        assert!(
            text.contains("reached each, or it is a page meant for everybody."),
            "{text}"
        );
        assert!(text.contains("GET /prices"), "{text}");
        assert!(!text.contains("None of this is a finding"), "{text}");
    }
}

/// Confirmed is not enough: the page is still one left, and its line says why.
#[test]
fn a_page_the_owner_confirmed_that_refused_a_stranger_says_both() {
    let u = UnaskedRoutes {
        app_ran: true,
        read: 1,
        unasked: 1,
        routes: vec![Route {
            answered: Some(Answer {
                status: Some(403),
                ..Answer::default()
            }),
            public: Some(sv_check::unasked_routes::PublicPage {
                page: "/prices".to_owned(),
                confirmed: true,
            }),
            ..route("/prices", &[])
        }],
        ..UnaskedRoutes::default()
    };
    for text in [markdown(&u), html(&u)] {
        assert!(
            text.contains(", confirmed as meant for everybody: refused (403)"),
            "{text}"
        );
        assert!(!text.contains("not confirmed by the owner"), "{text}");
    }
}
