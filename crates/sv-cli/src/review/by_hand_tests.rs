//! ADR-174, decision 3: a check by hand is recorded only from its own prompt, in the person's own words.

use super::super::tests::{HEAD, Scratch, with_app};
use super::*;

const ID: &str = "V12.2.2";
const SAW: &str = "Opened the live site in a private window; the padlock names our own domain.";

/// An app with one check by hand that an old tick recorded, so the check is offered with no report needed.
fn offered(name: &str) -> Scratch {
    let s = Scratch::new(name);
    with_app(
        &s,
        &format!(
            "{HEAD}\n[checked-by-hand.\"{ID}\"]\nresult = \"done\"\non = \"2026-12-01\"\nby = \"owner\"\n\
             how = \"Ticked on the checklist before going live: Set up HTTPS.\"\n"
        ),
    );
    s
}

fn entry(s: &Scratch) -> sv_manifest::HandCheck {
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    m.checked_by_hand[ID].clone()
}

fn holds(s: &Scratch) -> bool {
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    counts(&m, &Waiting::HandAnswer(ID.into()), &s.checker())
}

/// Past the closing questions about the level, and the one about what the app does when it is asked.
fn to_the_checks(s: &Scratch) -> String {
    let probe = s.run("").1;
    "\n".repeat(
        probe
            .matches("to confirm them; or press Enter")
            .count()
            .max(1),
    )
}

#[test]
fn the_check_is_shown_whole_and_recorded_in_the_words_typed() {
    let s = offered("by-hand");
    let skip = to_the_checks(&s);
    let (result, out) = s.run(&format!("{skip}{ID}\ndone\nlooks fine\n{SAW}\nowner\n"));
    result.unwrap();
    let check = Asked::load();
    let check = check
        .check(ID)
        .expect("the setup: a check by hand on the list");
    let asked = out.find("What did your check show?").expect("asked: {out}");
    // The requirement, and the whole of how to make the check, before the question.
    for words in [
        format!("How to make the check: {}", one_space(&check.how)),
        "The requirement: ".into(),
    ] {
        let at = out.find(&words).unwrap_or_else(|| panic!("{words}: {out}"));
        assert!(at < asked, "{out}");
    }
    assert!(
        out.contains("That is the whole of the evidence"),
        "two words were taken: {out}"
    );
    let e = entry(&s);
    assert_eq!(e.how.as_deref(), Some(SAW));
    assert_eq!(
        (e.result.as_str(), e.by.as_deref()),
        ("done", Some("owner"))
    );
    assert_eq!(e.on, Some(Day::today().unwrap().show()));
    assert!(holds(&s), "{out}");
}

#[test]
fn a_check_that_failed_is_recorded_as_a_problem() {
    let s = offered("by-hand-problem");
    let skip = to_the_checks(&s);
    let (result, out) = s.run(&format!("{skip}{ID}\nproblem\n{SAW}\nowner\n"));
    result.unwrap();
    assert_eq!(entry(&s).result, "problem", "{out}");
    assert!(holds(&s));
}

/// Everything short of the whole answer leaves the entry as it was: not knowing at each step, a name, and the words `sv`
/// used to write for a tick.
#[test]
fn nothing_short_of_the_whole_answer_records_it() {
    let tick = "Ticked on the checklist before going live: I did look at the live site myself.";
    for (n, typed) in [
        "I do not know\n".to_owned(),
        format!("{ID}\nI don't know\n"),
        format!("{ID}\ndone\nnot sure\n"),
        format!("{ID}\ndone\n{SAW}\n?\n"),
        format!("{ID}\ndone\n{SAW}\nSam Lee\n"),
        format!("{ID}\ndone\n{tick}\nowner\n"),
        format!("{ID}\nowner\nowner\nowner\n"),
    ]
    .into_iter()
    .enumerate()
    {
        let s = offered(&format!("by-hand-short-{n}"));
        let skip = to_the_checks(&s);
        let before = entry(&s);
        let (result, out) = s.run(&format!("{skip}{typed}"));
        result.unwrap();
        // The setup: the check was offered, so what was typed answered it.
        assert!(
            out.contains("Checks only you can make: 1 "),
            "{typed:?}: {out}"
        );
        assert_eq!(entry(&s), before, "{typed:?} recorded it: {out}");
        assert!(!holds(&s), "{typed:?}");
    }
}

/// A check stackvet.toml gives as the owner's may be the tool's words: they can be replaced before they are signed.
#[test]
fn a_check_given_as_the_owners_can_be_put_in_their_own_words_first() {
    let s = Scratch::new("by-hand-given");
    with_app(
        &s,
        &format!(
            "{HEAD}\n[checked-by-hand.\"{ID}\"]\nresult = \"done\"\non = \"2026-12-01\"\nby = \"owner\"\n\
             how = \"Verified TLS configuration.\"\n"
        ),
    );
    let (result, out) = s.run(&format!("edit\n{SAW}\nowner\n"));
    result.unwrap();
    assert!(out.contains("How to make the check: "), "{out}");
    let e = entry(&s);
    assert_eq!(e.how.as_deref(), Some(SAW));
    // The day is the one the file gave: signing it today does not make the check newer.
    assert_eq!(e.on.as_deref(), Some("2026-12-01"));
    assert!(holds(&s), "{out}");
}

#[test]
fn a_check_out_of_date_is_offered_again() {
    let s = Scratch::new("by-hand-old");
    let app = |on: &str| {
        format!(
            "{HEAD}\n[checked-by-hand.\"{ID}\"]\nresult = \"done\"\non = \"{on}\"\nby = \"ai-tool\"\nhow = \"{SAW}\"\n"
        )
    };
    with_app(&s, &app(&Day::today().unwrap().show()));
    assert!(
        !s.run("").1.contains("Checks only you can make"),
        "the setup: a current one is not offered"
    );
    with_app(&s, &app("2026-01-02"));
    let out = s.run("\n\n\n").1;
    assert!(out.contains("Checks only you can make: 1 "), "{out}");
}
