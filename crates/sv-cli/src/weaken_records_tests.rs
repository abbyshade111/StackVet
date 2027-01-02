//! `records` in `sv weaken` (backlog 1089, ADR-192): what is asked, what is said when a line is missing or wrong, and what
//! the answers come to.

use super::{MADE_UP, WHOLE_ID, no_record_shown, questions, weaken};
use crate::exit;
use std::cell::RefCell;
use std::path::Path;
use sv_check::probes::{ProbeRequest, ProbeResponse};
use sv_check::route_guards::removable::{in_files, records::Record};
use sv_check::weaken::{Page, Seen, Tests};
use sv_frameworks::scratch::Scratch;
use sv_manifest::Manifest;

const APP: &str = "\
@app.route('/all')
@login_required
def all():
    pass


@app.route('/note/<int:id>/edit')
@login_required
def edit(id):
    pass


@app.route('/order/<uuid:code>')
@login_required
def order(code):
    pass
";

/// What is said, the status, and the setup step and the addresses of each start.
type Went = (i32, String, Vec<(Option<String>, Vec<String>)>);

/// With a stand-in for the container program that turns everybody away.
fn weakened(name: &str, manifest: &str) -> Went {
    weakened_app(name, APP, manifest)
}

fn weakened_app(name: &str, code: &str, manifest: &str) -> Went {
    started(name, code, manifest, &|_| Page::Refused, &[])
}

/// With each page answered as `answer` says, and `no_record_shown` for the pages that showed none.
fn started(
    name: &str,
    code: &str,
    manifest: &str,
    answer: &dyn Fn(&str) -> Page,
    no_record_shown: &[&str],
) -> Went {
    let dir = Scratch::new(format!("sv-weaken-records-{name}-{}", std::process::id()));
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), code).unwrap();
    let text = format!(
        "[app]\nname = \"Notes\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
         image = \"python:3.12-slim\"\nstart = \"python app.py\"\ntest = \"t\"\n{manifest}"
    );
    let manifest = Manifest::parse(&text, Path::new("stackvet.toml")).unwrap();
    let starts = RefCell::new(Vec::new());
    let mut said = String::new();
    let status = weaken(
        &manifest,
        &app,
        &dir.join("kept"),
        5,
        &|plan, asked| {
            starts.borrow_mut().push((
                plan.setup.clone(),
                asked.iter().map(|q| q.path.clone()).collect(),
            ));
            Ok(Seen {
                pages: asked
                    .iter()
                    .map(|q| (q.path.clone(), answer(&q.path)))
                    .collect(),
                no_record_shown: no_record_shown.iter().map(|a| (*a).to_owned()).collect(),
                tests: Tests::new(0, None),
            })
        },
        &|_| panic!("asked as two people, with no test users"),
        &mut |line| {
            said.push_str(line);
            said.push('\n');
        },
    )
    .unwrap();
    (status, said, starts.into_inner())
}

#[test]
fn the_setup_step_goes_with_every_start_and_the_made_up_records_are_asked_for_last() {
    let (_, said, starts) = weakened(
        "every",
        "seed = \"python seed.py\"\nrecords = [\"/note/1\", \"/order/{seed:ORDER}\"]\n",
    );
    assert_eq!(
        starts.len(),
        5,
        "twice as it is, and once for each page: {said}"
    );
    for (setup, asked) in &starts {
        assert_eq!(setup.as_deref(), Some("python seed.py"));
        assert_eq!(
            asked[1..],
            [
                "/all",
                "/note/1/edit",
                "/order/{seed:ORDER}",
                "/note/987654/edit",
                "/order/{made-up:ORDER}",
                "/note/987654/edit",
                "/order/{made-up:ORDER}",
                // The health page once more, to see that the app is still there.
                "/",
            ]
        );
    }
    assert!(!said.contains("Ask your AI coding tool"), "{said}");
    assert!(
        said.contains("\n/order/<uuid:code>: ") && !said.contains("{seed:"),
        "{said}"
    );
}

#[test]
fn with_no_records_a_start_is_what_it_was_and_the_lines_to_add_are_said() {
    let (_, said, starts) = weakened("none", "seed = \"python seed.py\"\n");
    assert_eq!(starts.len(), 3, "{said}");
    for (setup, asked) in &starts {
        assert_eq!(
            (setup, &asked[1..]),
            (&None, &["/all".to_owned(), "/".to_owned()][..])
        );
    }
    assert!(
        said.contains("Ask your AI coding tool: \"In stackvet.toml, add to `records`")
            && said.contains("for each of these: /note/<int:id>, /order/<uuid:code>."),
        "{said}"
    );
}

#[test]
fn a_line_that_cannot_be_used_stops_it_before_anything_starts() {
    for (name, manifest, why) in [
        (
            "host",
            "records = [\"//elsewhere.example/1\"]\n",
            "which is not an address sv can ask for",
        ),
        (
            "unseeded",
            "records = [\"/order/{seed:ORDER}\"]\n",
            "cites `{seed:ORDER}`, and no `seed` is set",
        ),
    ] {
        let (status, said, starts) = weakened(name, manifest);
        assert_eq!(status, exit::NOT_ASSESSED);
        assert!(starts.is_empty() && said.contains(why), "{said}");
    }
    let (_, said, _) = weakened("unused", "records = [\"/notes/1\"]\n");
    assert!(
        said.contains("No page with a sign-in check begins like /notes/1 in `records`."),
        "{said}"
    );
}

fn asked() -> Vec<ProbeRequest> {
    let records = [Record::read("/order/{seed:ORDER}").unwrap()];
    let found = in_files(&[("app.py".to_owned(), APP.to_owned())], &records);
    questions("/", &found.checks)
}

#[test]
fn only_the_pages_about_a_record_are_kept_whole() {
    for question in asked() {
        assert_eq!(
            question.id.starts_with(WHOLE_ID),
            question.path.starts_with("/order/"),
            "{question:?}"
        );
    }
}

#[test]
fn an_answer_is_read_beside_the_one_for_a_record_that_is_not_there() {
    let code = "0f9e8d7c-6b5a-4f3e-9d2c-1b0a9f8e7d6c";
    let went = |body: &dyn Fn(bool) -> String| {
        let asked = asked();
        let answers = asked
            .iter()
            .map(|q| ProbeResponse {
                id: q.id.clone(),
                status: 200,
                headers: Vec::new(),
                body: body(!q.id.contains(MADE_UP)),
            })
            .collect();
        let mut outcome = crate::named_routes_tests::outcome(answers);
        outcome.setup_values = [("ORDER".to_owned(), code.to_owned())].into();
        no_record_shown(&outcome, &asked)
            .into_iter()
            .collect::<Vec<_>>()
    };
    let other = sv_check::route_guards::removable::records::made_up(code);
    // The page names the code it was asked for and shows nothing else, so the code itself is left out.
    let same = went(&|real| format!("No order {}", if real { code } else { &other }));
    assert_eq!(same, ["/order/{seed:ORDER}"]);
    let shown = went(&|real| if real { "Two loaves" } else { "No order" }.to_owned());
    assert!(shown.is_empty(), "{shown:?}");
}

#[test]
fn only_the_apps_own_pages_are_counted_and_what_the_setup_step_printed_is_not_said() {
    let asked = asked();
    let answers = asked
        .iter()
        .map(|q| ProbeResponse {
            id: q.id.clone(),
            status: 302,
            headers: Vec::new(),
            body: String::new(),
        })
        .collect();
    let mut outcome = crate::named_routes_tests::outcome(answers);
    let code = "0f9e8d7c-6b5a-4f3e-9d2c-1b0a9f8e7d6c";
    outcome.setup_values = [("ORDER".to_owned(), code.to_owned())].into();
    outcome.tests = Some(sv_run::TestResult {
        exit_code: 1,
        output: format!("could not open /order/{code}\n"),
        report: None,
        report_note: None,
        report_empty: false,
        stopped_after: None,
        database_lost: None,
        not_started: None,
    });
    let seen = super::seen(&outcome, &asked).unwrap();
    let pages: Vec<&str> = seen.pages.keys().map(String::as_str).collect();
    assert_eq!(pages, ["/", "/all", "/order/{seed:ORDER}"]);
    assert_eq!(
        seen.tests.last_lines,
        ["could not open /order/[a value the seed printed]"]
    );
}

#[test]
fn a_page_past_the_most_asked_for_is_said_to_have_been_left_out() {
    let many: String = (0..=super::MOST_ASKED)
        .map(|n| format!("@app.route('/p{n}')\n@login_required\ndef p{n}():\n    pass\n\n\n"))
        .collect();
    let found = in_files(&[("app.py".to_owned(), many.clone())], &[]);
    assert_eq!(found.checks.len(), super::MOST_ASKED + 1, "the setup");
    // The health page is asked for first and last.
    assert_eq!(questions("/", &found.checks).len(), super::MOST_ASKED + 2);
    let (_, said, _) = weakened_app("many", &many, "");
    let last = format!("/p{} (", super::MOST_ASKED);
    assert!(
        said.lines()
            .any(|l| l.contains(&last) && l.contains("never asked for")),
        "{said}"
    );
}

#[test]
fn a_page_that_opens_with_its_check_in_place_is_a_matter_to_look_at_only_when_it_shows_a_record() {
    let went = |shows_nothing: bool| {
        started(
            "opens",
            APP,
            "records = [\"/note/1\"]\n",
            &|address| {
                if address == "/note/1/edit" {
                    Page::Opened
                } else {
                    Page::Refused
                }
            },
            if shows_nothing {
                &["/note/1/edit"]
            } else {
                &[]
            },
        )
        .1
    };
    let (gone, there) = (went(true), went(false));
    let look = "look at this one";
    assert!(there.contains(look), "{there}");
    assert!(
        !gone.contains(look) && gone.contains("this one may not be there"),
        "{gone}"
    );
}
