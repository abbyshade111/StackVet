//! Which pages count as confirmed: only those the owner's own seal is over, and that are still listed (ADR-176).

use super::*;
use crate::seal::{App, AppKey, Key};
use sv_manifest::PublicReview;

fn key() -> AppKey {
    Key::random()
        .unwrap()
        .for_app(&App::named_for_tests("prices"))
}

/// A manifest with these lists, and the confirmation over `pages` that `seal` makes from the entry's fields.
fn manifest(
    lists: &str,
    pages: &[&str],
    seal: &dyn Fn(&PublicReview) -> Option<String>,
) -> sv_manifest::Manifest {
    let text = format!(
        "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\nstart = \"x\"\n\
         [stack.run.users]\n{lists}\n"
    );
    let mut m = sv_manifest::Manifest::parse(&text, std::path::Path::new("stackvet.toml")).unwrap();
    let mut entry = PublicReview {
        pages: pages.iter().map(|p| (*p).to_owned()).collect(),
        by: "owner".to_owned(),
        on: "2026-12-28".to_owned(),
        seal: None,
    };
    entry.seal = seal(&entry);
    m.public_review = Some(entry);
    m
}

#[test]
fn a_page_counts_when_the_owners_seal_is_over_it_and_it_is_still_listed() {
    let key = key();
    let sealed = |e: &PublicReview| Some(key.seal(&as_strs(&public_review_fields(e))));
    let seals = Checker::key(key.clone());
    let m = manifest(
        "public = [\"/prices\", \"/about\"]",
        &["/about", "/prices", "/gone"],
        &sealed,
    );
    assert_eq!(listed(&m), ["/prices", "/about"]);
    assert_eq!(confirmed(&m, &seals), ["/prices", "/about"]);
    // AgentVet's walk over the seals sees it, and that it holds.
    let on: Vec<_> = crate::owner_seals::every(&m, &seals);
    assert!(
        matches!(&on[..], [one] if one.holds && one.by_owner && one.fields[0] == "public-review"),
        "{on:?}"
    );
    // One listed after the confirmation, and one kept from strangers under either name, are not.
    let m = manifest(
        "public = [\"/prices\", \"/new\", \"/me\", \"/staff\"]\nprivate = [\"/me\"]\nadmin = [\"/staff\"]",
        &["/prices", "/me", "/staff"],
        &sealed,
    );
    assert_eq!(listed(&m), ["/prices", "/new"]);
    assert_eq!(confirmed(&m, &seals), ["/prices"]);
}

/// Each is an entry an AI coding tool could leave in the file.
#[test]
fn an_entry_the_owner_did_not_seal_as_it_stands_confirms_nothing() {
    let ours = key();
    let seals = Checker::key(ours.clone());
    let lists = "public = [\"/export\", \"/prices\"]";
    let nothing = |what: &str, seal: &dyn Fn(&PublicReview) -> Option<String>, seals: &Checker| {
        let m = manifest(lists, &["/export", "/prices"], seal);
        assert_eq!(listed(&m).len(), 2, "the setup: {what}");
        assert!(confirmed(&m, seals).is_empty(), "{what}");
    };
    nothing("no seal", &|_| None, &seals);
    nothing("a made-up one", &|_| Some("made-up".to_owned()), &seals);
    let other = key();
    nothing(
        "another key's",
        &|e| Some(other.seal(&as_strs(&public_review_fields(e)))),
        &seals,
    );
    // The owner's own, over fewer pages, over another day, and over another kind of entry.
    nothing(
        "one stretched",
        &|e| {
            let mut fewer = e.clone();
            fewer.pages.remove(0);
            Some(ours.seal(&as_strs(&public_review_fields(&fewer))))
        },
        &seals,
    );
    nothing(
        "one of another day",
        &|e| {
            let mut then = e.clone();
            then.on = "2026-01-01".to_owned();
            Some(ours.seal(&as_strs(&public_review_fields(&then))))
        },
        &seals,
    );
    nothing(
        "one of another kind",
        &|e| {
            let mut fields = public_review_fields(e);
            fields[0] = "account-changes-review".to_owned();
            Some(ours.seal(&as_strs(&fields)))
        },
        &seals,
    );
    // And with no key here to check it with.
    nothing(
        "one nobody can check",
        &|e| Some(ours.seal(&as_strs(&public_review_fields(e)))),
        &Checker::no_key(),
    );
}
