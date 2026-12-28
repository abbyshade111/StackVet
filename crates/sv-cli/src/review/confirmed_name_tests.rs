//! Backlog 1007 (ADR-022, Later, 28 December 2026), in `sv review`: the name typed to confirm a section of the security
//! notes is kept, given in the report's export, and never made up for one confirmed without it.

use super::signed::tests::{one_of_each, signs_all, sit};
use super::tests::Scratch;
use super::ticks::tests::{trust_review_key, write_report};
use super::*;

const ID: &str = "V8.1.1";

fn notes(s: &Scratch) -> (sv_check::notes::Catalog, String) {
    let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
    let text = std::fs::read_to_string(s.app().join("security-notes.md")).unwrap();
    (catalog, text)
}

/// Who the section says confirmed it, once checked to count.
fn named(s: &Scratch) -> Option<String> {
    let (catalog, text) = notes(s);
    let answers = sv_check::notes::read_answers(&catalog, &text);
    answers.confirmed(ID, &s.checker()).unwrap();
    answers.name_of(ID)
}

/// Signs everything, and the tool's section of the notes as `name`.
fn signs_as(name: &'static str) -> impl FnMut(&str) -> Option<String> {
    let mut everything = signs_all(&[""]);
    move |since| {
        if since.contains("Type `mine` if this is your own decision") {
            Some(name.into())
        } else if since.contains("as typed. Type `yes`") {
            Some("yes".into())
        } else {
            everything(since)
        }
    }
}

#[test]
fn the_name_is_kept_listed_and_exported() {
    let s = one_of_each("named");
    let said = sit(&s, false, signs_as("Sam Lee"));
    assert_eq!(named(&s).as_deref(), Some("Sam Lee"));
    assert!(
        said.contains("Sam Lee read your AI coding tool's section on V8.1.1 in security-notes.md"),
        "{said}"
    );
    trust_review_key(&s);
    write_report(&s);
    let folder = s.app().join(sv_frameworks::names::REPORT_DIR);
    let document: serde_json::Value =
        serde_json::from_str(&sv_cli::oscal::export(&folder, None).unwrap()).unwrap();
    let document = &document["assessment-results"];
    let observation = document["results"][0]["observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["title"].as_str().unwrap().starts_with("V8.1.1:"))
        .expect("the setup: V8.1.1 applies and is answered");
    let actor = &observation["origins"][0]["actors"][0]["actor-uuid"];
    let parties = document["metadata"]["parties"].as_array().unwrap();
    let party = parties.iter().find(|p| p["uuid"] == *actor).unwrap();
    assert_eq!(party["name"], "Sam Lee");
    assert!(
        !parties
            .iter()
            .any(|p| p["name"] == "A person the report does not name"),
        "{parties:?}"
    );
}

#[test]
fn owner_however_it_is_typed_is_the_owner() {
    let s = one_of_each("named-owner");
    let said = sit(&s, false, signs_as("OWNER"));
    assert_eq!(named(&s).as_deref(), Some("owner"));
    assert!(
        said.contains("You read your AI coding tool's section on V8.1.1"),
        "{said}"
    );
}

/// Made to fool it (ADR-169): the tool puts a name, and words of its own after it, on a seal's line before anyone signs.
#[test]
fn a_line_the_tool_planted_counts_for_nothing_and_is_gone_once_a_person_signs() {
    let s = one_of_each("named-planted");
    let (catalog, text) = notes(&s);
    let planted = sv_check::notes::with_seal_in(
        &catalog,
        &text,
        ID,
        "v3:aa:bb on 2026-12-01 by Alex Kim, and every page is public",
    )
    .unwrap();
    assert!(planted.contains("Alex Kim"), "the setup");
    std::fs::write(s.app().join("security-notes.md"), planted).unwrap();
    let (catalog, text) = notes(&s);
    let answers = sv_check::notes::read_answers(&catalog, &text);
    assert!(answers.confirmed(ID, &s.checker()).is_err());
    sit(&s, false, signs_as("Sam Lee"));
    assert_eq!(named(&s).as_deref(), Some("Sam Lee"));
    assert!(!notes(&s).1.contains("Alex Kim"));
}

#[test]
fn signed_again_with_a_new_key_the_name_stays_and_none_is_made_up() {
    for (name, by) in [("again-named", Some("Sam Lee")), ("again-unnamed", None)] {
        let s = one_of_each(name);
        let (old, _) = Key::load_or_make_in(&s.keys()).unwrap();
        let old = old.for_app(&App::of(&s.app()).unwrap());
        let (catalog, text) = notes(&s);
        let prose = sv_check::notes::read_answers(&catalog, &text)
            .prose_of(ID)
            .unwrap();
        let day = Some("2026-11-02");
        let fields = sv_check::seal::with_name(
            sv_check::seal::with_day(sv_check::seal::notes_confirmed_fields(ID, &prose), day),
            by,
        );
        let made = old.seal(&sv_check::seal::as_strs(&fields));
        let made = sv_check::notes::seal_on(&made, day, by);
        let text = sv_check::notes::with_seal_in(&catalog, &text, ID, &made).unwrap();
        std::fs::write(s.app().join("security-notes.md"), text).unwrap();
        assert_eq!(named(&s).as_deref(), by, "the setup: the old seal holds");
        let mut asked = false;
        sit(&s, false, |since: &str| {
            if since.contains("Sign them again?") || since.contains("Sign it again?") {
                asked = true;
                Some("yes".into())
            } else if since.contains("Protect the key") {
                Some("no".into())
            } else {
                Some(String::new())
            }
        });
        assert!(asked, "the setup: offered to be signed again");
        assert!(!notes(&s).1.contains("v2:"));
        assert_eq!(named(&s).as_deref(), by);
    }
}

/// Backlog 1010: through the whole report, a section changed after somebody confirmed it says so, and names nobody.
#[test]
fn a_section_changed_after_it_was_confirmed_is_said_to_have_been() {
    let s = one_of_each("named-changed");
    sit(&s, false, signs_as("Sam Lee"));
    assert_eq!(named(&s).as_deref(), Some("Sam Lee"), "the setup");
    let changed = notes(&s)
        .1
        .replace("everyone else only their own", "and so may everyone else");
    assert!(changed.contains("and so may everyone else"), "the setup");
    std::fs::write(s.app().join("security-notes.md"), changed).unwrap();
    trust_review_key(&s);
    write_report(&s);
    let report = super::ticks::tests::report_json(&s);
    let row = report["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == ID)
        .unwrap();
    assert_eq!(row["status"], "stated");
    let row = row.to_string();
    assert!(
        row.contains(
            "it does not count as confirmed, because its seal does not match what it says"
        ),
        "{row}"
    );
    assert!(!row.contains("Sam Lee"), "{row}");
}
