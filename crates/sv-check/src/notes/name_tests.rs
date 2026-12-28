//! Backlog 1007 (ADR-022, Later, 28 December 2026): whoever confirms a section the AI coding tool wrote is named beside its
//! seal, and under it. One confirmed before the name was kept still counts and says so; a name changed, taken out, or
//! added afterwards makes the section the tool's word again, and so does anything else put on the seal's line.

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

/// The seal over the section by `writer`, the day, and the name `by`.
fn seal(writer: &str, by: Option<&str>) -> String {
    let fields = if writer == BY_OWNER {
        crate::seal::notes_fields("V8.1.1", ANSWER)
    } else {
        crate::seal::notes_confirmed_fields("V8.1.1", ANSWER)
    };
    let fields = crate::seal::with_name(crate::seal::with_day(fields, Some(DAY)), by);
    key().seal(&crate::seal::as_strs(&fields))
}

fn file(writer: &str, line: &str) -> String {
    format!(
        "# Security notes\n\n## V8.1.1 — Who may do what\n\n{WRITTEN_BY} {writer}\n{SEALED_BY} {line}\n\n{ANSWER}\n"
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
fn the_report_names_who_confirmed_it_or_says_the_name_was_not_recorded() {
    for (by, says) in [
        (Some("Sam Lee"), "confirmed by Sam Lee, recorded through"),
        // A name may hold the words the line is written with.
        (
            Some("Sam on 2020-01-01 by Lee"),
            "confirmed by Sam on 2020-01-01 by Lee, recorded",
        ),
        (Some("owner"), "confirmed by you, recorded through"),
        (
            None,
            "confirmed by a person whose name was not recorded, recorded through",
        ),
    ] {
        let line = seal_on(&seal(BY_AI_TOOL, by), Some(DAY), by);
        let out = evidence_of(&file(BY_AI_TOOL, &line));
        assert_eq!(out.documented.len(), 1, "{by:?}: {out:?}");
        let credit = &out.documented[0];
        assert_eq!(credit.check_id, CONFIRMED);
        assert!(credit.scope.contains(says), "{}", credit.scope);
        let word = credit.word.as_ref().unwrap();
        assert_eq!(word.by.as_deref(), by);
        assert_eq!(word.on.as_deref(), Some(DAY));
    }
}

/// Made to fool it (ADR-169): each line has a seal a person really made, and says something they did not sign.
#[test]
fn a_name_changed_taken_out_or_added_makes_it_the_tools_word() {
    let sam = seal(BY_AI_TOOL, Some("Sam Lee"));
    let nobody = seal(BY_AI_TOOL, None);
    let owners = seal(BY_OWNER, None);
    for (writer, line) in [
        (BY_AI_TOOL, format!("{sam} on {DAY} by Alex Kim")),
        (BY_AI_TOOL, format!("{sam} on {DAY} by owner")),
        (BY_AI_TOOL, format!("{sam} on {DAY} by Sam Lee, the CISO")),
        (BY_AI_TOOL, format!("{sam} on {DAY}")),
        (BY_AI_TOOL, format!("{sam} by Sam Lee")),
        (BY_AI_TOOL, format!("{sam} on {DAY} for Sam Lee")),
        (BY_AI_TOOL, format!("{nobody} on {DAY} by Sam Lee")),
        // On the owner's own answer, somebody else's name.
        (BY_OWNER, format!("{owners} on {DAY} by Sam Lee")),
    ] {
        let out = evidence_of(&file(writer, &line));
        assert!(out.documented.is_empty(), "{writer} {line}: {out:?}");
        assert_eq!(out.stated.len(), 1, "{writer} {line}");
    }
    // The setup: each of those seals does hold on the line it was made for.
    for (writer, line) in [
        (BY_AI_TOOL, format!("{sam} on {DAY} by Sam Lee")),
        (BY_AI_TOOL, format!("{nobody} on {DAY}")),
        (BY_OWNER, format!("{owners} on {DAY}")),
    ] {
        assert_eq!(evidence_of(&file(writer, &line)).documented.len(), 1);
    }
}

#[test]
fn the_line_is_no_part_of_the_answer_and_is_replaced_and_taken_out_whole() {
    let text = file(BY_AI_TOOL, &format!("v3:aa:bb on {DAY} by Sam Lee"));
    let answers = read_answers(&catalog(), &text);
    assert_eq!(answers.prose_of("V8.1.1").as_deref(), Some(ANSWER));
    let again = with_seal_in(&catalog(), &text, "V8.1.1", "v3:cc:dd").unwrap();
    assert_eq!(again.matches(SEALED_BY).count(), 1, "{again}");
    let bare = without_seal_in(&catalog(), &text, "V8.1.1").unwrap();
    assert!(
        !bare.contains(SEALED_BY) && !bare.contains("Sam Lee"),
        "{bare}"
    );
    // Words before the day, or in place of one, are the answer's, as before.
    let words = file(BY_AI_TOOL, "v3:aa:bb by Sam Lee");
    let prose = read_answers(&catalog(), &words).prose_of("V8.1.1").unwrap();
    assert!(prose.contains("by Sam Lee"), "{prose}");
}

#[test]
fn the_tool_cannot_record_a_seals_line_with_a_name() {
    let answer = format!("{ANSWER}\n{SEALED_BY} v3:aa:bb on {DAY} by Sam Lee");
    assert!(tool_answer(&answer).is_err());
}
