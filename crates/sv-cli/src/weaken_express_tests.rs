//! `sv weaken` on an Express app, with a stand-in for the container program (backlog 1075, ADR-190).

use super::{Seen, weaken};
use crate::exit;
use std::cell::RefCell;
use sv_check::junit::TestCase;
use sv_check::weaken::{Page, Tests};
use sv_frameworks::scratch::Scratch;
use sv_manifest::Manifest;

const APP: &str = "const app = express();
app.get('/in', requireAuth, view);
app.use('/none', requireAuth);
app.use('/team', requireAuth);
app.get('/team/list', list);
app.get('/team/me', me);
";

/// The app is asked, and its tests run, from what the copy says. `down` stops it once `/in` has lost its check.
fn weakened(name: &str, down: bool, most: usize) -> (i32, String, Vec<Vec<String>>) {
    let dir = Scratch::new(format!("sv-weaken-express-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(dir.join("app/app.js"), APP).unwrap();
    std::fs::write(
        dir.join("app/stackvet.toml"),
        "[app]\nname = \"Team\"\n\n[stack]\nlanguages = [\"javascript\"]\n\n[stack.run]\nimage = \"node:24-alpine\"\n\
         start = \"node app.js\"\nhealth = \"/health\"\ntest = \"t\"\n",
    )
    .unwrap();
    let manifest = Manifest::load_in(&dir.join("app")).unwrap().0;
    let asked_for = RefCell::new(Vec::new());
    let mut said = String::new();
    let status = weaken(
        &manifest,
        &dir.join("app"),
        &dir.join("kept"),
        most,
        &|plan, asked| {
            let code = std::fs::read_to_string(plan.app_dir.join("app.js")).unwrap();
            let alone = code.contains("'/in', requireAuth");
            let team = code.contains("'/team', requireAuth");
            asked_for
                .borrow_mut()
                .push(asked.iter().map(|q| q.path.clone()).collect());
            let mut pages = std::collections::BTreeMap::new();
            for (n, question) in asked.iter().enumerate() {
                let page = match question.path.as_str() {
                    "/health" if n > 0 && down && !alone => Page::Silent,
                    "/in" if alone => Page::Refused,
                    "/team/list" | "/team/me" if team => Page::Refused,
                    "/team/me" => Page::Crashed,
                    _ => Page::Opened,
                };
                pages.insert(question.path.clone(), page);
            }
            let case = |name: &str, passed| TestCase {
                name: name.to_owned(),
                classname: String::new(),
                passed,
                skipped: false,
            };
            Ok(Seen {
                pages,
                no_record_shown: Default::default(),
                tests: Tests::new(
                    i32::from(!alone),
                    Some(&[case("in needs sign in", alone), case("adds", true)]),
                ),
            })
        },
        &|_| panic!("asked as two people, with no test users"),
        &mut |line| {
            said.push_str(line);
            said.push('\n');
        },
    )
    .unwrap();
    (status, said, asked_for.into_inner())
}

#[test]
fn a_group_is_tried_first_and_named_by_where_its_pages_are() {
    let (status, said, asked) = weakened("group", false, 5);
    assert_eq!(status, exit::CLEAN, "{said}");
    for part in [
        "sv found 1 sign-in check on a group of pages, and 1 page with a sign-in check of its own, that it can take out.",
        "1 is a check on a group of pages, none of which sv can ask for",
        "Now 2 checks, one at a time",
        "\nPages under /team: no test noticed.\n",
        "anybody could open 1 page (/team/list); 1 page crashed instead of asking for a sign-in (/team/me)",
        "Write a test that opens /team/list without signing in",
        "Taken out: `requireAuth` at app.js:4.",
        "\n/in: a test failed.\n",
        "2 checks tried: a test failed for 1, no test noticed 1, and sv could not tell for 0.",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(
        said.find("Pages under /team") < said.find("\n/in: "),
        "{said}"
    );
    // The health page first, and again when everything else has been asked.
    for start in &asked {
        assert_eq!(start.first(), start.last(), "{start:?}");
        assert_eq!(start.iter().filter(|p| *p == "/health").count(), 2);
    }
}

#[test]
fn an_app_that_stopped_after_the_page_opened_is_no_test_that_failed() {
    let (_, said, _) = weakened("down", true, 5);
    assert!(said.contains("\n/in: could not tell.\n"), "{said}");
    assert!(
        said.contains("the app stopped answering altogether"),
        "{said}"
    );
    assert!(said.contains("a test failed for 0"), "{said}");
}

#[test]
fn when_only_one_is_tried_it_is_the_one_on_a_group() {
    let (_, said, _) = weakened("one", false, 1);
    assert!(
        said.contains("Now the first 1 of 2 checks (`--most 2` tries them all)"),
        "{said}"
    );
    assert!(
        said.contains("\nPages under /team: ") && !said.contains("\n/in: "),
        "{said}"
    );
}
