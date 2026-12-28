//! Backlog 1010 (ADR-022, Later, 28 December 2026): a section the AI coding tool wrote that carries a seal which does not
//! count says so and why, repeats neither the name nor the day beside it, and still counts as the tool's word.

use super::*;

const ANSWER: &str = "Administrators may open every page; everyone else only their own records.";
const DAY: &str = "2026-12-28";
const SAID: &str = "It carries a seal, as a section a person confirmed does, but it does not count as confirmed, because ";
const CHANGED: &str = "its seal does not match what it says: it was changed after `sv review` recorded it, or the seal \
                       was not made by `sv review`.";

fn app_key(key: crate::seal::Key) -> crate::seal::AppKey {
    key.for_app(&crate::seal::App::named_for_tests("app"))
}

fn key() -> crate::seal::AppKey {
    static KEY: std::sync::OnceLock<crate::seal::Key> = std::sync::OnceLock::new();
    app_key(
        KEY.get_or_init(|| crate::seal::Key::random().unwrap())
            .clone(),
    )
}

fn catalog() -> Catalog {
    Catalog {
        file: "security-notes.md".into(),
        sections: vec![Section {
            id: "V8.1.1".into(),
            title: "Who may do what".into(),
            asks: "Who may do what in the app.".into(),
            plain: None,
            facts: vec![],
            how_to_find_out: None,
            heading: None,
            not_covered: None,
        }],
        ..Default::default()
    }
}

/// The file with the section confirmed by Sam Lee with `key`.
fn confirmed_with(key: &crate::seal::AppKey) -> String {
    let fields = crate::seal::with_name(
        crate::seal::with_day(
            crate::seal::notes_confirmed_fields("V8.1.1", ANSWER),
            Some(DAY),
        ),
        Some("Sam Lee"),
    );
    let seal = key.seal(&crate::seal::as_strs(&fields));
    format!(
        "# Security notes\n\n## V8.1.1 — Who may do what\n\n{WRITTEN_BY} {BY_AI_TOOL}\n{SEALED_BY} {}\n\n{ANSWER}\n",
        seal_on(&seal, Some(DAY), Some("Sam Lee"))
    )
}

fn evidence_of(text: &str, seals: &crate::seal::Checker) -> Evidence {
    super::evidence(
        &catalog(),
        &read_answers(&catalog(), text),
        "security-notes.md",
        seals,
    )
}

/// What the report says of a section that counts as the tool's word, and nothing more.
fn stated(text: &str, seals: &crate::seal::Checker) -> String {
    let out = evidence_of(text, seals);
    assert!(out.documented.is_empty(), "{out:?}");
    assert_eq!(out.stated.len(), 1, "{out:?}");
    assert!(
        out.stated[0].word.as_ref().is_none_or(|w| w.by.is_none()),
        "{out:?}"
    );
    out.stated[0].scope.clone()
}

#[test]
fn one_changed_after_it_was_confirmed_says_so_and_repeats_no_name_or_day() {
    let here = crate::seal::Checker::key(key());
    let good = confirmed_with(&key());
    assert_eq!(
        evidence_of(&good, &here).documented.len(),
        1,
        "the setup: as signed, it counts"
    );
    for (was, now) in [
        ("only their own records", "any record they ask for"),
        ("by Sam Lee", "by Alex Kim"),
        (DAY, "2026-12-29"),
    ] {
        let changed = good.replace(was, now);
        assert_ne!(changed, good, "the setup: {was}");
        let said = stated(&changed, &here);
        assert!(said.contains(&format!("{SAID}{CHANGED}")), "{said}");
        for vouched_for_by_nobody in ["Sam Lee", "Alex Kim", "2026-12-2"] {
            assert!(!said.contains(vouched_for_by_nobody), "{said}");
        }
    }
}

#[test]
fn one_whose_seal_cannot_be_checked_here_says_that_and_not_that_it_was_changed() {
    let theirs = app_key(crate::seal::Key::random().unwrap());
    let said = stated(&confirmed_with(&theirs), &crate::seal::Checker::key(key()));
    assert!(
        said.contains(&format!("{SAID}it was sealed with a key that is not")),
        "{said}"
    );
    assert!(!said.contains("it was changed after"), "{said}");
}

#[test]
fn one_whose_writers_line_was_taken_out_says_so() {
    let here = crate::seal::Checker::key(key());
    let good = confirmed_with(&key());
    let unmarked = good.replace(&format!("{WRITTEN_BY} {BY_AI_TOOL}\n"), "");
    assert_ne!(unmarked, good, "the setup");
    let said = stated(&unmarked, &here);
    assert!(
        said.contains("it does not say who wrote it") && said.contains(SAID),
        "{said}"
    );
    assert!(
        said.contains("the line that says who wrote the section was changed or taken out"),
        "{said}"
    );
}

/// Made to fool it (ADR-169): the tool's own seal. It gains nothing, and nobody is said to have confirmed it.
#[test]
fn a_seal_the_tool_made_up_is_not_said_to_be_a_persons() {
    let here = crate::seal::Checker::key(key());
    let good = confirmed_with(&key());
    let seal = read_answers(&catalog(), &good).seal_of("V8.1.1").unwrap();
    let (kept, mac) = seal.rsplit_once(':').unwrap();
    let made_up = good.replace(&seal, &format!("{kept}:{}", "ab".repeat(mac.len() / 2)));
    let said = stated(&made_up, &here);
    assert!(
        said.contains("or the seal was not made by `sv review`"),
        "{said}"
    );
}

#[test]
fn one_nobody_confirmed_says_nothing_of_a_seal() {
    let here = crate::seal::Checker::key(key());
    let bare = without_seal_in(&catalog(), &confirmed_with(&key()), "V8.1.1").unwrap();
    assert!(!stated(&bare, &here).contains("seal"));
}
