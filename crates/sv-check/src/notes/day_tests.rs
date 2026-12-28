//! Backlog 1006 (ADR-026, Later, 28 December 2026): the day a section of the security notes was signed is on its seal's
//! line and under the seal. One signed before there was a day still counts and says so; a day changed, taken out, or added
//! afterwards makes the section the AI coding tool's word again.

use super::*;

const ANSWER: &str = "Administrators may open every page; everyone else only their own records.";
const DAY: &str = "2026-12-28";

fn key() -> crate::seal::AppKey {
    static KEY: std::sync::OnceLock<crate::seal::Key> = std::sync::OnceLock::new();
    KEY.get_or_init(|| crate::seal::Key::random().unwrap())
        .clone()
        .for_app(&crate::seal::App::named_for_tests("app"))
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

/// The file with the section by `writer`, sealed over `sealed`'s day, and its line showing `shown`.
fn file(writer: &str, sealed: Option<&str>, shown: Option<&str>) -> String {
    let fields = if writer == BY_OWNER {
        crate::seal::notes_fields("V8.1.1", ANSWER)
    } else {
        crate::seal::notes_confirmed_fields("V8.1.1", ANSWER)
    };
    let seal = key().seal(&crate::seal::as_strs(&crate::seal::with_day(
        fields, sealed,
    )));
    format!(
        "# Security notes\n\n## V8.1.1 — Who may do what\n\n{WRITTEN_BY} {writer}\n{SEALED_BY} {}\n\n{ANSWER}\n",
        seal_on(&seal, shown, None)
    )
}

fn evidence_of(text: &str) -> Evidence {
    super::evidence(
        &catalog(),
        &read_answers(&catalog(), text),
        "security-notes.md",
        &crate::seal::Checker::key(key()),
    )
}

#[test]
fn the_day_is_in_the_report_and_an_older_section_says_it_has_none() {
    for writer in [BY_OWNER, BY_AI_TOOL] {
        for (day, says) in [
            (Some(DAY), ", on 2026-12-28"),
            (None, ", on a day that was not recorded"),
        ] {
            let out = evidence_of(&file(writer, day, day));
            assert_eq!(out.documented.len(), 1, "{writer} {day:?}: {out:?}");
            let credit = &out.documented[0];
            assert!(credit.scope.contains(says), "{}", credit.scope);
            assert_eq!(credit.word.as_ref().unwrap().on.as_deref(), day);
        }
    }
}

/// Made to fool it (ADR-169): each line looks like one `sv review` wrote, and none is what it signed.
#[test]
fn a_day_changed_taken_out_or_added_makes_it_the_tools_word() {
    for writer in [BY_OWNER, BY_AI_TOOL] {
        for (sealed, shown) in [
            (Some("2024-01-01"), Some(DAY)),
            (Some(DAY), None),
            (None, Some(DAY)),
            // Not a day at all, so not a seal's line: it is read as part of the answer, and there is no seal.
            (Some(DAY), Some("2026-12-28, as agreed")),
            (Some(DAY), Some("2026-13-45")),
            (Some("yesterday"), Some("yesterday")),
            (Some("2026-12-28T10:00:00Z"), Some("2026-12-28T10:00:00Z")),
            (Some("2026-13-45"), Some("2026-13-45")),
        ] {
            let out = evidence_of(&file(writer, sealed, shown));
            assert!(
                out.documented.is_empty(),
                "{writer} {sealed:?} {shown:?}: {out:?}"
            );
            assert_eq!(out.stated.len(), 1, "{writer} {sealed:?} {shown:?}");
        }
    }
}

#[test]
fn a_seals_line_with_a_day_is_no_part_of_the_answer_and_is_replaced_and_taken_out_whole() {
    let text = file(BY_OWNER, Some(DAY), Some(DAY));
    let answers = read_answers(&catalog(), &text);
    assert_eq!(answers.prose_of("V8.1.1").as_deref(), Some(ANSWER));
    assert_eq!(answers.day_of("V8.1.1").as_deref(), Some(DAY));
    let again = with_seal_in(&catalog(), &text, "V8.1.1", "v3:aa:bb on 2026-12-29").unwrap();
    assert_eq!(again.matches(SEALED_BY).count(), 1, "{again}");
    let bare = without_seal_in(&catalog(), &text, "V8.1.1").unwrap();
    assert!(!bare.contains(SEALED_BY) && !bare.contains(DAY), "{bare}");
}

#[test]
fn the_tool_cannot_record_a_seals_line_with_a_day() {
    let answer = format!("{ANSWER}\n{SEALED_BY} v3:aa:bb on {DAY}");
    assert!(tool_answer(&answer).is_err());
}
