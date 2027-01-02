//! A page about one record, asked for as two people (ADR-196), on an app made for it: one that shares, one that does not,
//! and those made to look shared, or safe, that are not.

use super::*;
use sv_manifest::RequestTemplate;

type Answer = (u16, String);

/// Its pages are `view(path, who, nth)`, for who is asking and how many requests the app has had.
struct App<'a> {
    view: &'a dyn Fn(&str, Option<&str>, usize) -> Answer,
    /// The account that cannot sign in.
    refuses: Option<&'a str>,
    /// After so many requests, nobody is the second person any more.
    forgets_b_after: usize,
    asked: Vec<(String, Option<String>)>,
}

impl Http for App<'_> {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        let cookie = request
            .headers
            .iter()
            .find(|(name, _)| name == "Cookie")
            .and_then(|(_, value)| value.strip_prefix("who="))
            .map(str::to_owned);
        let who = cookie.filter(|who| who != "b" || self.asked.len() < self.forgets_b_after);
        self.asked.push((request.path.clone(), who.clone()));
        let mut headers = Vec::new();
        let (status, body) = match request.path.as_str() {
            "/login" if request.method == "POST" => {
                let body = request.body.clone().unwrap_or_default();
                let body = String::from_utf8_lossy(&body);
                let who = if body.contains("ann") { "a" } else { "b" };
                if self.refuses != Some(who) {
                    headers.push(("set-cookie".to_owned(), format!("who={who}")));
                }
                // A failed sign-in that says nothing of it, as many do.
                (200, String::new())
            }
            "/login" => (200, String::new()),
            "/home" if who.is_none() => (302, String::new()),
            "/home" => (200, "home".to_owned()),
            path => (self.view)(path, who.as_deref(), self.asked.len()),
        };
        Some(ProbeResponse {
            id: request.id.clone(),
            status,
            headers,
            body,
        })
    }
}

fn users() -> UsersSection {
    UsersSection {
        seed: Some("python seed.py".to_owned()),
        login: Some(RequestTemplate {
            method: "POST".to_owned(),
            path: "/login".to_owned(),
            form: [("email".to_owned(), "{user}".to_owned())].into(),
            ..Default::default()
        }),
        private: vec!["/home".to_owned()],
        ..Default::default()
    }
}

fn accounts() -> Accounts {
    let account = |user: &str| Account {
        user: user.to_owned(),
        password: String::new(),
    };
    Accounts {
        a: account("ann@example.test"),
        b: account("bob@example.test"),
        admin: None,
        spare: String::new(),
        totp: None,
        admin_totp_secret: None,
        seed_values: Default::default(),
    }
}

fn at(address: &str) -> AtRecord {
    AtRecord {
        address: address.to_owned(),
        made_up: address.replace('1', "987654"),
    }
}

fn app<'a>(view: &'a dyn Fn(&str, Option<&str>, usize) -> Answer) -> App<'a> {
    App {
        view,
        refuses: None,
        forgets_b_after: usize::MAX,
        asked: Vec::new(),
    }
}

fn asked(view: &dyn Fn(&str, Option<&str>, usize) -> Answer) -> Shown {
    ask(&mut app(view), &users(), &accounts(), &[at("/note/1")]).unwrap()[0]
}

fn name(who: &str) -> &'static str {
    if who == "a" { "ann" } else { "bob" }
}

fn ok(body: impl Into<String>) -> Answer {
    (200, body.into())
}

fn no(status: u16) -> Answer {
    (status, String::new())
}

#[test]
fn a_record_shown_to_both_is_said_to_be_and_one_kept_from_the_second_is_not() {
    // With each person's own name, and a code that is new at every request.
    let page = |who: &str, n: usize| {
        let name = name(who);
        ok(format!(
            "<p>{name}@example.test, hello {name}</p><input value=\"{n:08}\"><p>it rained</p>"
        ))
    };
    let shared = asked(&|path, who, n| match (path, who) {
        ("/note/1", Some(who)) => page(who, n),
        ("/note/1", None) => no(302),
        _ => no(404),
    });
    assert_eq!(shared, Shown::Same);
    for status in [302, 403, 404] {
        let kept = asked(&|path, who, n| match (path, who) {
            ("/note/1", Some("a")) => page("a", n),
            _ => no(status),
        });
        assert_eq!(kept, Shown::TurnedAway, "{status}");
    }
}

#[test]
fn a_page_anybody_can_open_is_not_called_open_to_a_second_person() {
    let shown = asked(&|path, _, _| {
        if path == "/note/1" {
            ok("it rained")
        } else {
            no(404)
        }
    });
    assert_eq!(shown, Shown::Anybody);
}

#[test]
fn a_page_that_shows_each_person_their_own_whatever_the_address_says_is_not_called_open() {
    let own = |who: &str| {
        ok(format!(
            "<h1>Notes</h1><p>{}</p>",
            if who == "a" { "it rained" } else { "it snowed" }
        ))
    };
    // Whatever the address, so that a made-up record reads the same.
    assert_eq!(
        asked(&|_, who, _| who.map_or(no(302), own)),
        Shown::NotToTheOwner
    );
    // Only for a record that is there, so that it does not.
    let checked = asked(&|path, who, _| match who {
        Some(who) if path == "/note/1" => own(who),
        Some(_) => no(404),
        None => no(302),
    });
    assert_eq!(checked, Shown::Otherwise);
    // And when what each is shown is new every time, so that no two are alike anyhow.
    let new_each_time = asked(&|path, who, n| match who {
        Some("a") if path == "/note/1" => ok(format!("<h1>Notes</h1><p>rained-{n}</p>")),
        Some(_) if path == "/note/1" => ok(format!("<h1>Notes</h1><p>nothing-here-{n}</p>")),
        Some(_) => no(404),
        None => no(302),
    });
    assert_eq!(new_each_time, Shown::Otherwise);
}

#[test]
fn what_both_are_shown_must_be_more_than_any_page_has() {
    // The owner's record is new at every request, and the second person gets the frame of the page and another word.
    let shown = asked(&|path, who, n| match who {
        Some("a") if path == "/note/1" => ok(format!("<h1>Notes</h1><p>{n:04}</p>")),
        Some(_) if path == "/note/1" => ok("<h1>Notes</h1><p>none</p>"),
        Some(_) => ok("<h1>Notes</h1><p>gone</p><p></p>"),
        None => no(302),
    });
    assert_eq!(shown, Shown::Otherwise);
}

#[test]
fn a_second_person_whose_sign_in_fails_ends_it() {
    let view = |path: &str, who: Option<&str>, _: usize| match who {
        Some("a") if path == "/note/1" => ok("it rained"),
        _ => no(302),
    };
    for (who, named) in [("b", "second"), ("a", "first")] {
        let mut app = App {
            refuses: Some(who),
            ..app(&view)
        };
        let why = ask(&mut app, &users(), &accounts(), &[at("/note/1")]).unwrap_err();
        assert!(
            why.contains(&format!("the {named} test user could not be signed in")),
            "{why}"
        );
        assert!(!app.asked.iter().any(|(path, _)| path == "/note/1"));
    }
}

#[test]
fn a_second_person_signed_out_halfway_ends_it() {
    let view = |path: &str, who: Option<&str>, _: usize| match who {
        Some(_) if path == "/note/1" => ok("it rained"),
        _ => no(302),
    };
    let mut app = App {
        forgets_b_after: 8,
        ..app(&view)
    };
    let why = ask(&mut app, &users(), &accounts(), &[at("/note/1")]).unwrap_err();
    assert!(why.contains("no longer signed in at the end"), "{why}");
    let as_b = |path: &str| {
        app.asked
            .iter()
            .any(|(p, who)| p == path && who.as_deref() == Some("b"))
    };
    assert!(
        as_b("/home"),
        "the setup: the second person was signed in at first"
    );
}

#[test]
fn a_private_page_a_stranger_can_open_shows_nobody_signed_in() {
    let view = |_: &str, _: Option<&str>, _: usize| ok("it rained");
    let users = UsersSection {
        private: vec!["/about".to_owned()],
        ..users()
    };
    let why = ask(&mut app(&view), &users, &accounts(), &[at("/note/1")]).unwrap_err();
    assert!(
        why.contains("opens for somebody not signed in too"),
        "{why}"
    );
}

#[test]
fn a_record_that_opening_it_deletes_is_not_said_to_be_kept_from_the_second_person() {
    // The first to ask gets it. The owner asks first, and it is gone for everybody after.
    let gone = std::cell::Cell::new(false);
    let shown = asked(&|path, who, _| match who {
        Some(_) if path == "/note/1" && !gone.replace(true) => ok("it rained"),
        Some(_) => no(404),
        None => no(302),
    });
    assert_eq!(shown, Shown::NotToTheOwner);
}

#[test]
fn an_address_that_takes_something_away_is_asked_for_last_and_answers_keep_their_order() {
    let gone = std::cell::Cell::new(false);
    let view = |path: &str, who: Option<&str>, _: usize| match (path, who) {
        (_, None) => no(302),
        ("/note/1/delete", Some("a")) => {
            gone.set(true);
            no(302)
        }
        ("/note/1", Some("a")) if !gone.get() => ok("it rained"),
        _ => no(404),
    };
    let pages = [at("/note/1/delete"), at("/note/1")];
    assert_eq!(
        ask(&mut app(&view), &users(), &accounts(), &pages).unwrap(),
        [Shown::NotToTheOwner, Shown::TurnedAway]
    );
}

#[test]
fn a_crash_or_a_page_with_a_password_box_is_not_the_second_person_turned_away() {
    let for_b = |answer: fn() -> Answer| {
        asked(&move |path, who, _| match who {
            Some("a") if path == "/note/1" => ok("it rained"),
            Some(_) if path == "/note/1" => answer(),
            _ => no(404),
        })
    };
    assert_eq!(for_b(|| no(500)), Shown::NoAnswer);
    assert_eq!(for_b(|| no(429)), Shown::NoAnswer);
    assert_eq!(
        for_b(|| ok("it rained <input type=\"password\">")),
        Shown::Otherwise
    );
}

#[test]
fn a_stranger_who_got_no_answer_leaves_half_the_question_open() {
    let shown = asked(&|path, who, _| match who {
        Some(_) if path == "/note/1" => ok("it rained"),
        Some(_) => no(404),
        None => no(500),
    });
    assert_eq!(shown, Shown::NoAnswer);
}

#[test]
fn what_is_missing_from_the_settings_is_named_and_two_people_with_one_name_are_refused() {
    assert!(missing(Some(&users())).is_none());
    for (users, named) in [
        (None, "[stack.run.users]"),
        (
            Some(UsersSection {
                login: None,
                ..users()
            }),
            "`login`",
        ),
        (
            Some(UsersSection {
                seed: None,
                ..users()
            }),
            "`signup`",
        ),
        (
            Some(UsersSection {
                private: Vec::new(),
                ..users()
            }),
            "`private`",
        ),
    ] {
        assert!(
            missing(users.as_ref()).is_some_and(|why| why.contains(named)),
            "{named}"
        );
    }
    let one = Accounts {
        b: accounts().a,
        ..accounts()
    };
    let view = |_: &str, _: Option<&str>, _: usize| no(404);
    let why = ask(&mut app(&view), &users(), &one, &[at("/note/1")]).unwrap_err();
    assert!(why.contains("one name"), "{why}");
}

#[test]
fn a_record_not_there_yet_when_the_second_person_asked_is_not_said_to_be_kept_from_them() {
    // There for everybody once three have asked: the owner sees it only the second time.
    let asked_for = std::cell::Cell::new(0);
    let shown = asked(&|path, who, _| match who {
        None => no(302),
        Some(_) if path == "/note/1" => {
            asked_for.set(asked_for.get() + 1);
            if asked_for.get() > 2 {
                ok("it rained")
            } else {
                no(404)
            }
        }
        Some(_) => no(404),
    });
    assert_eq!(
        asked_for.get(),
        3,
        "the setup: the owner, the second, and the owner"
    );
    assert_eq!(shown, Shown::NotToTheOwner);
}
