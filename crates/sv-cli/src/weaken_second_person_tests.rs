//! What `sv weaken` says of a page a second person could open too, with nothing taken out (ADR-196, step one).

use super::{NothingSeen, weaken};
use crate::exit;
use std::cell::{Cell, RefCell};
use sv_check::signed_in::second_person::Shown;
use sv_frameworks::scratch::Scratch;
use sv_manifest::Manifest;
use sv_run::RunPlan;

const APP: &str = "\
@app.route('/note/<int:id>')
@login_required
def note(id):
    pass


@app.route('/order/<code>')
def order(code):
    pass
";

const USERS: &str = "records = [\"/note/1\", \"/order/{seed:ORDER}\"]\n[stack.run.users]\nseed = \"python seed.py\"\n\
                     private = [\"/home\"]\nlogin = { path = \"/login\", form = { email = \"{user}\" } }\n";

type Answers<'a> = &'a dyn Fn(&RunPlan) -> Result<Vec<Shown>, String>;

/// What is said, the status, and how many starts ran the tests.
fn said(name: &str, code: &str, run: &str, as_two: Answers) -> (String, i32, usize) {
    let dir = Scratch::new(format!("sv-weaken-second-{name}-{}", std::process::id()));
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), code).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        format!(
            "manifest-version = 1\n[app]\nname = \"N\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
             image = \"python:3.12-slim\"\nstart = \"s\"\ntest = \"t\"\n{run}"
        ),
    )
    .unwrap();
    let manifest = Manifest::load_in(&app).unwrap().0;
    let starts = Cell::new(0);
    let mut said = String::new();
    let status = weaken(
        &manifest,
        &app,
        &dir.join("kept"),
        5,
        &|plan, _| {
            assert!(
                plan.test.is_some(),
                "the tests are back for the starts after"
            );
            assert!(
                plan.as_two_people.is_empty(),
                "nobody signs in beside the tests"
            );
            starts.set(starts.get() + 1);
            Err(NothingSeen::Other(
                "the tests are not what is tried here".to_owned(),
            ))
        },
        as_two,
        &mut |line| {
            said.push_str(line);
            said.push('\n');
        },
    )
    .unwrap();
    (said, status, starts.get())
}

#[test]
fn both_pages_are_asked_for_in_a_start_that_runs_no_test() {
    let asked = RefCell::new(Vec::new());
    let (said, _, starts) = said("asked", APP, USERS, &|plan| {
        assert!(plan.only_given_questions && plan.test.is_none());
        assert_eq!(plan.setup.as_deref(), Some("python seed.py"));
        for page in &plan.as_two_people {
            asked
                .borrow_mut()
                .push((page.address.clone(), page.made_up.clone()));
        }
        Ok(vec![Shown::TurnedAway, Shown::Same])
    });
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        asked.into_inner(),
        [
            pair("/note/1", "/note/987654"),
            pair("/order/{seed:ORDER}", "/order/{made-up:ORDER}")
        ]
    );
    assert_eq!(starts, 1);
    assert!(
        said.contains("A second person could open 1 page too, and was shown what its owner is shown:\n    /order/<code>\n")
            && said.contains("Is it meant to be shared?")
            && said.contains("This is a question and not a fault found")
            && said.contains("The second person was turned away, and the owner was not: /note/1.")
            && !said.split("sv found").next().unwrap().contains("{seed:"),
        "{said}"
    );
    assert_eq!(said.matches("is not changed").count(), 1, "{said}");
}

#[test]
fn a_page_it_cannot_tell_of_is_never_asked_about_as_open() {
    for (shown, words) in [
        (
            Shown::Otherwise,
            "was not the same page as its owner is shown",
        ),
        (Shown::Anybody, "Opened for somebody not signed in too"),
        (
            Shown::NotToTheOwner,
            "the first test user was not shown a record there either",
        ),
        (Shown::NoAnswer, "There was no answer to go by"),
        (Shown::TurnedAway, "The second person was turned away"),
    ] {
        let (said, ..) = said("tell", APP, USERS, &|_| Ok(vec![shown; 2]));
        assert!(said.contains(words), "{shown:?}: {said}");
        assert!(!said.contains("meant to be shared?"), "{shown:?}: {said}");
    }
}

#[test]
fn a_page_with_no_check_to_take_out_is_asked_about_all_the_same() {
    let only_open = "@app.route('/order/<code>')\ndef order(code):\n    pass\n";
    let (said, status, starts) = said("bare", only_open, USERS, &|_| Ok(vec![Shown::Same]));
    assert!(
        said.contains("A second person could open 1 page too, and was shown what its owner is shown:\n    /order/<code>\n"),
        "{said}"
    );
    assert!(
        said.contains("Not assessed: sv found no sign-in check"),
        "{said}"
    );
    assert_eq!((status, starts), (exit::NOT_ASSESSED, 0));
}

#[test]
fn with_no_test_users_nothing_more_is_started_and_one_line_says_what_is_missing() {
    let (said, _, starts) = said(
        "nobody",
        APP,
        "seed = \"python seed.py\"\nrecords = [\"/note/1\"]\n",
        &|_| panic!("asked"),
    );
    assert_eq!(starts, 1);
    assert!(
        said.contains(
            "Not asked: whether a second person could open 1 page about somebody else's record. stackvet.toml names no \
             test users"
        ),
        "{said}"
    );
}

#[test]
fn why_it_could_not_be_asked_is_said_and_the_rest_goes_on() {
    let (said, _, starts) = said("why", APP, USERS, &|_| {
        Err("the second test user is out".to_owned())
    });
    assert!(
        said.contains("sv could not tell: the second test user is out."),
        "{said}"
    );
    assert!(!said.contains("turned away"), "{said}");
    assert_eq!(starts, 1);
}
