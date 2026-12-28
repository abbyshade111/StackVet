use super::*;

fn route(path: &str, guards: &[&str]) -> Route {
    Route {
        method: "GET".to_owned(),
        path: path.to_owned(),
        file: "app.py".to_owned(),
        line: 7,
        guards: guards.iter().map(|g| (*g).to_owned()).collect(),
    }
}

#[test]
fn each_route_is_a_line_and_the_apps_own_text_is_only_text() {
    let u = UnaskedRoutes {
        app_ran: true,
        read: 9,
        unasked: 3,
        routes: vec![route("/a|b", &[]), route("/<id>", &["@needs(\"<b>\")"])],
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
    for says in ["None of this is a finding", "counts toward nothing"] {
        assert!(m.contains(says) && h.contains(says), "{says}");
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
