//! The answers given as the owner's, recorded together (backlog 0618): `owner` records every one, numbers leave some
//! out and they stay unrecorded, Enter goes one at a time, and a name is not the owner's word.

use super::super::tests::{HEAD, Scratch, with_app};
use super::*;

/// Two design answers and a notes section, each given as the owner's, and one design answer that is
/// the tool's own, which is never offered as the owner's.
fn three_of_the_owners(name: &str) -> Scratch {
    let s = Scratch::new(name);
    with_app(
        &s,
        &format!(
            "{HEAD}\n[design]\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", by = \"owner\" }}\n\
             \"V8.3.3\" = {{ answer = \"yes\", by = \"owner\" }}\n\
             \"V2.2.2\" = {{ answer = \"yes\", by = \"ai-tool\" }}\n"
        ),
    );
    std::fs::write(
        s.app().join("security-notes.md"),
        "# Security notes\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\nWritten by: owner\n\n\
         Five failed sign-ins in fifteen minutes lock the account for an hour.\n",
    )
    .unwrap();
    s
}

fn recorded(s: &Scratch) -> [bool; 3] {
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    let notes = std::fs::read_to_string(s.app().join("security-notes.md")).unwrap();
    let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
    [
        counts(&m, &Waiting::DesignAnswer("V8.3.1".into()), &s.checker()),
        counts(&m, &Waiting::DesignAnswer("V8.3.3".into()), &s.checker()),
        sv_check::notes::read_answers(&catalog, &notes)
            .recorded("V6.1.1", &s.checker())
            .is_ok(),
    ]
}

#[test]
fn owner_records_every_answer_given_as_the_owners_at_once() {
    let s = three_of_the_owners("together-all");
    // The setup: nothing counts before.
    assert_eq!(recorded(&s), [false; 3]);
    let (result, out) = s.run("owner\n");
    result.unwrap();
    // All three listed, numbered, under the warning each had alone; the tool's own answer is not among them.
    for line in [
        "  1. ",
        "  2. ",
        "  3. ",
        "requirement V8.3.1",
        "requirement V8.3.3",
        "requirement V6.1.1",
    ] {
        assert!(out.contains(line), "{line:?} missing:\n{out}");
    }
    assert!(!out.contains("V2.2.2"), "{out}");
    assert!(
        out.contains("can write `by = \"owner\"` as well as you can"),
        "{out}"
    );
    assert!(out.contains("Type `owner` to record all 3"), "{out}");
    assert!(out.contains("Recorded 3 as your own answers."), "{out}");
    assert!(out.contains("Recorded 3 of 3"), "{out}");
    // Asked once, not three times.
    assert!(!out.contains("[1 of"), "{out}");
    assert_eq!(recorded(&s), [true; 3]);
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    assert!(m.design["V2.2.2"].seal.is_none());
    // The second time, nothing of the owner's waits.
    let (result, out) = s.run("");
    result.unwrap();
    assert!(!out.contains("requirement V8.3.1"), "{out}");
}

#[test]
fn a_number_leaves_that_answer_out_and_it_stays_unrecorded() {
    let s = three_of_the_owners("together-some");
    let (result, out) = s.run("2\nowner\n");
    result.unwrap();
    // The list is shown again without the one left out.
    let asked = out
        .split("You signed 2 statements just now:")
        .next()
        .unwrap();
    assert!(
        asked.len() < out.len(),
        "the setup: the closing list: {out}"
    );
    let again = asked.rsplit("To leave some out").nth(1).unwrap_or_default();
    assert!(asked.matches("  2. ").count() == 1, "{out}");
    assert!(again.contains("  1. ") && again.contains("  3. "), "{out}");
    assert!(out.contains("Type `owner` to record all 2"), "{out}");
    assert!(out.contains("Recorded 2 of 3"), "{out}");
    assert_eq!(recorded(&s), [true, false, true]);
    // Left out, it waits for the next review, alone, and is asked about as before.
    let (result, out) = s.run("owner\n");
    result.unwrap();
    assert!(out.contains("requirement V8.3.3"), "{out}");
    assert!(out.contains("[1 of 1]"), "{out}");
    assert_eq!(recorded(&s), [true; 3]);
}

#[test]
fn leaving_every_one_out_records_nothing() {
    let s = three_of_the_owners("together-none");
    let (result, out) = s.run("1, 2 3\n");
    result.unwrap();
    assert!(out.contains("Every one is left as it is."), "{out}");
    assert!(out.contains("Recorded 0 of 3"), "{out}");
    assert_eq!(recorded(&s), [false; 3]);
}

#[test]
fn enter_goes_through_them_one_at_a_time_as_before() {
    let s = three_of_the_owners("together-one-by-one");
    let (result, out) = s.run("\nowner\n\nowner\n");
    result.unwrap();
    assert!(
        out.contains("[1 of 3]") && out.contains("[3 of 3]"),
        "{out}"
    );
    assert!(out.contains("Recorded 2 of 3"), "{out}");
    assert_eq!(recorded(&s), [true, false, true]);
}

#[test]
fn a_name_is_not_the_owners_word_and_records_nothing() {
    let s = three_of_the_owners("together-name");
    // A name, a number not in the list, and words: each refused, and the input then ends.
    let (result, out) = s.run("Sam Lee\n7\nyes please\n");
    result.unwrap();
    assert_eq!(
        out.matches("Only the app's owner gives these answers")
            .count(),
        3,
        "{out}"
    );
    assert_eq!(recorded(&s), [false; 3]);
}

#[test]
fn one_answer_alone_is_asked_about_as_before() {
    let s = Scratch::new("together-one");
    with_app(
        &s,
        &format!(
            "{HEAD}\n[design]\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", by = \"owner\" }}\n"
        ),
    );
    let (result, out) = s.run("owner\n");
    result.unwrap();
    assert!(!out.contains("answers given as yours"), "{out}");
    assert!(out.contains("[1 of 1]"), "{out}");
    assert!(out.contains("Recorded 1 of 1"), "{out}");
}

/// The title and plain question StackVet gave each of the three, read from the data files, so the test holds what the
/// person is shown to what they were asked, whatever the words are.
fn asked_of(file: &str, list: &str, id: &str) -> (String, Option<String>) {
    let data: serde_json::Value =
        sv_frameworks::data::read_json(&sv_frameworks::data::file(file)).unwrap();
    let entry = data[list]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone();
    let plain = entry["plain"]
        .as_str()
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "));
    (entry["title"].as_str().unwrap().to_owned(), plain)
}

#[test]
fn each_answer_says_what_its_requirement_is_and_what_was_asked() {
    for typed in ["owner\n", "\nowner\nowner\nowner\n"] {
        let s = three_of_the_owners("together-context");
        let (result, out) = s.run(typed);
        result.unwrap();
        for (file, list, id, standard) in [
            (
                "design-questions.json",
                "questions",
                "V8.3.1",
                "ASVS 5.0, level",
            ),
            (
                "security-notes.json",
                "sections",
                "V6.1.1",
                "ASVS 5.0, level",
            ),
        ] {
            let (title, plain) = asked_of(file, list, id);
            assert!(
                out.contains(&format!("{id} — {title} ({standard}")),
                "{id} {title:?}, typed {typed:?}:\n{out}"
            );
            if let Some(plain) = plain {
                assert!(
                    out.contains(&format!("Asked: {plain}")),
                    "{id}, typed {typed:?}:\n{out}"
                );
            }
        }
        // The answer itself is still worded as it always was.
        assert!(
            out.contains("Your answer to requirement V8.3.1, as stackvet.toml gives it: yes"),
            "{out}"
        );
    }
}

#[test]
fn the_standard_is_read_from_the_id() {
    assert_eq!(standard_of("V6.2.1"), Some("ASVS 5.0"));
    assert_eq!(standard_of("C7.1.1"), Some("AISVS 1.0"));
    assert_eq!(standard_of("AC.3.1"), Some("AISVS 1.0, Appendix C"));
    assert_eq!(
        standard_of("SBD-MT-06"),
        Some("Secure by Design checklist 0.5.0")
    );
    assert_eq!(standard_of("x"), None);
    // A checklist control's level is StackVet's, and says so.
    assert!(
        Asked::load()
            .about("SBD-MT-06", None)
            .contains("as StackVet sets it")
    );
}

#[test]
fn numbers_are_read_only_when_every_one_is_still_in_the_list() {
    let left = [0, 1, 4];
    assert_eq!(numbers("2", &left), Some(vec![1]));
    assert_eq!(numbers("1 5", &left), Some(vec![0, 4]));
    assert_eq!(numbers("1, 5", &left), Some(vec![0, 4]));
    assert_eq!(numbers("3", &left), None, "3 was left out already");
    assert_eq!(numbers("0", &left), None, "the list starts at 1");
    assert_eq!(numbers("2 and 5", &left), None);
    assert_eq!(numbers(" , ", &left), None);
    assert_eq!(numbers("owner", &left), None);
}

/// ADR-174: a check by hand is never signed with the others at one word. It is shown alone, with how to make it.
#[test]
fn a_check_by_hand_is_never_among_them() {
    let s = three_of_the_owners("together-by-hand");
    let path = s.app().join("stackvet.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!(
            "{text}\n[checked-by-hand.'V12.2.2']\nresult = \"done\"\non = \"2026-12-01\"\nby = \"owner\"\n\
             how = \"Opened the live site; the padlock shows a trusted certificate.\"\n"
        ),
    )
    .unwrap();
    let (result, out) = s.run("owner\n");
    result.unwrap();
    assert_eq!(
        recorded(&s),
        [true; 3],
        "the setup: the others were recorded: {out}"
    );
    let asked = out.find("Type `owner` to record all 3").unwrap();
    assert!(!out[..asked].contains("V12.2.2"), "{out}");
    let alone = &out[asked..];
    assert!(
        alone.contains("[1 of 1]") && alone.contains("How to make the check: "),
        "{out}"
    );
    let (title, _) = asked_of("human-checks.json", "checks", "V12.2.2");
    assert!(
        alone.contains(&format!("V12.2.2 — {title} (ASVS 5.0, level")),
        "{out}"
    );
    let m = sv_manifest::Manifest::load(&path).unwrap();
    assert!(
        !counts(&m, &Waiting::HandAnswer("V12.2.2".into()), &s.checker()),
        "signed with the others: {out}"
    );
}
