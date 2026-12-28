//! Backlog 1006 (ADR-026, Later, 28 December 2026): `sv review` records the day it signs an answer to a design question or
//! in the security notes, keeps it when the entry is signed again with a new key, and never gives an old entry one.

use super::signed::tests::{one_of_each, signs_all, sit};
use super::tests::Scratch;
use super::*;

fn today() -> String {
    Day::today().unwrap().show()
}

fn manifest(s: &Scratch) -> sv_manifest::Manifest {
    sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap()
}

fn notes(s: &Scratch) -> (sv_check::notes::Catalog, String) {
    let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
    let text = std::fs::read_to_string(s.app().join("security-notes.md")).unwrap();
    (catalog, text)
}

fn design_counts(s: &Scratch) -> bool {
    counts(
        &manifest(s),
        &Waiting::DesignAnswer("V8.3.1".into()),
        &s.checker(),
    )
}

/// The day of the owner's section and of the one a person confirmed, each checked to count.
fn days_in_the_notes(s: &Scratch) -> [Option<String>; 2] {
    let (catalog, text) = notes(s);
    let answers = sv_check::notes::read_answers(&catalog, &text);
    answers.recorded("V6.1.1", &s.checker()).unwrap();
    answers.confirmed("V8.1.1", &s.checker()).unwrap();
    [answers.day_of("V6.1.1"), answers.day_of("V8.1.1")]
}

#[test]
fn an_answer_is_signed_with_the_day_and_a_day_the_tool_wrote_is_replaced() {
    let s = one_of_each("answer-day");
    // The AI coding tool gives the answer a day of its own choosing.
    let with_a_day = s.manifest().replace(
        "where = \"app.py\", by = \"owner\" }",
        "where = \"app.py\", by = \"owner\", on = \"2020-01-01\" }",
    );
    assert!(with_a_day.contains("2020-01-01"), "the setup");
    std::fs::write(s.app().join("stackvet.toml"), with_a_day).unwrap();
    sit(&s, false, signs_all(&[""]));
    assert!(design_counts(&s));
    assert_eq!(manifest(&s).design["V8.3.1"].on, Some(today()));
    assert_eq!(days_in_the_notes(&s), [Some(today()), Some(today())]);
}

/// Made to fool it (ADR-169): a day moved forward or back, or taken out, after the owner signed.
#[test]
fn a_design_answers_day_changed_after_signing_makes_it_the_tools_word() {
    let s = one_of_each("answer-day-changed");
    sit(&s, false, signs_all(&[""]));
    let signed = s.manifest();
    assert!(design_counts(&s), "the setup: it counts as signed");
    for other in [Some("2020-01-01"), Some("2030-01-01"), None] {
        let mut doc: toml_edit::DocumentMut = signed.parse().unwrap();
        let entry = doc["design"]["V8.3.1"].as_table_like_mut().unwrap();
        match other {
            Some(day) => entry.insert("on", toml_edit::value(day)),
            None => entry.remove("on"),
        };
        std::fs::write(s.app().join("stackvet.toml"), doc.to_string()).unwrap();
        assert!(
            !design_counts(&s),
            "{other:?} was taken for what was signed"
        );
    }
}

/// Every entry sealed with this computer's review key, as `sv review` did before it signed, with `day` or with none.
fn sealed_the_old_way(name: &str, day: Option<&str>) -> Scratch {
    let s = one_of_each(name);
    let (old, _) = Key::load_or_make_in(&s.keys()).unwrap();
    let old = old.for_app(&App::of(&s.app()).unwrap());
    let seal = |fields: Vec<String>| old.seal(&sv_check::seal::as_strs(&fields));
    let mut a = manifest(&s).design["V8.3.1"].clone();
    a.on = day.map(str::to_owned);
    let mut doc: toml_edit::DocumentMut = s.manifest().parse().unwrap();
    if let Some(day) = day {
        set_field(&mut doc, "design", "V8.3.1", "on", day).unwrap();
    }
    let made = seal(sv_check::seal::design_answer_fields("V8.3.1", &a));
    set_seal(&mut doc, "design", "V8.3.1", &made).unwrap();
    std::fs::write(s.app().join("stackvet.toml"), doc.to_string()).unwrap();
    let (catalog, mut text) = notes(&s);
    for id in ["V6.1.1", "V8.1.1"] {
        let prose = sv_check::notes::read_answers(&catalog, &text)
            .prose_of(id)
            .unwrap();
        // The owner's own section, then the one a person confirmed.
        let fields = if id == "V6.1.1" {
            sv_check::seal::notes_fields(id, &prose)
        } else {
            sv_check::seal::notes_confirmed_fields(id, &prose)
        };
        let made = seal(sv_check::seal::with_day(fields, day));
        let made = sv_check::notes::seal_on(&made, day, None);
        text = sv_check::notes::with_seal_in(&catalog, &text, id, &made).unwrap();
    }
    std::fs::write(s.app().join("security-notes.md"), text).unwrap();
    s
}

#[test]
fn signed_again_with_a_new_key_an_answer_keeps_its_day_or_its_having_none() {
    for (name, day) in [("again-day", Some("2026-11-02")), ("again-none", None)] {
        let s = sealed_the_old_way(name, day);
        assert!(design_counts(&s), "the setup: the old seal holds");
        days_in_the_notes(&s);
        let mut asked = false;
        sit(&s, false, |since: &str| {
            if since.contains("Sign them again?") {
                asked = true;
                Some("yes".into())
            } else if since.contains("Protect the key") {
                Some("no".into())
            } else {
                Some(String::new())
            }
        });
        assert!(asked, "the setup: offered to be signed again");
        assert!(!s.manifest().contains("v2:") && !notes(&s).1.contains("v2:"));
        assert!(design_counts(&s));
        let day = day.map(str::to_owned);
        assert_eq!(manifest(&s).design["V8.3.1"].on, day);
        assert_eq!(days_in_the_notes(&s), [day.clone(), day]);
    }
}

#[test]
fn one_with_no_day_is_listed_as_having_none_and_gets_one_when_signed_anew() {
    let s = sealed_the_old_way("no-day-listed", None);
    let said = sit(&s, true, signs_all(&["all", "yes"]));
    assert!(
        said.contains("Your answer to V8.3.1, signed on a day that was not recorded, is: yes."),
        "{said}"
    );
    assert!(!design_counts(&s), "the setup: taken back");
    sit(&s, false, signs_all(&[""]));
    assert!(design_counts(&s));
    assert_eq!(manifest(&s).design["V8.3.1"].on, Some(today()));
    assert_eq!(days_in_the_notes(&s), [Some(today()), Some(today())]);
}
