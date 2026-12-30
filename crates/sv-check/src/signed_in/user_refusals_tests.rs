//! What counts as a signed-in user being refused an admin page (ADR-188), against the stand-in app.

use super::fake_app::*;
use super::*;

/// The markers a whole run leaves for the log check, and the log.
fn planted(flaws: Flaws, admin: &[&str]) -> (Vec<crate::logs::UserRefusal>, usize, String) {
    let mut app = FakeApp::new(flaws);
    app.log_style = Some(LogStyle::Full);
    let mut users = users();
    users.admin = admin.iter().map(|p| (*p).to_owned()).collect();
    let (o, app) = run_seeded(app, &users);
    (
        o.log_markers.refused_signed_in,
        o.log_markers.admin_pages,
        app.log.join("\n"),
    )
}

#[test]
fn each_admin_page_refused_to_the_signed_in_user_leaves_marks_of_its_own() {
    let (refusals, listed, log) = planted(Flaws::default(), &["/admin", "/admin/people"]);
    assert_eq!((refusals.len(), listed), (2, 2), "{refusals:?}");
    for (r, path) in refusals.iter().zip(["/admin", "/admin/people"]) {
        assert_eq!((r.status, r.window.login_path.as_str()), (403, path));
        let marker = r
            .marker
            .as_ref()
            .expect("the marked address was refused too");
        for mark in [&r.window.open, &r.window.close, marker] {
            assert_eq!(log.matches(mark.as_str()).count(), 1, "{mark}: {log}");
        }
        // The page's own address was asked for, by the user, between the two marks.
        let inside = log.split(r.window.open.as_str()).nth(1).unwrap();
        let inside = inside.split(r.window.close.as_str()).next().unwrap();
        assert!(inside.contains(&format!("GET {path} 403")), "{inside}");
    }
    assert_ne!(refusals[0].window, refusals[1].window);
}

/// Made to fool it: an address the app has no page at refuses everybody, the admin too.
#[test]
fn an_address_the_admin_could_not_open_is_not_a_refusal() {
    let (markers, listed, log) = planted(Flaws::default(), &["/nowhere"]);
    assert_eq!((markers.len(), listed), (0, 1), "{markers:?}");
    assert!(!log.contains("sv-log-before-user"), "{log}");
}

#[test]
fn a_page_served_to_the_ordinary_user_is_not_a_refusal() {
    for flaws in [
        Flaws {
            admin_open: true,
            ..Flaws::default()
        },
        Flaws {
            admin_denied_on_200: true,
            ..Flaws::default()
        },
    ] {
        let (markers, _, log) = planted(flaws, &["/admin"]);
        assert!(log.contains("sv-log-before-user"), "it was asked: {log}");
        assert!(markers.is_empty(), "{markers:?}");
    }
}

/// The app, as one that compares whole addresses: `/admin?anything` is no page of its.
struct WholeAddresses(FakeApp);

impl Http for WholeAddresses {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        if r.path.starts_with("/admin?") {
            return self
                .0
                .send(&get(&r.id, "/no-such-page", &Session::default()));
        }
        self.0.send(r)
    }
}

/// `examples/notes-with-users` is one: the marked address was a 404 there, read as the page refused, and its log then
/// seemed to be missing a refusal that never happened.
#[test]
fn an_app_with_no_page_at_the_marked_address_is_read_by_the_pages_own() {
    let out = asked(WholeAddresses);
    let refusals = &out.log_markers.refused_signed_in;
    assert_eq!(refusals.len(), 1);
    assert_eq!((refusals[0].status, &refusals[0].marker), (403, &None));
}

/// The app, where the test user's session is over from the moment `ends_at` is in an address asked for.
struct SessionEnds {
    app: FakeApp,
    ends_at: &'static str,
    over: bool,
}

impl Http for SessionEnds {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.over |= r.path.contains(self.ends_at);
        if self.over {
            return self.app.send(&get(&r.id, &r.path, &Session::default()));
        }
        self.app.send(r)
    }
}

/// The admin page asked for by the ordinary user, of the stand-in app behind `front`.
fn asked<H: Http>(front: impl FnOnce(FakeApp) -> H) -> Outcome {
    let (acc, users) = (accounts(), users());
    let mut app = FakeApp::new(Flaws::default());
    app.users
        .insert(acc.a.user.clone(), (acc.a.password.clone(), false));
    let mut out = Outcome::default();
    let a = sign_in(&mut app, &users, "a", &acc.a, &mut out.steps).expect("signed in");
    assert!(
        ok(&app.send(&get("setup", "/account", &a.session))),
        "the setup: the session works"
    );
    // Any answer stands for the page the admin opened.
    let admins = app.send(&get("setup-page", "/", &Session::default()));
    assert!(admins.is_some());
    plant_user_refusals(
        &mut front(app),
        &users,
        &acc,
        &a,
        Some("/account"),
        &[admins],
        &mut out,
    );
    out
}

fn asked_with_a_session_that_ends(ends_at: &'static str) -> Outcome {
    asked(|app| SessionEnds {
        app,
        ends_at,
        over: false,
    })
}

/// Made to fool it: the test user is signed out by then, and a stranger is refused with the same 403.
#[test]
fn a_refusal_after_the_session_ended_is_a_strangers_and_is_not_counted() {
    // The setup: with a session that lasts, the same refusal counts.
    let lasts = asked_with_a_session_that_ends("never in an address");
    assert_eq!(lasts.log_markers.refused_signed_in.len(), 1);

    let ended = asked_with_a_session_that_ends("sv-log-before-user");
    assert_eq!(ended.log_markers.refused_signed_in, []);
    assert!(
        ended
            .steps
            .iter()
            .any(|s| s.contains("signed out while asking")),
        "{:?}",
        ended.steps
    );
    let before = asked_with_a_session_that_ends("/account");
    assert_eq!(before.log_markers.refused_signed_in, []);
}

/// The app, where an address is answered with `status` the first `times` it is asked for.
struct Answers {
    app: FakeApp,
    at: &'static str,
    status: u16,
    times: usize,
}

impl Http for Answers {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        let mut answer = self.app.send(r)?;
        if self.times > 0 && r.path.starts_with(self.at) {
            self.times -= 1;
            answer.status = self.status;
        }
        Some(answer)
    }
}

/// Made to fool it: signed in when asked afterwards, and not when the admin page was asked for.
#[test]
fn a_user_not_shown_signed_in_before_is_not_counted_though_shown_after() {
    let out = asked(|app| Answers {
        app,
        at: "/account",
        status: 302,
        times: 1,
    });
    assert_eq!(out.log_markers.refused_signed_in, []);
}

/// An app that hides its admin page answers 404 for it. The page's own address was the admin's to open, so that is a
/// refusal; at the marked one, the same 404 may only mean there is no such page.
#[test]
fn a_404_is_a_refusal_at_the_pages_own_address_and_not_at_the_marked_one() {
    let out = asked(|app| Answers {
        app,
        at: "/admin",
        status: 404,
        times: 9,
    });
    let refusals = &out.log_markers.refused_signed_in;
    assert_eq!(refusals.len(), 1);
    assert_eq!((refusals[0].status, &refusals[0].marker), (404, &None));
}

/// Neither is the app deciding who may see the page (ADR-021).
#[test]
fn a_rate_limiters_answer_or_a_crash_is_not_a_refusal() {
    for status in [429, 500, 503] {
        let out = asked(|app| Answers {
            app,
            at: "/admin",
            status,
            times: 9,
        });
        assert_eq!(out.log_markers.refused_signed_in, [], "{status}");
    }
}

/// The stand-in app in a whole run, where every answer `at` matches is `status`, and its log says so.
struct LoggedAs {
    app: FakeApp,
    at: fn(&ProbeRequest, &ProbeResponse) -> bool,
    status: u16,
}

impl Http for LoggedAs {
    fn now(&mut self) -> u64 {
        self.app.now()
    }
    fn wait(&mut self, seconds: u64) {
        self.app.wait(seconds);
    }
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        let mut answer = self.app.send(r)?;
        if (self.at)(r, &answer) {
            if let Some(line) = self.app.log.last_mut() {
                *line = line.replace(&format!(" {}", answer.status), &format!(" {}", self.status));
            }
            answer.status = self.status;
        }
        Some(answer)
    }
}

/// What the log check makes of such a run: what it credits, with the words.
fn log_credits(
    at: fn(&ProbeRequest, &ProbeResponse) -> bool,
    status: u16,
) -> BTreeMap<String, String> {
    let acc = accounts();
    let mut app = FakeApp::new(Flaws::default());
    app.log_style = Some(LogStyle::Full);
    let admin = acc.admin.as_ref().unwrap();
    for (account, is_admin) in [(&acc.a, false), (&acc.b, false), (admin, true)] {
        app.users
            .insert(account.user.clone(), (account.password.clone(), is_admin));
    }
    let mut http = LoggedAs { app, at, status };
    let o = run(&mut http, &users(), &acc, true, &Default::default());
    let log = http.app.log.join("\n");
    (crate::logs::evaluate(&o.log_markers, &log)
        .verified
        .into_iter())
    .map(|v| (v.check_id, v.scope))
    .collect()
}

/// ADR-021, for the refusals looked for in the log (backlog 1059): a page that crashes for a stranger, and says so in
/// the log, has refused nobody.
#[test]
fn a_private_page_that_crashes_for_a_stranger_is_no_logged_refusal() {
    let a_stranger = |r: &ProbeRequest, a: &ProbeResponse| {
        r.method == "GET" && r.path.starts_with("/account") && a.status == 302
    };
    let rule = "probe.authorization-failure-logged";
    let refused = log_credits(a_stranger, 302);
    assert!(refused[rule].contains("refused with 302"), "{refused:?}");
    for status in [500, 503, 429] {
        let credits = log_credits(a_stranger, status);
        // The signed-in user's refusal still stands, and the words say no stranger's was found.
        assert!(
            credits[rule].starts_with("no refusal of somebody not signed in"),
            "{status}: {credits:?}"
        );
    }
}

/// The same for the form sent as another site would send it (V16.3.3).
#[test]
fn a_form_that_crashes_when_another_site_sends_it_is_no_logged_refusal() {
    let another_site = |r: &ProbeRequest, a: &ProbeResponse| {
        r.method == "POST" && a.status == 403 && r.headers.iter().any(|(n, _)| n == "Origin")
    };
    let rule = "probe.bypass-attempt-logged";
    let refused = log_credits(another_site, 403);
    assert!(refused[rule].contains("refused with 403"), "{refused:?}");
    for status in [500, 503, 429] {
        let credits = log_credits(another_site, status);
        assert!(!credits.contains_key(rule), "{status}: {credits:?}");
    }
}
