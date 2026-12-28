//! The pages meant for everybody, confirmed by the app's owner in `sv review` (backlog 1003; ADR-176), and what counts then.

use super::super::tests::{HEAD, Scratch, with_app};
use super::*;

const USERS: &str = "\n[stack.run]\nstart = \"python app.py\"\n[stack.run.users]\nprivate = [\"/account\"]\n\
                     public = [\"/prices\", \"/blog/hello\"]\n";

const CODE: &str = "@app.route(\"/prices\")\ndef prices():\n    pass\n\n@app.route(\"/blog/<slug>\")\n\
                    @login_required\ndef post(slug):\n    pass\n";

fn scratch(name: &str) -> Scratch {
    let s = Scratch::new(name);
    with_app(&s, &format!("{HEAD}{USERS}"));
    std::fs::write(s.app().join("site.py"), CODE).unwrap();
    s
}

fn manifest(s: &Scratch) -> sv_manifest::Manifest {
    sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap()
}

fn confirmed(s: &Scratch) -> Vec<String> {
    public_word::confirmed(&manifest(s), &s.checker())
}

/// stackvet.toml with `from` changed to `to`, as someone editing it would.
fn edit(s: &Scratch, from: &str, to: &str) {
    let text = s.manifest();
    assert_eq!(
        text.matches(from).count(),
        1,
        "the setup: {from:?} in\n{text}"
    );
    std::fs::write(s.app().join("stackvet.toml"), text.replacen(from, to, 1)).unwrap();
}

#[test]
fn the_owner_is_shown_what_each_page_stands_for_and_confirms_the_list() {
    let s = scratch("public");
    assert!(confirmed(&s).is_empty());
    // The level's answers are left as they are (Enter); someone who is not the owner is refused, and the owner confirms.
    let (result, out) = s.run("\nai-tool\nowner\n");
    result.unwrap();
    assert!(out.contains("GET /prices, in site.py line 1\n"), "{out}");
    let (_, post) = out.split_once("  /blog/hello\n").expect("the second page");
    assert!(
        post.starts_with("    GET /blog/<slug>, in site.py line 5\n    LOOK FIRST: the code checks who may use this one: login_required"),
        "{post}"
    );
    assert!(
        out.contains("Only the app's owner knows who each page is for"),
        "{out}"
    );
    let entry = manifest(&s).public_review.expect("written");
    assert_eq!((entry.by.as_str(), entry.pages.len()), ("owner", 2));
    assert_eq!(confirmed(&s), ["/prices", "/blog/hello"]);
    // Nothing of it is asked a second time.
    let (result, out) = s.run("");
    result.unwrap();
    assert!(!out.contains("anybody may see these pages"), "{out}");
}

#[test]
fn a_page_added_later_is_not_covered_and_one_taken_off_no_longer_counts() {
    let s = scratch("public-changed");
    s.run("\nowner\n").0.unwrap();
    assert_eq!(confirmed(&s).len(), 2, "the setup: both confirmed");
    edit(
        &s,
        "public = [\"/prices\", \"/blog/hello\"]",
        "public = [\"/prices\", \"/export\"]",
    );
    assert_eq!(confirmed(&s), ["/prices"]);
    // Asked about again, and what was signed can still be found and taken back meanwhile.
    let (result, out) = s.run_signed("\n");
    result.unwrap();
    assert!(
        out.contains("These pages are meant for everybody, signed in or not: /prices."),
        "{out}"
    );
    let (result, out) = s.run("\nowner\n");
    result.unwrap();
    assert!(
        out.contains("no route sv read in the code serves it"),
        "{out}"
    );
    assert_eq!(confirmed(&s), ["/prices", "/export"]);
    // Called private as well, a page is not one for everybody, whatever was signed.
    edit(
        &s,
        "private = [\"/account\"]",
        "private = [\"/account\", \"/export\"]",
    );
    assert_eq!(confirmed(&s), ["/prices"]);
}

/// What an AI coding tool could write itself: the entry, with a seal it made up, or one that was given for another list.
#[test]
fn a_confirmation_nobody_gave_counts_for_nothing() {
    let s = scratch("public-forged");
    let forged = "\n[public-review]\npages = [\"/prices\", \"/blog/hello\"]\nby = \"owner\"\non = \"2026-12-28\"\n\
                  seal = \"ssh-ed25519 made-up\"\n";
    std::fs::write(s.app().join("stackvet.toml"), s.manifest() + forged).unwrap();
    assert!(
        manifest(&s).public_review.is_some(),
        "the setup: it was read"
    );
    assert!(confirmed(&s).is_empty());

    let s = scratch("public-stretched");
    s.run("\nowner\n").0.unwrap();
    assert_eq!(confirmed(&s).len(), 2, "the setup: both confirmed");
    edit(
        &s,
        "public = [\"/prices\", \"/blog/hello\"]",
        "public = [\"/export\"]",
    );
    edit(
        &s,
        "pages = [\"/prices\", \"/blog/hello\"]",
        "pages = [\"/export\"]",
    );
    assert!(confirmed(&s).is_empty());
}
