//! V3.5.7, the scripts the app's own pages load, asked for signed in and signed out (ADR-162): asked only at level 3,
//! credited in part when each is the same both ways, a Medium finding when the user's copy holds their name or what
//! they saved, and not assessed, with why, when a script differs without either, is refused to a stranger, crashes,
//! or when no script is found.

use super::super::fake_app::*;
use super::*;

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == SCRIPT_HOLDS_PRIVATE_DATA.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == SCRIPT_HOLDS_PRIVATE_DATA.rule_id)
        .collect()
}

fn unassessed(o: &Outcome) -> Vec<&str> {
    o.not_assessed
        .iter()
        .filter(|(r, _)| r.contains(REQUIREMENT))
        .map(|(_, why)| why.as_str())
        .collect()
}

/// The run, the ids of the requests it sent, and the app afterwards.
fn run(flaws: Flaws, level: u8) -> (Outcome, Vec<String>, FakeApp) {
    let mut app = FakeApp::new(flaws);
    let o = run_app_at_level(&mut app, &users(), level);
    let sent = app.clock_log.iter().map(|(id, _)| id.clone()).collect();
    (o, sent, app)
}

fn with_scripts(flaws: Flaws) -> Flaws {
    Flaws {
        scripts: true,
        ..flaws
    }
}

/// The setup every judged case needs: the private page was shown opening for A and refused to a stranger.
fn private_page_shown(o: &Outcome) {
    assert!(
        o.verified
            .iter()
            .any(|v| v.check_id == PRIVATE_PAGE.rule_id),
        "{:?}",
        o.not_assessed
    );
}

#[test]
fn a_script_on_the_apps_own_site_is_read_as_its_path_and_another_sites_is_not() {
    assert_eq!(own_path("/", "/a.js").as_deref(), Some("/a.js"));
    assert_eq!(
        own_path("/notes/list?x=1", "app.js").as_deref(),
        Some("/notes/app.js")
    );
    assert_eq!(own_path("/", "./x.js").as_deref(), Some("/x.js"));
    assert_eq!(
        own_path("/", " /a.js?v=2#top ").as_deref(),
        Some("/a.js?v=2")
    );
    assert_eq!(
        own_path("/", "app.js?when=10:30").as_deref(),
        Some("/app.js?when=10:30")
    );
    for elsewhere in [
        "https://cdn.example.test/lib.js",
        "HTTP://cdn.example.test/lib.js",
        "//cdn.example.test/lib.js",
        "data:text/javascript,1",
        "blob:abc",
        "",
        "#",
    ] {
        assert_eq!(own_path("/", elsewhere), None, "{elsewhere}");
    }
}

#[test]
fn a_pages_scripts_are_read_from_each_way_of_quoting_and_inline_scripts_are_not() {
    let page = "<script>let a = 1;</script><SCRIPT SRC='/one.js'></SCRIPT><script src=two.js defer></script>\
                <script type=\"module\" src=\"https://cdn.example.test/three.js\"></script><scripts src=\"/no.js\">";
    assert_eq!(own_scripts("/app/", page), ["/one.js", "/app/two.js"]);
}

#[test]
fn the_records_text_is_held_wherever_it_is_and_the_name_only_beside_a_stranger_without_it() {
    let marker = Some("sv-probe-private-4c7e");
    let name = "a@example.test";
    // The record's text, whatever the stranger got.
    for given in [Some(""), Some("x sv-probe-private-4c7e"), None] {
        assert_eq!(
            held("[\"sv-probe-private-4c7e\"]", given, name, marker),
            ["the text of a record the user saved"],
            "{given:?}"
        );
    }
    assert!(held("[\"sv-probe-private-4c7e\"]", Some(""), name, None).is_empty());
    // The name, beside a stranger's copy without it or a refusal; not beside one with it, nor a crash.
    assert_eq!(
        held("{\"email\":\"a@example.test\"}", Some("null"), name, marker),
        ["the user's own sign-in name"]
    );
    assert_eq!(
        held("{\"email\":\"a@example.test\"}", Some(""), name, marker),
        ["the user's own sign-in name"]
    );
    assert!(held("a@example.test", Some("a@example.test"), name, marker).is_empty());
    assert!(held("a@example.test", None, name, marker).is_empty());
    // A name short enough to turn up inside a token is not looked for.
    assert!(held("token=x7abq", Some("token=x9zzq"), "abq", marker).is_empty());
    assert_eq!(SHORTEST_NAME, 6);
    assert_eq!(held("abcdef", Some(""), "abcdef", None).len(), 1);
}

#[test]
fn below_level_3_nothing_is_asked_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let (o, sent, _) = run(with_scripts(Flaws::default()), level);
        private_page_shown(&o);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(
            !sent
                .iter()
                .any(|id| id.starts_with("script-") || id.starts_with("scripts-")),
            "level {level}: {sent:?}"
        );
    }
}

#[test]
fn at_level_3_scripts_the_same_for_the_user_and_a_stranger_are_credited_in_part() {
    let (o, sent, _) = run(with_scripts(Flaws::default()), 3);
    private_page_shown(&o);
    let credits = credits(&o);
    assert_eq!(credits.len(), 1, "{:?}", unassessed(&o));
    assert!(
        credits[0].contains("the scripts loaded by /, /account")
            && credits[0].ends_with(": /assets/front.js, /assets/account.js")
            && !credits[0].contains("cdn.example.test"),
        "{}",
        credits[0]
    );
    assert!(
        o.verified
            .iter()
            .any(|v| v.check_id == SCRIPT_HOLDS_PRIVATE_DATA.rule_id && v.in_part),
        "credited whole"
    );
    assert!(found(&o).is_empty() && unassessed(&o).is_empty());
    // Each script as the user, then as nobody; the pages before either.
    let at = |id: &str| sent.iter().position(|s| s == id);
    assert!(
        at("scripts-page-1").is_some()
            && at("scripts-page-1") < at("script-0-user")
            && at("script-1-user") < at("script-1-stranger"),
        "{sent:?}"
    );
    assert!(!sent.iter().any(|id| id == "script-2-user"), "{sent:?}");
}

#[test]
fn a_script_holding_the_users_sign_in_name_only_for_them_is_a_medium_finding() {
    let (o, _, _) = run(
        with_scripts(Flaws {
            script_holds_name: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    let found = found(&o);
    assert_eq!(found.len(), 1, "{:?}", o.findings);
    assert_eq!(found[0].severity, Severity::Medium);
    assert!(
        found[0]
            .description
            .contains("/assets/account.js (the user's own sign-in name)"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
}

#[test]
fn a_script_holding_the_record_the_user_saved_is_a_medium_finding() {
    let (o, _, app) = run(
        with_scripts(Flaws {
            script_holds_notes: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    // The record was saved, so its text is there to be found.
    assert!(
        app.notes.iter().any(|(_, t)| t == OWNED_MARKER),
        "{:?}",
        app.notes
    );
    let found = found(&o);
    assert_eq!(found.len(), 1, "{:?}", o.findings);
    assert!(
        found[0]
            .description
            .contains("/assets/account.js (the text of a record the user saved)"),
        "{}",
        found[0].description
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
}

#[test]
fn a_script_that_differs_without_the_users_data_is_not_credited_and_not_a_finding() {
    let (o, _, _) = run(
        with_scripts(Flaws {
            script_differs: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.starts_with("/assets/account.js came back different")
                && w.contains("depends on who asks")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_script_refused_to_a_stranger_is_not_credited_and_not_a_finding() {
    let (o, _, _) = run(
        with_scripts(Flaws {
            script_signed_in_only: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/assets/account.js (401)")
                && w.contains("given only to the signed-in user")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_server_error_to_a_stranger_is_not_the_same_script() {
    let (o, _, _) = run(
        with_scripts(Flaws {
            script_crashes: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/assets/account.js (500 to somebody not signed in)")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn pages_that_load_no_script_leave_it_not_assessed_with_why() {
    let (o, sent, _) = run(Flaws::default(), 3);
    private_page_shown(&o);
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/account loaded no script") && w.contains("no script to ask for")),
        "{:?}",
        unassessed(&o)
    );
    assert!(
        sent.iter().any(|id| id == "scripts-page-1")
            && !sent.iter().any(|id| id.starts_with("script-")),
        "{sent:?}"
    );
}

#[test]
fn a_private_page_that_does_not_open_when_read_for_its_scripts_stops_the_credit() {
    // The front page's script is the same both ways; `/account`, whose script names the user, fails when read again.
    let (o, sent, _) = run(
        with_scripts(Flaws {
            script_holds_name: true,
            scripts_page_crashes: true,
            ..Flaws::default()
        }),
        3,
    );
    private_page_shown(&o);
    assert!(sent.iter().any(|id| id == "script-0-user"), "{sent:?}");
    assert!(
        credits(&o).is_empty() && found(&o).is_empty(),
        "{:?}",
        credits(&o)
    );
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("/account (500) did not open") && w.contains("not credited")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn a_sign_in_not_shown_working_leaves_it_not_assessed_and_asks_nothing() {
    // The private page served to everybody: the run goes on, but never showed the user's session opening anything.
    let (o, sent, _) = run(
        with_scripts(Flaws {
            private_open: true,
            ..Flaws::default()
        }),
        3,
    );
    assert!(
        o.findings.iter().any(|f| f.rule_id == PRIVATE_PAGE.rule_id),
        "the private page was not shown served to a stranger: {:?}",
        o.findings
    );
    assert!(
        credits(&o).is_empty() && found(&o).is_empty(),
        "{:?}",
        credits(&o)
    );
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("sign-in was not shown working")),
        "{:?}",
        unassessed(&o)
    );
    assert!(
        !sent
            .iter()
            .any(|id| id.starts_with("script-") || id.starts_with("scripts-")),
        "{sent:?}"
    );
}
