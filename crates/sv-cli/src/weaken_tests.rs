//! `sv weaken` from the app's folder to what is said, with a stand-in for the container program that reads the copy it is
//! given, as a real start would.

use super::{Seen, Start, weaken};
use crate::exit;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use sv_check::junit::TestCase;
use sv_check::probes::ProbeRequest;
use sv_check::weaken::{Page, Tests};
use sv_frameworks::scratch::Scratch;
use sv_manifest::Manifest;
use sv_run::RunPlan;

const APP: &str = "@app.route('/a')\n@login_required\ndef a():\n    pass\n\n\n@app.route('/b')\n@login_required\ndef b():\n    pass\n\n\n@app.route('/c')\n@login_required\ndef c():\n    pass\n";

pub(super) fn app(name: &str, manifest: &str) -> Scratch {
    let dir = Scratch::new(format!("sv-weaken-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("app/.git")).unwrap();
    std::fs::write(dir.join("app/app.py"), APP).unwrap();
    std::fs::write(dir.join("app/.git/HEAD"), "ref: x\n").unwrap();
    std::fs::write(
        dir.join("app/stackvet.toml"),
        format!("[app]\nname = \"Notes\"\n\n[stack]\nlanguages = [\"python\"]\n\n[stack.run]\nimage = \"python:3.12-slim\"\nstart = \"python app.py\"\n{manifest}"),
    )
    .unwrap();
    dir
}

/// Every file under a folder, with what is in it.
fn all(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(all(&path));
            out.insert(path, Vec::new());
        } else {
            out.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    out
}

/// Answers from the code in the copy: a page whose function has no `@login_required` over it opens, and the test of `/a`
/// is the only one that fails for it.
pub(super) fn as_the_copy_says(
    plan: &RunPlan,
    asked: &[ProbeRequest],
) -> Result<Seen, super::NothingSeen> {
    let code = std::fs::read_to_string(plan.app_dir.join("app.py")).unwrap();
    let guarded = |page: &str| code.contains(&format!("@app.route('{page}')\n@login_required\n"));
    let noticed = !guarded("/a");
    let case = |name: &str, passed| TestCase {
        name: name.to_owned(),
        classname: String::new(),
        passed,
        skipped: false,
    };
    Ok(Seen {
        pages: asked
            .iter()
            .map(|q| {
                let page = if q.path != "/" && guarded(&q.path) {
                    Page::Refused
                } else {
                    Page::Opened
                };
                (q.path.clone(), page)
            })
            .collect(),
        no_record_shown: Default::default(),
        tests: Tests::new(
            i32::from(noticed),
            Some(&[case("a needs sign in", !noticed), case("adds", true)]),
        ),
    })
}

pub(super) fn weakened(dir: &Path, most: usize, start: &Start) -> (i32, String) {
    let app_dir = dir.join("app");
    let manifest = Manifest::load_in(&app_dir).unwrap().0;
    let mut said = String::new();
    let status = weaken(
        &manifest,
        &app_dir,
        &dir.join("kept"),
        most,
        start,
        &|_| panic!("asked as two people, with no test users"),
        &mut |l| {
            said.push_str(l);
            said.push('\n');
        },
    )
    .unwrap();
    (status, said)
}

#[test]
fn each_page_gets_its_answer_and_neither_the_app_nor_the_copy_is_left_changed() {
    let dir = app("each", "test = \"t\"\n");
    let before = all(&dir.join("app"));
    let copies = RefCell::new(Vec::new());
    let (status, said) = weakened(&dir, 5, &|plan, asked| {
        assert!(plan.only_given_questions);
        assert_ne!(plan.app_dir, dir.join("app"));
        assert!(!plan.app_dir.join(".git").exists());
        copies.borrow_mut().push(
            std::fs::read_to_string(plan.app_dir.join("app.py"))
                .unwrap()
                .matches("@login_required")
                .count(),
        );
        as_the_copy_says(plan, asked)
    });
    assert_eq!(status, exit::CLEAN, "{said}");
    // Twice as it is, and then with one check gone each time, never two: each was put back.
    assert_eq!(*copies.borrow(), [3, 3, 2, 2, 2]);
    assert!(said.contains("\n/a: a test failed.\n"), "{said}");
    assert!(
        said.contains("your test \"a needs sign in\" failed."),
        "{said}"
    );
    assert!(said.contains("\n/b: no test noticed.\n"), "{said}");
    assert!(
        said.contains("Taken out: `login_required` at app.py:8."),
        "{said}"
    );
    assert!(
        said.contains(
            "3 pages tried: a test failed for 1, no test noticed 2, and sv could not tell for 0."
        ),
        "{said}"
    );
    assert_eq!(all(&dir.join("app")), before, "the person's folder changed");
    assert!(all(&dir.join("kept")).is_empty(), "a copy was left");
}

#[test]
fn a_python_file_that_cannot_be_read_is_named() {
    let dir = app("unread", "test = \"t\"\n");
    std::fs::write(dir.join("app/odd.py"), b"x = 1\n\0\0\0\0\n").unwrap();
    let copy = super::Copy::of(&dir.join("app"), &dir.join("kept")).unwrap();
    let found = super::removable::find(&sv_scan::files::Listing::of(&copy.app), &[]);
    assert_eq!(
        found.unread,
        ["odd.py"],
        "the setup: a file that is not text"
    );
    drop(copy);
    let (_, said) = weakened(&dir, 5, &as_the_copy_says);
    assert!(
        said.contains("It could not read 1 file of code, and looked for no check there: odd.py."),
        "{said}"
    );
}

#[test]
fn a_check_it_saw_and_could_not_match_to_a_page_is_named_even_when_no_page_is_left() {
    let dir = app("no-page", "test = \"t\"\n");
    for old in std::fs::read_dir(dir.join("app")).unwrap() {
        let old = old.unwrap().path();
        if old.extension().is_some_and(|e| e == "py") {
            std::fs::remove_file(old).unwrap();
        }
    }
    let odd: String = (0..5)
        .map(|n| format!("class V{n}:\n    decorators = [login_required]\n"))
        .collect();
    std::fs::write(dir.join("app/odd.py"), odd).unwrap();
    let (code, said) = weakened(&dir, 5, &as_the_copy_says);
    assert_eq!(code, super::exit::NOT_ASSESSED, "{said}");
    assert!(
        said.contains(
            "It also saw 5 sign-in checks on code it could not match to a page's address, and tried none of them: \
             odd.py:2, odd.py:4, odd.py:6, and others."
        ),
        "{said}"
    );
}

#[test]
fn tests_that_do_not_pass_say_what_they_printed_last_and_never_a_key_in_it() {
    let dir = app("printed", "test = \"t\"\n");
    let key = ["AKIA", "Q7ZT", "X4MN", "8RWK", "2VBL"].concat();
    let long = "x".repeat(500);
    let printed = format!("collected\nmkdir: File exists\nsigned in with {key}\n{long}\n");
    let (status, said) = weakened(&dir, 5, &|plan, asked| {
        let mut seen = as_the_copy_says(plan, asked)?;
        seen.tests.exit_code = 1;
        seen.tests = seen.tests.that_printed(&printed);
        Ok(seen)
    });
    assert_eq!(status, super::exit::NOT_ASSESSED);
    assert!(
        said.contains("The last thing they printed:\n    mkdir: File exists\n    signed in with "),
        "{said}"
    );
    assert!(!said.contains(&key) && !said.contains(&key[4..]), "{said}");
    assert!(said.contains(&format!("\n    {}…", &long[..200])), "{said}");
}

#[test]
fn a_page_that_is_not_there_may_be_switched_off_and_one_for_a_form_says_so() {
    let dir = app("absent", "test = \"t\"\n");
    for (status, words) in [
        (
            404,
            "the app may have it switched off, or sv may have its address wrong",
        ),
        (
            405,
            "it takes no plain request, as an address for a form does not",
        ),
        (418, "no answer to go by"),
    ] {
        let (_, said) = weakened(&dir, 5, &|plan, asked| {
            let mut seen = as_the_copy_says(plan, asked)?;
            seen.pages.insert("/a".to_owned(), Page::Other(status));
            Ok(seen)
        });
        let line = said
            .lines()
            .find(|l| l.starts_with("  /a "))
            .unwrap_or_else(|| panic!("/a is not among those not tried: {said}"));
        assert!(line.contains(words), "{status}: {line}");
    }
}

#[test]
fn only_as_many_as_asked_for_are_tried_and_the_rest_are_said() {
    let dir = app("most", "test = \"t\"\n");
    let starts = RefCell::new(0);
    let (_, said) = weakened(&dir, 1, &|plan, asked| {
        *starts.borrow_mut() += 1;
        as_the_copy_says(plan, asked)
    });
    assert_eq!(*starts.borrow(), 3);
    assert!(
        said.contains("the first 1 of 3 pages (`--most 3` tries them all)"),
        "{said}"
    );
}

#[test]
fn no_tests_no_check_failing_tests_or_no_start_is_never_good_news() {
    let not_assessed = |name: &str, manifest: &str, code: &str, start: &Start, says: &str| {
        let dir = app(name, manifest);
        std::fs::write(dir.join("app/app.py"), code).unwrap();
        let (status, said) = weakened(&dir, 5, start);
        assert_eq!(status, exit::NOT_ASSESSED, "{name}: {said}");
        assert!(
            said.contains("Not assessed") && said.contains(says),
            "{name}: {said}"
        );
        assert!(!said.contains("no test noticed."), "{name}: {said}");
    };
    let never =
        |_: &RunPlan, _: &[ProbeRequest]| -> Result<Seen, super::NothingSeen> { panic!("started") };
    not_assessed("untested", "", APP, &never, "names no tests");
    not_assessed(
        "unguarded",
        "test = \"t\"\n",
        &APP.replace("@login_required\n", ""),
        &never,
        "found no sign-in check",
    );
    not_assessed(
        "down",
        "test = \"t\"\n",
        APP,
        &|_, _| Err("it never answered".to_owned().into()),
        "it never answered",
    );
    not_assessed(
        "failing",
        "test = \"t\"\n",
        APP,
        &|plan, asked| {
            let mut seen = as_the_copy_says(plan, asked)?;
            seen.tests.exit_code = 1;
            Ok(seen)
        },
        "do not pass on the app as it is",
    );
    not_assessed(
        "open",
        "test = \"t\"\n",
        APP,
        &|plan, asked| {
            let mut seen = as_the_copy_says(plan, asked)?;
            seen.pages.values_mut().for_each(|p| *p = Page::Opened);
            Ok(seen)
        },
        "it opened, with the check in place",
    );
}

#[test]
fn an_app_that_does_not_start_without_its_check_is_not_a_test_noticing() {
    let dir = app("breaks", "test = \"t\"\n");
    let (status, said) = weakened(&dir, 5, &|plan, asked| {
        let code = std::fs::read_to_string(plan.app_dir.join("app.py")).unwrap();
        if code.matches("@login_required").count() < 3 {
            return Err("it never answered".to_owned().into());
        }
        as_the_copy_says(plan, asked)
    });
    assert_eq!(status, exit::NOT_ASSESSED);
    assert_eq!(said.matches(": could not tell.\n").count(), 3, "{said}");
}

#[test]
fn an_app_whose_folder_holds_the_copies_is_refused() {
    let dir = app("inside", "test = \"t\"\n");
    let app_dir = dir.join("app");
    let manifest = Manifest::load_in(&app_dir).unwrap().0;
    let refused = weaken(
        &manifest,
        &app_dir,
        &app_dir.join("kept"),
        5,
        &as_the_copy_says,
        &|_| panic!("asked as two people, with no test users"),
        &mut |_| {},
    );
    assert!(
        refused
            .unwrap_err()
            .to_string()
            .contains("cannot be copied there")
    );
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_app_is_copied_as_a_link_and_nothing_is_written_through_it() {
    let dir = app("link", "test = \"t\"\n");
    std::fs::rename(dir.join("app/app.py"), dir.join("outside.py")).unwrap();
    std::os::unix::fs::symlink(dir.join("outside.py"), dir.join("app/app.py")).unwrap();
    let (status, _) = weakened(&dir, 5, &as_the_copy_says);
    assert_eq!(status, exit::NOT_ASSESSED);
    assert_eq!(
        std::fs::read_to_string(dir.join("outside.py")).unwrap(),
        APP
    );
    // And with the file found, as through a folder that is a link, it is still not one to write in.
    let copy = super::Copy::of(&dir.join("app"), &dir.join("kept")).unwrap();
    assert!(copy.app.join("app.py").is_symlink(), "the setup: a link");
    assert_eq!(copy.file("app.py"), None);
}
