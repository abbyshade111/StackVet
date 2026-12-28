//! `[stack.run.users] public` and `[public-review]` (ADR-176).

use super::*;

const HEAD: &str = "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n\
                    [stack.run]\nstart = \"python app.py\"\n[stack.run.users]\nprivate = [\"/account\"]\nadmin = [\"/admin\"]\n";

fn parse(rest: &str) -> Result<Manifest> {
    Manifest::parse(&format!("{HEAD}{rest}"), Path::new("stackvet.toml"))
}

fn about_public(rest: &str) -> Vec<String> {
    let m = parse(rest).unwrap();
    let mut problems = m
        .stack
        .run
        .users
        .as_ref()
        .expect("a users section")
        .problems();
    problems.retain(|p| p.contains("public"));
    problems
}

#[test]
fn the_pages_and_the_confirmation_are_read() {
    let m = parse(
        "public = [\"/prices\", \"/blog/hello\"]\n[public-review]\npages = [\"/prices\"]\nby = \"owner\"\n\
         on = \"2026-12-28\"\n",
    )
    .unwrap();
    assert_eq!(
        m.stack.run.users.as_ref().unwrap().public,
        ["/prices", "/blog/hello"]
    );
    let entry = m.public_review.expect("read");
    assert_eq!(
        (entry.pages, entry.seal),
        (vec!["/prices".to_owned()], None)
    );
    assert!(about_public("public = [\"/prices\", \"/blog/hello\"]\n").is_empty());
    assert!(parse("[public-review]\npages = []\nby = \"owner\"\non = \"\"\nextra = 1\n").is_err());
}

#[test]
fn what_is_not_one_page_or_is_kept_from_strangers_too_is_a_problem() {
    for (page, words) in [
        ("prices", "begin with `/`"),
        ("/blog/{slug}", "nothing left to fill in"),
        ("/blog/<slug>", "nothing left to fill in"),
        ("/*", "nothing left to fill in"),
        ("/account", "under `public` and under `private`"),
        ("/admin", "under `public` and under `admin`"),
    ] {
        let problems = about_public(&format!("public = [\"{page}\"]\n"));
        assert!(
            problems.len() == 1 && problems[0].contains(words),
            "{page}: {problems:?}"
        );
    }
}
