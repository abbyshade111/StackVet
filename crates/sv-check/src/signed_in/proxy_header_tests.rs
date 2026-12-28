//! A run of an app a proxy signs people in for (backlog 0823; ADR-171, point 6): the run sends the proxy's header
//! itself, asks who may see and do what, leaves out what needs a sign-in of the app's own and says so once, and
//! reports a cookie that opens a private page without the header.
//!
//! The app here is small and of its own, since the shared fake app signs people in with a form and a cookie, which
//! is the one thing an app of this kind does not do.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const HEADER: &str = "Tailscale-User-Login";

/// A notes app that takes who is asking from a header. Each switch is one way it can be other than it says.
#[derive(Default)]
pub(super) struct HeaderApp {
    /// The header it reads; the one stackvet.toml names unless a test says otherwise.
    reads: &'static str,
    /// A second header it takes as well, which nobody said to trust.
    also_reads: Option<&'static str>,
    /// Only these people are let in, when set; anybody the header names, when not.
    knows_only: Option<Vec<String>>,
    /// It hands out a cookie that opens the private page with no header.
    pub(super) keeps_a_session: bool,
    /// It hands out a cookie that opens nothing.
    pub(super) sets_a_preference: bool,
    /// The private page is served to somebody no header names.
    open_to_strangers: bool,
    /// Anybody named may read anybody's note.
    shows_any_note: bool,
    /// A request that says it comes from another site is refused.
    checks_origin: bool,
    /// A second page, `/board`, is served to anybody, the same to all.
    open_board: bool,
    /// Whoever sends any cookie and no header is answered 200 with a notice, not the page and not a refusal.
    greets_cookie_holders: bool,
    /// The socket at `/live` opens for a named person whatever site the handshake says it comes from.
    pub(super) socket_any_origin: bool,
    /// The socket at `/live` answers every handshake from another site with a server error.
    pub(super) socket_crashes_on_another_site: bool,
    /// There is no socket at `/live`: every handshake there is refused.
    pub(super) no_socket: bool,
    /// `/go` sends the browser wherever `next` says, and not only to the app's own pages.
    pub(super) sends_anywhere: bool,
    notes: Vec<(String, String)>,
    sessions: BTreeMap<String, String>,
    /// Who the header named, in the requests it got: the setup the tests assert first.
    named: BTreeSet<String>,
    /// Every path it was asked for.
    pub(super) asked: Vec<String>,
}

impl HeaderApp {
    pub(super) fn new() -> Self {
        Self {
            reads: HEADER,
            checks_origin: true,
            ..Self::default()
        }
    }

    fn header<'r>(request: &'r ProbeRequest, name: &str) -> Option<&'r str> {
        request
            .headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Who is asking, and whether the header said so (rather than a cookie).
    fn who(&mut self, request: &ProbeRequest) -> Option<(String, bool)> {
        let by_header = Self::header(request, self.reads)
            .or_else(|| self.also_reads.and_then(|h| Self::header(request, h)))
            .map(str::to_owned);
        if let Some(name) = by_header {
            self.named.insert(name.clone());
            let known = self
                .knows_only
                .as_ref()
                .is_none_or(|known| known.contains(&name));
            return known.then_some((name, true));
        }
        if self.keeps_a_session {
            let cookies = Self::header(request, "cookie").unwrap_or_default();
            let sid = cookies
                .split(';')
                .filter_map(|c| c.trim().strip_prefix("sid="))
                .next()?;
            return self.sessions.get(sid).map(|name| (name.clone(), false));
        }
        None
    }

    fn board() -> String {
        "<h1>The board</h1><p>What everybody in the house has pinned up this week.</p>".to_owned()
    }

    fn notes_page(notes: &[String]) -> String {
        format!(
            "<h1>Your notes</h1><p>Everything you have written down is kept here.</p>\
             <p>Signed in through the proxy.</p><ul>{}</ul>",
            notes.join("")
        )
    }

    fn answer(&self, request: &ProbeRequest, status: u16, body: String) -> ProbeResponse {
        ProbeResponse {
            id: request.id.clone(),
            status,
            headers: vec![("content-type".to_owned(), "text/html".to_owned())],
            body,
        }
    }
}

impl Http for HeaderApp {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.asked.push(request.path.clone());
        let path = request
            .path
            .split('?')
            .next()
            .unwrap_or_default()
            .to_owned();
        if path == "/health" {
            return Some(self.answer(request, 200, "ok".to_owned()));
        }
        let who = self.who(request);
        let from_another_site = Self::header(request, "origin").is_some();
        let handshake = Self::header(request, "upgrade") == Some("websocket");
        let mut response = match (request.method.as_str(), path.as_str(), &who) {
            ("GET", "/board", _) if self.open_board => self.answer(request, 200, Self::board()),
            ("GET", "/board", Some(_)) => self.answer(request, 200, Self::board()),
            ("GET", "/notes", None)
                if self.greets_cookie_holders && Self::header(request, "cookie").is_some() =>
            {
                self.answer(
                    request,
                    200,
                    "<h1>Welcome back</h1><p>Come in through the proxy to see what is yours.</p>"
                        .to_owned(),
                )
            }
            // The same page a named person gets, with nobody's notes on it.
            ("GET", "/notes", None) if self.open_to_strangers => {
                self.answer(request, 200, Self::notes_page(&[]))
            }
            (_, _, None) => self.answer(
                request,
                401,
                "<p>Reach this through the proxy.</p>".to_owned(),
            ),
            // A socket for the people the proxy lets in. A browser opens it for whatever page asks.
            ("GET", "/live", Some(_)) if handshake && !self.no_socket => {
                if from_another_site && self.socket_crashes_on_another_site {
                    self.answer(request, 500, "Internal Server Error".to_owned())
                } else if from_another_site && !self.socket_any_origin {
                    self.answer(request, 403, "<p>Not from this site.</p>".to_owned())
                } else {
                    self.answer(request, 101, String::new())
                }
            }
            // Where to go on to after something is done: the app's own pages, unless it takes any address.
            ("GET", "/go", Some(_)) => {
                let next = request
                    .path
                    .split(['?', '&'])
                    .find_map(|pair| pair.strip_prefix("next="))
                    .map(|v| v.replace("%3A", ":").replace("%2F", "/"))
                    .unwrap_or_default();
                let to =
                    if self.sends_anywhere || (next.starts_with('/') && !next.starts_with("//")) {
                        next
                    } else {
                        "/notes".to_owned()
                    };
                let mut sent = self.answer(request, 302, String::new());
                sent.headers.push(("location".to_owned(), to));
                sent
            }
            ("GET", "/notes", Some((name, _))) => {
                let mine: Vec<String> = self
                    .notes
                    .iter()
                    .filter(|(owner, _)| owner == name)
                    .map(|(_, text)| format!("<li>{text}</li>"))
                    .collect();
                self.answer(request, 200, Self::notes_page(&mine))
            }
            ("POST", "/notes", Some(_)) if self.checks_origin && from_another_site => {
                self.answer(request, 403, "<p>Not from this site.</p>".to_owned())
            }
            ("POST", "/notes", Some((name, _))) => {
                let body = request.body_text().into_owned();
                let text = body
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("text="))
                    .unwrap_or_default()
                    .to_owned();
                self.notes.push((name.clone(), text));
                let mut made =
                    self.answer(request, 201, format!("{{\"id\": {}}}", self.notes.len()));
                made.headers = vec![("content-type".to_owned(), "application/json".to_owned())];
                made
            }
            ("GET", note, Some((name, _))) if note.starts_with("/notes/") => {
                let found = note["/notes/".len()..]
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| self.notes.get(n.wrapping_sub(1)))
                    .filter(|(owner, _)| self.shows_any_note || owner == name)
                    .map(|(_, text)| text.clone());
                match found {
                    Some(text) => self.answer(request, 200, format!("<p>{text}</p>")),
                    None => self.answer(request, 404, "<p>No such note.</p>".to_owned()),
                }
            }
            _ => self.answer(request, 404, "<p>Nothing here.</p>".to_owned()),
        };
        if let Some((name, true)) = &who {
            if self.keeps_a_session {
                // Built here, as a session id is: it has to look like one and be no real one.
                let sid = format!("{}{}", "s3ss10n", self.sessions.len());
                self.sessions.insert(sid.clone(), name.clone());
                response.headers.push((
                    "set-cookie".to_owned(),
                    format!("sid={sid}; HttpOnly; Path=/"),
                ));
            }
            if self.sets_a_preference {
                response
                    .headers
                    .push(("set-cookie".to_owned(), "theme=dark; Path=/".to_owned()));
            }
        }
        Some(response)
    }
}

/// stackvet.toml for such an app, read as `sv` reads it, so the header reaches the users table the way it does
/// in a real run.
pub(super) fn users_with(extra: &str, header: &str) -> UsersSection {
    let text = format!(
        "[capabilities]\nauth = true\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"{header}\"\n\n\
         [stack.run.users]\nprivate = [\"/notes\"]\n{extra}\n\
         [stack.run.users.owned]\nread = \"/notes/{{id}}\"\n\n\
         [stack.run.users.owned.create]\nmethod = \"POST\"\npath = \"/notes\"\nform = {{ text = \"{{marker}}\" }}\n"
    );
    let manifest =
        sv_manifest::Manifest::parse(&text, std::path::Path::new("stackvet.toml")).expect(&text);
    manifest.stack.run.users.expect("it has a users table")
}

pub(super) fn users() -> UsersSection {
    users_with("", HEADER)
}

pub(super) fn accounts() -> Accounts {
    let account = |name: &str| Account {
        user: format!("sv-{name}@example.test"),
        // Never sent: there is no sign-in to send it to. A test below holds the run to that.
        password: format!("{}-{name}", "never-sent"),
    };
    Accounts {
        a: account("a"),
        b: account("b"),
        admin: None,
        spare: "0f1e2d3c4b5a69788796a5b4c3d2e1f0".to_owned(),
        totp: None,
        admin_totp_secret: None,
        seed_values: BTreeMap::new(),
    }
}

pub(super) fn run_app(mut app: HeaderApp, users: &UsersSection) -> (Outcome, HeaderApp) {
    let o = run(&mut app, users, &accounts(), false, &Default::default());
    (o, app)
}

pub(super) fn found<'o>(o: &'o Outcome, rule: &Rule) -> Option<&'o Finding> {
    o.findings.iter().find(|f| f.rule_id == rule.rule_id)
}

pub(super) fn credited(o: &Outcome, rule: &Rule) -> bool {
    o.verified.iter().any(|v| v.check_id == rule.rule_id)
}

/// The run reached the signed-in checks as both test users: what every test here rests on.
pub(super) fn assert_asked_as_both(o: &Outcome, app: &HeaderApp) {
    assert!(
        app.named.contains("sv-a@example.test") && app.named.contains("sv-b@example.test"),
        "named: {:?}; steps: {:#?}",
        app.named,
        o.steps
    );
}

#[test]
fn the_header_reaches_the_users_table_from_the_two_lines() {
    assert_eq!(users().identity_header.as_deref(), Some(HEADER));
    assert!(users().problems().is_empty(), "{:?}", users().problems());
}

#[test]
fn an_honest_app_is_asked_as_each_user_by_the_header_and_credited() {
    let (o, app) = run_app(HeaderApp::new(), &users());
    assert_asked_as_both(&o, &app);
    assert!(
        o.steps
            .iter()
            .any(|s| s.starts_with("asked as A, named in `Tailscale-User-Login`")),
        "{:#?}",
        o.steps
    );
    assert!(credited(&o, &PRIVATE_PAGE), "{:#?}", o.steps);
    assert!(credited(&o, &OTHER_USERS_DATA), "{:#?}", o.steps);
    // A request from another site carries the proxy's header too, and this app refuses it.
    assert!(credited(&o, &FORGERY), "{:#?}", o.not_assessed);
    for rule in [
        &PRIVATE_PAGE,
        &OTHER_USERS_DATA,
        &FORGERY,
        &IDENTITY_HEADER,
        &proxy_header::KEEPS_A_SESSION,
    ] {
        assert!(found(&o, rule).is_none(), "{:#?}", found(&o, rule));
    }
    // Nothing was sent to a sign-in, and no password left the run.
    assert!(
        !app.asked.iter().any(|p| p.contains("login")),
        "{:?}",
        app.asked
    );
    assert!(
        !o.steps.iter().any(|s| s.contains("never-sent")),
        "{:#?}",
        o.steps
    );
}

#[test]
fn the_run_says_whether_only_the_proxy_can_reach_the_app_was_not_checked() {
    let (o, _) = run_app(HeaderApp::new(), &users());
    assert!(
        o.steps
            .iter()
            .any(|s| s.contains("nothing is in front of the app")
                && s.contains("Whether only the proxy can reach the app was not checked")),
        "{:#?}",
        o.steps
    );
}

#[test]
fn a_note_shown_to_the_second_user_is_a_finding_as_for_any_app() {
    let (o, app) = run_app(
        HeaderApp {
            shows_any_note: true,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    assert!(found(&o, &OTHER_USERS_DATA).is_some(), "{:#?}", o.steps);
    assert!(!credited(&o, &OTHER_USERS_DATA));
}

#[test]
fn a_page_served_with_no_header_is_a_finding_and_no_credit() {
    let (o, _) = run_app(
        HeaderApp {
            open_to_strangers: true,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert!(found(&o, &PRIVATE_PAGE).is_some(), "{:#?}", o.steps);
    assert!(!credited(&o, &PRIVATE_PAGE));
}

#[test]
fn a_cookie_that_opens_the_page_alone_is_the_app_keeping_a_session() {
    let (o, app) = run_app(
        HeaderApp {
            keeps_a_session: true,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    let finding =
        found(&o, &proxy_header::KEEPS_A_SESSION).unwrap_or_else(|| panic!("{:#?}", o.steps));
    assert_eq!(finding.severity, Severity::Medium);
    assert!(
        finding.description.contains("`sid`"),
        "{}",
        finding.description
    );
    assert!(
        finding.description.contains("/notes"),
        "{}",
        finding.description
    );
    assert!(
        finding.description.contains("none of them was asked"),
        "{}",
        finding.description
    );
    // The cookie's name, never its value.
    assert!(
        !finding.description.contains("s3ss10n"),
        "{}",
        finding.description
    );
    assert!(
        !o.steps.iter().any(|s| s.contains("s3ss10n")),
        "{:#?}",
        o.steps
    );
    // The answers it rests on are named.
    assert!(
        finding
            .evidence
            .contains(&"proxy-header-cookie-alone-0".to_owned()),
        "{:?}",
        finding.evidence
    );
}

#[test]
fn a_cookie_that_opens_nothing_is_not_a_session() {
    let (o, app) = run_app(
        HeaderApp {
            sets_a_preference: true,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    // Setup: the cookie was set and was tried alone.
    assert!(
        o.steps
            .iter()
            .any(|s| s.contains("(`theme`)") && s.ends_with("0 opened")),
        "{:#?}",
        o.steps
    );
    assert!(
        found(&o, &proxy_header::KEEPS_A_SESSION).is_none(),
        "{:#?}",
        o.findings
    );
}

#[test]
fn a_page_open_to_everybody_is_not_read_as_a_session() {
    // Made to look like one: a cookie is set, and the second private page opens with the cookie alone, because
    // it opens for anybody. That is the page being open, which is its own finding, and no word about a session.
    let mut u = users();
    u.private.push("/board".to_owned());
    let (o, app) = run_app(
        HeaderApp {
            open_board: true,
            sets_a_preference: true,
            ..HeaderApp::new()
        },
        &u,
    );
    assert_asked_as_both(&o, &app);
    // Setup: the open page was found open, and the cookie was set and tried alone on the page that is not.
    let open = found(&o, &PRIVATE_PAGE).unwrap_or_else(|| panic!("{:#?}", o.steps));
    assert!(open.description.contains("/board"), "{}", open.description);
    assert!(
        o.steps.iter().any(
            |s| s.starts_with("asked for 1 private page with the cookie the app set (`theme`)")
        ),
        "{:#?}",
        o.steps
    );
    assert!(
        found(&o, &proxy_header::KEEPS_A_SESSION).is_none(),
        "{:#?}",
        o.findings
    );
}

#[test]
fn a_notice_served_with_200_to_a_cookie_is_not_the_page_opening() {
    // Made to look like one the other way: the cookie alone gets a 200. What comes back is a notice, not the
    // page the test user was served, so it is neither a session nor a refusal, and the run says which it saw.
    let (o, app) = run_app(
        HeaderApp {
            sets_a_preference: true,
            greets_cookie_holders: true,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    assert!(
        o.steps
            .iter()
            .any(|s| s.starts_with("with the cookies alone, /notes answered 200 with a page")),
        "{:#?}",
        o.steps
    );
    assert!(
        found(&o, &proxy_header::KEEPS_A_SESSION).is_none(),
        "{:#?}",
        o.findings
    );
}

#[test]
fn an_app_with_no_cookie_says_so_in_a_step() {
    let (o, _) = run_app(HeaderApp::new(), &users());
    assert!(
        o.steps
            .iter()
            .any(|s| s.starts_with("the app set no cookie on 1 private page asked for with")),
        "{:#?}",
        o.steps
    );
}

#[test]
fn what_needs_a_sign_in_of_the_apps_own_is_left_out_and_said_once() {
    let (o, app) = run_app(HeaderApp::new(), &users());
    assert_asked_as_both(&o, &app);
    let said: Vec<&(String, String)> = o
        .not_assessed
        .iter()
        .filter(|(_, why)| why.contains("a proxy in front of it signs people in"))
        .collect();
    assert_eq!(said.len(), 1, "{:#?}", o.not_assessed);
    let ids: Vec<&str> = said[0].0.split(", ").collect();
    // The limit on sign-in attempts and what a browser keeps after signing out are asked of the app's own
    // sign-in, and still apply to such an app.
    for id in ["V6.3.1", "V14.3.1"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    // What already does not apply to it is not also called not asked.
    for id in &ids {
        assert!(
            !proxy_header::TAKEN_AWAY.contains(id),
            "{id} is named twice"
        );
    }
    assert!(
        said[0].1.contains("`sv` did not check the proxy"),
        "{}",
        said[0].1
    );
    // And nothing sends its owner to describe a form the app does not have.
    for (ids, why) in &o.not_assessed {
        for setting in [
            "`login`",
            "`logout`",
            "`signup`",
            "`reset`",
            "`change-password`",
        ] {
            assert!(!why.contains(setting), "{ids}: {why}");
        }
    }
}

#[test]
fn the_requirements_named_as_taken_away_are_the_ones_the_data_takes_away() {
    let text = include_str!("../../../../data/applicability-v2.json");
    let data: serde_json::Value = serde_json::from_str(text).unwrap();
    let rules = data["rules"].as_array().expect("its rules");
    let mut from_data: Vec<&str> = rules
        .iter()
        .filter(|r| matches!(r["condition"].as_str(), Some("passwords" | "sessions")))
        .filter_map(|r| r["scope"].as_str())
        .collect();
    // Setup: the file holds such rules at all.
    assert!(from_data.len() > 20, "{from_data:?}");
    from_data.sort_unstable();
    let mut named = proxy_header::TAKEN_AWAY.to_vec();
    named.sort_unstable();
    assert_eq!(named, from_data);
}

#[test]
fn the_header_stackvet_toml_names_is_not_reported_as_one_anybody_can_send() {
    // One of the eight headers the run tries on every app, named here as the proxy's own.
    let (o, app) = run_app(
        HeaderApp {
            reads: "X-Forwarded-User",
            ..HeaderApp::new()
        },
        &users_with("", "X-Forwarded-User"),
    );
    assert_asked_as_both(&o, &app);
    assert!(found(&o, &IDENTITY_HEADER).is_none(), "{:#?}", o.findings);
}

#[test]
fn a_second_header_nobody_named_is_still_reported() {
    let (o, app) = run_app(
        HeaderApp {
            also_reads: Some("X-Remote-User"),
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    let finding = found(&o, &IDENTITY_HEADER).unwrap_or_else(|| panic!("{:#?}", o.steps));
    assert!(
        finding.description.contains("X-Remote-User"),
        "{}",
        finding.description
    );
    assert!(
        !finding.description.contains(HEADER),
        "{}",
        finding.description
    );
}

#[test]
fn a_request_from_another_site_is_sent_with_the_header_and_taken_is_a_finding() {
    let (o, app) = run_app(
        HeaderApp {
            checks_origin: false,
            ..HeaderApp::new()
        },
        &users(),
    );
    assert_asked_as_both(&o, &app);
    let finding = found(&o, &FORGERY).unwrap_or_else(|| panic!("{:#?}", o.steps));
    // In the words of what happened: no cookie was sent, the proxy's header was.
    assert!(
        finding.description.contains(
            "sent with the header the proxy adds for the signed-in user from another site"
        ),
        "{}",
        finding.description
    );
    assert!(
        !finding.description.contains("cookies"),
        "{}",
        finding.description
    );
    assert!(!credited(&o, &FORGERY));
}

#[test]
fn a_user_the_app_does_not_know_is_told_what_seed_is_for() {
    let (o, _) = run_app(
        HeaderApp {
            knows_only: Some(vec!["somebody-else@example.test".to_owned()]),
            ..HeaderApp::new()
        },
        &users(),
    );
    let why = o
        .not_assessed
        .iter()
        .map(|(_, why)| why.as_str())
        .find(|why| why.contains("did not open /notes"))
        .unwrap_or_else(|| panic!("{:#?}", o.not_assessed));
    assert!(why.contains("no sign-in was sent"), "{why}");
    assert!(why.contains("`seed`"), "{why}");
    assert!(o.verified.is_empty(), "{:#?}", o.verified);
}

#[test]
fn a_sign_in_form_beside_the_header_stops_the_run_and_says_which_to_take_out() {
    let u = users_with(
        "login = { method = \"POST\", path = \"/login\", form = { email = \"{user}\", password = \"{password}\" } }",
        HEADER,
    );
    let (o, app) = run_app(HeaderApp::new(), &u);
    assert!(app.asked.is_empty(), "{:?}", app.asked);
    assert!(
        o.not_assessed.iter().any(
            |(_, why)| why.contains("`login` is set") && why.contains("a run signs in one way")
        ),
        "{:#?}",
        o.not_assessed
    );
    assert!(o.verified.is_empty() && o.findings.is_empty());
}

#[test]
fn a_setting_the_run_did_not_use_is_named() {
    let u = users_with("logout = { method = \"POST\", path = \"/logout\" }", HEADER);
    let (o, app) = run_app(HeaderApp::new(), &u);
    assert_asked_as_both(&o, &app);
    assert!(
        o.steps
            .iter()
            .any(|s| s.starts_with("`logout` under `[stack.run.users]` was not used")),
        "{:#?}",
        o.steps
    );
    assert!(!app.asked.iter().any(|p| p == "/logout"), "{:?}", app.asked);
    // Nor is the page looked over for a link to it: signing out of such an app is the proxy's.
    assert!(
        found(&o, &SIGN_OUT_LINK).is_none(),
        "{:#?}",
        found(&o, &SIGN_OUT_LINK)
    );
    assert!(
        !o.not_assessed.iter().any(|(ids, _)| ids.contains("V7.4.4")),
        "{:#?}",
        o.not_assessed
    );
    assert!(
        !o.steps.iter().any(|s| s.contains("a way to reach /logout")),
        "{:#?}",
        o.steps
    );
}

#[test]
fn an_app_that_signs_people_in_itself_is_run_as_before() {
    // The other side of every test here: with no header named, nothing is left out on a proxy's account.
    let (o, _) = super::fake_app::run_seeded(
        super::fake_app::FakeApp::new(super::fake_app::Flaws::default()),
        &super::fake_app::users(),
    );
    assert!(
        !o.not_assessed
            .iter()
            .any(|(_, why)| why.contains("a proxy in front of it")),
        "{:#?}",
        o.not_assessed
    );
    assert!(
        !o.steps.iter().any(|s| s.contains("as the proxy would")),
        "{:#?}",
        o.steps
    );
    assert!(
        o.steps.iter().any(|s| s.starts_with("signed in as A (")),
        "{:#?}",
        o.steps
    );
}

#[test]
fn the_log_check_is_told_no_sign_in_was_sent_and_does_not_ask_for_a_sign_up() {
    let (o, _) = run_app(HeaderApp::new(), &users());
    // Setup: the run says so on its markers, and planted no sign-in.
    assert!(o.log_markers.signed_in_by_a_proxy);
    assert!(o.log_markers.failed_sign_in.is_none() && o.log_markers.successful_sign_in.is_none());
    let logged = crate::logs::evaluate(&o.log_markers, "GET /notes 401\nGET /notes 200\n");
    let why = logged
        .not_assessed
        .iter()
        .find(|(id, _)| id == "V16.3.1")
        .map(|(_, why)| why.as_str())
        .unwrap_or_else(|| panic!("{:#?}", logged.not_assessed));
    assert!(why.contains("no sign-in was sent to the app"), "{why}");
    assert!(!why.contains("`signup`"), "{why}");
    // An app that signs people in itself is still told what this needs.
    let own = crate::logs::evaluate(&crate::logs::Markers::default(), "GET /notes 200\n");
    assert!(
        own.not_assessed
            .iter()
            .any(|(id, why)| id == "V16.3.1" && why.contains("Without `signup`")),
        "{:#?}",
        own.not_assessed
    );
}
