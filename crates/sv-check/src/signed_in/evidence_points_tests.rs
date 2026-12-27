//! A finding's evidence is the requests it is about (backlog 0936 and 0937). "What StackVet saw" in the report
//! quotes those requests, so a finding that names other ones shows a reader the wrong answers, or none.

use super::fake_app::*;
use super::tests::with_signup;
use super::*;

/// The fake app, noting every request sent as (id, path), and serving any path in `without_sign_out` with the
/// sign-out form taken out of the page.
struct Watched {
    app: FakeApp,
    sent: Vec<(String, String)>,
    without_sign_out: Vec<&'static str>,
}

impl Watched {
    fn new(flaws: Flaws) -> Watched {
        Watched {
            app: FakeApp::new(flaws),
            sent: Vec::new(),
            without_sign_out: Vec::new(),
        }
    }

    fn note(&mut self, r: &ProbeRequest) {
        self.sent.push((r.id.clone(), r.path.clone()));
    }

    /// The paths the requests with these ids were sent to, and the setup: that each id was sent at all.
    fn paths_of(&self, ids: &[String]) -> Vec<&str> {
        ids.iter()
            .map(|id| {
                self.sent
                    .iter()
                    .find(|(sent, _)| sent == id)
                    .map(|(_, path)| path.as_str())
                    .unwrap_or_else(|| panic!("{id} is given as evidence and was never sent"))
            })
            .collect()
    }
}

impl Http for Watched {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.note(r);
        let mut answer = self.app.send(r)?;
        if self.without_sign_out.contains(&r.path.as_str()) && answer.body.contains("/logout") {
            answer.body = "your account".to_owned();
        }
        Some(answer)
    }
    fn send_together(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        for r in rs {
            self.note(r);
        }
        self.app.send_together(rs)
    }
    fn send_in_turn(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        for r in rs {
            self.note(r);
        }
        self.app.send_in_turn(rs)
    }
    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.app.mail(to, at_least)
    }
    fn now(&mut self) -> u64 {
        self.app.now()
    }
    fn wait(&mut self, seconds: u64) {
        self.app.wait(seconds);
    }
    fn model(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.app.model(r)
    }
    fn model_address(&mut self) -> Option<String> {
        self.app.model_address()
    }
}

/// A run with the seeded test users, as `run_against` makes one.
fn seeded(mut http: Watched, users: &UsersSection) -> (Outcome, Watched) {
    let acc = accounts();
    for account in [&acc.a, &acc.b] {
        http.app
            .users
            .insert(account.user.clone(), (account.password.clone(), false));
    }
    let admin = acc.admin.clone().unwrap();
    http.app.users.insert(admin.user, (admin.password, true));
    let o = run(&mut http, users, &acc, true, &Default::default());
    (o, http)
}

/// A run that signs its users up, as `run_signing_up` makes one.
fn signing_up(mut http: Watched) -> (Outcome, Watched) {
    let mut acc = accounts();
    acc.admin = None;
    acc.totp = None;
    let o = run(
        &mut http,
        &with_signup(),
        &acc,
        false,
        &super::tests::with_words(&["Acme Notes"]),
    );
    (o, http)
}

fn finding<'o>(o: &'o Outcome, rule: &Rule) -> &'o Finding {
    o.findings
        .iter()
        .find(|f| f.rule_id == rule.rule_id)
        .unwrap_or_else(|| panic!("no {}: {:#?}", rule.rule_id, o.steps))
}

#[test]
fn a_page_with_no_way_to_sign_out_is_what_its_finding_points_at() {
    // Two private pages: the first carries the sign-out form, the second does not.
    let mut users = users();
    users.private.push("/account?tab=2".into());
    let mut http = Watched::new(Flaws::default());
    http.without_sign_out = vec!["/account?tab=2"];
    let (o, http) = seeded(http, &users);
    let f = finding(&o, &SIGN_OUT_LINK);
    // The setup: the finding is about the second page alone.
    assert!(
        f.description.contains("/account?tab=2 carried no link"),
        "{}",
        f.description
    );
    assert_eq!(
        http.paths_of(&f.evidence),
        ["/account?tab=2"],
        "{:?}",
        f.evidence
    );
}

#[test]
fn with_no_page_carrying_one_the_finding_still_points_at_the_pages() {
    // Before, the evidence was the pages that had a link, so here it was empty.
    let (o, http) = seeded(
        Watched::new(Flaws {
            no_sign_out_link: true,
            ..Default::default()
        }),
        &users(),
    );
    let f = finding(&o, &SIGN_OUT_LINK);
    assert_eq!(http.paths_of(&f.evidence), ["/account"], "{:?}", f.evidence);
}

#[test]
fn a_sign_in_that_tells_accounts_apart_points_at_the_sign_ins_it_sent() {
    for flaws in [
        Flaws {
            signin_reveals_by_status: true,
            ..Default::default()
        },
        Flaws {
            signin_reveals_by_words: true,
            ..Default::default()
        },
    ] {
        // With no sign-up in stackvet.toml, and with one: before, both pointed at sign-up requests, which the
        // first never sent.
        for (o, http) in [
            seeded(Watched::new(flaws), &users()),
            signing_up(Watched::new(flaws)),
        ] {
            let f = finding(&o, &SIGNIN_REVEALS_ACCOUNT);
            assert_eq!(f.evidence, ["reveal-1", "reveal-2", "reveal-nobody"]);
            assert_eq!(http.paths_of(&f.evidence), ["/login"; 3]);
        }
    }
}

#[test]
fn a_reset_that_tells_accounts_apart_points_at_the_reset_requests_it_sent() {
    for flaws in [
        Flaws {
            reset_reveals_by_status: true,
            ..Default::default()
        },
        Flaws {
            reset_reveals_by_words: true,
            ..Default::default()
        },
    ] {
        let (o, http) = seeded(Watched::new(flaws), &users());
        let f = finding(&o, &RESET_REVEALS_ACCOUNT);
        assert_eq!(
            f.evidence,
            ["reset-request-1", "reset-request-2", "reset-request-nobody"]
        );
        let paths = http.paths_of(&f.evidence);
        assert!(paths.iter().all(|p| *p == paths[0]), "{paths:?}");
        // No sign-up is in this stackvet.toml, so nothing a sign-up would send is pointed at.
        assert!(
            !http
                .sent
                .iter()
                .any(|(id, _)| id.starts_with("signup-reveal")),
            "the setup: no sign-up was sent"
        );
    }
}

#[test]
fn a_sign_up_that_tells_accounts_apart_still_points_at_the_sign_ups() {
    for flaws in [
        Flaws {
            signup_reveals_by_status: true,
            ..Default::default()
        },
        Flaws {
            signup_reveals_by_words: true,
            ..Default::default()
        },
    ] {
        let (o, http) = signing_up(Watched::new(flaws));
        let f = finding(&o, &SIGNUP_REVEALS_ACCOUNT);
        assert_eq!(
            f.evidence,
            [
                "signup-reveal-made",
                "signup-reveal-1",
                "signup-reveal-2",
                "signup-reveal-nobody"
            ]
        );
        assert_eq!(http.paths_of(&f.evidence), ["/signup"; 4]);
    }
}
