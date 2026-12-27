//! Backlog 0964: two questions a run by a proxy's header used to leave out, because they were written around a
//! sign-in form, are asked with the header: whether a private WebSocket looks at where a handshake comes from
//! (V4.4.2), and whether a page sends the browser to any address it is given (V3.7.2). What is asked of a session
//! of the app's own stays left out. The app is the one `proxy_header_tests` keeps, with a socket and such a page.

use super::proxy_header_tests::{
    HEADER, HeaderApp, assert_asked_as_both, credited, found, run_app, users, users_with,
};
use super::*;

const SOCKET: &str = "private-websocket = \"/live\"";
const GOES_ON: &str = "redirects = [\"/go\"]";

/// The one line of what such a run left out: its requirement ids.
fn left_out(o: &Outcome) -> Vec<&str> {
    let said: Vec<&(String, String)> = o
        .not_assessed
        .iter()
        .filter(|(_, why)| why.contains("a proxy in front of it signs people in"))
        .collect();
    assert_eq!(said.len(), 1, "{:#?}", o.not_assessed);
    said[0].0.split(", ").collect()
}

/// The app with one way of being other than it should, set by `switch`.
fn app_with(switch: impl FnOnce(&mut HeaderApp)) -> HeaderApp {
    let mut app = HeaderApp::new();
    switch(&mut app);
    app
}

fn says_unused(o: &Outcome, setting: &str) -> bool {
    o.steps
        .iter()
        .any(|s| s.contains("not used") && s.contains(setting))
}

#[test]
fn the_settings_are_read_beside_the_header() {
    for extra in [SOCKET, GOES_ON] {
        let users = users_with(extra, HEADER);
        assert!(users.problems().is_empty(), "{:?}", users.problems());
        assert!(users.unused_with_a_header().is_empty(), "{extra}");
    }
    assert_eq!(
        users_with(SOCKET, HEADER).private_websocket_paths(),
        ["/live"]
    );
    assert_eq!(users_with(GOES_ON, HEADER).redirects, ["/go"]);
}

#[test]
fn a_socket_that_refuses_another_site_is_credited_in_part_and_its_session_questions_stay_left_out()
{
    let (o, app) = run_app(HeaderApp::new(), &users_with(SOCKET, HEADER));
    assert_asked_as_both(&o, &app);
    assert!(found(&o, &WS_FOREIGN_ORIGIN).is_none(), "{:#?}", o.findings);
    let credit = o
        .verified
        .iter()
        .find(|v| v.check_id == WS_FOREIGN_ORIGIN.rule_id)
        .unwrap_or_else(|| panic!("not credited: {:#?}\n{:#?}", o.not_assessed, o.steps));
    // One handshake on the one path: in part, as on a run with a sign-in of the app's own.
    assert!(credit.in_part, "{credit:#?}");
    assert_eq!(credit.requirement_ids, ["V4.4.2"]);
    assert!(
        o.steps
            .iter()
            .any(|s| s
                == "opened the WebSocket at /live signed in, from another site: refused (403)"),
        "{:#?}",
        o.steps
    );
    // What is asked of a session of the socket's own is still left out, and said; the origin is no longer.
    let ids = left_out(&o);
    assert!(
        ids.contains(&"V4.4.3") && ids.contains(&"V4.4.4"),
        "{ids:?}"
    );
    assert!(!ids.contains(&"V4.4.2"), "{ids:?}");
    assert!(!says_unused(&o, "private-websocket"), "{:#?}", o.steps);
    // Nothing was sent to a sign-in to ask it.
    assert!(
        !app.asked.iter().any(|p| p.contains("login")),
        "{:?}",
        app.asked
    );
}

#[test]
fn a_socket_any_site_can_open_is_a_finding() {
    let (o, app) = run_app(
        app_with(|app| app.socket_any_origin = true),
        &users_with(SOCKET, HEADER),
    );
    assert_asked_as_both(&o, &app);
    let finding = found(&o, &WS_FOREIGN_ORIGIN)
        .unwrap_or_else(|| panic!("{:#?}\n{:#?}", o.steps, o.not_assessed));
    assert!(finding.title.contains("`/live`"), "{}", finding.title);
    assert!(
        finding
            .description
            .contains("carrying the proxy's header with the first test user's name and `Origin: "),
        "{}",
        finding.description
    );
    assert_eq!(finding.evidence, ["websocket-foreign-origin"]);
    assert!(!credited(&o, &WS_FOREIGN_ORIGIN), "{:#?}", o.verified);
}

/// Made to look right (ADR-169): an app whose socket answers a handshake from another site with a server error
/// has refused nothing. The answer is not 101, so read alone it would pass for a refusal.
#[test]
fn a_socket_that_crashes_on_another_site_is_not_credited() {
    let (o, app) = run_app(
        app_with(|app| app.socket_crashes_on_another_site = true),
        &users_with(SOCKET, HEADER),
    );
    assert_asked_as_both(&o, &app);
    // The setup: the handshake from another site was sent, and answered as a refusal would be read.
    assert!(
        o.steps
            .iter()
            .any(|s| s
                == "opened the WebSocket at /live signed in, from another site: refused (500)"),
        "{:#?}",
        o.steps
    );
    assert!(!credited(&o, &WS_FOREIGN_ORIGIN), "{:#?}", o.verified);
    assert!(found(&o, &WS_FOREIGN_ORIGIN).is_none(), "{:#?}", o.findings);
    assert!(
        o.not_assessed.iter().any(|(ids, why)| ids == "V4.4.2"
            && why.contains("crashed or did not answer")
            && why.contains("websocket-foreign-origin (500)")),
        "{:#?}",
        o.not_assessed
    );
}

/// Made to look right (ADR-169): a path that is no socket refuses the handshake from another site too, and that
/// refusal is about nothing.
#[test]
fn a_path_that_refuses_every_handshake_shows_nothing() {
    let (o, app) = run_app(
        app_with(|app| app.no_socket = true),
        &users_with(SOCKET, HEADER),
    );
    assert_asked_as_both(&o, &app);
    assert!(!credited(&o, &WS_FOREIGN_ORIGIN), "{:#?}", o.verified);
    assert!(found(&o, &WS_FOREIGN_ORIGIN).is_none(), "{:#?}", o.findings);
    assert!(
        o.not_assessed.iter().any(|(ids, why)| ids == "V4.4.2"
            && why.contains("carrying `Tailscale-User-Login`")
            && why.contains("was not accepted")),
        "{:#?}",
        o.not_assessed
    );
    // Only the plain handshake was sent: there was nothing to compare one from another site with.
    let handshakes = app.asked.iter().filter(|p| p.as_str() == "/live").count();
    assert_eq!(handshakes, 1, "{:?}", app.asked);
}

#[test]
fn with_no_socket_named_none_is_asked_for_and_nothing_is_said_of_its_origin() {
    let (o, app) = run_app(HeaderApp::new(), &users());
    assert_asked_as_both(&o, &app);
    assert!(!app.asked.iter().any(|p| p == "/live"), "{:?}", app.asked);
    assert!(
        !o.not_assessed.iter().any(|(ids, _)| ids == "V4.4.2"),
        "{:#?}",
        o.not_assessed
    );
    assert!(!left_out(&o).contains(&"V4.4.2"));
}

#[test]
fn a_page_that_sends_the_browser_anywhere_is_a_finding() {
    let (o, app) = run_app(
        app_with(|app| app.sends_anywhere = true),
        &users_with(GOES_ON, HEADER),
    );
    assert_asked_as_both(&o, &app);
    let finding =
        found(&o, &OPEN_REDIRECT).unwrap_or_else(|| panic!("{:#?}\n{:#?}", o.steps, app.asked));
    assert_eq!(
        finding.title,
        "A page of the app sends the browser to any address it is given"
    );
    assert!(
        finding.description.contains("/go"),
        "{}",
        finding.description
    );
    assert!(!says_unused(&o, "redirects"), "{:#?}", o.steps);
    // Asked by the header alone: no sign-in was sent to ask it.
    assert!(
        !app.asked.iter().any(|p| p.contains("login")),
        "{:?}",
        app.asked
    );
}

#[test]
fn a_page_that_keeps_to_the_apps_own_pages_raises_nothing_and_the_run_says_it_asked() {
    let (o, app) = run_app(HeaderApp::new(), &users_with(GOES_ON, HEADER));
    assert_asked_as_both(&o, &app);
    // The setup: the page was asked for with the outside address, and answered by sending the browser on.
    assert!(
        app.asked
            .iter()
            .any(|p| p.starts_with("/go?") && p.contains("sv-redirect.invalid")),
        "{:?}",
        app.asked
    );
    assert!(found(&o, &OPEN_REDIRECT).is_none(), "{:#?}", o.findings);
    assert!(
        o.steps
            .iter()
            .any(|s| s.starts_with("gave /go an address outside the app")
                && s.ends_with("never sent there")),
        "{:#?}",
        o.steps
    );
}
