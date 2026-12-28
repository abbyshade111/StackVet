//! ADR-174, decision 4 (backlog 0992): every question whose answer is signed says the four things first, and not knowing
//! records nothing and says how to find out.

use super::super::tests::{HEAD, LINE, Scratch, WHY, proposal, with_app};
use super::*;

/// One entry of each kind `sv review` asks about, each with the words of its own question.
fn kinds() -> Vec<(&'static str, String, &'static str)> {
    let finding = |verdict: &str| proposal(WHY).replace("false-alarm", verdict);
    vec![
        ("false alarm", proposal(WHY), "Type your name, or `owner`"),
        ("accepted risk", finding("accepted-risk"), "Type your name, or `owner`"),
        ("counts", finding("counts"), "Type your name, or `owner`"),
        (
            "confirmed design answer",
            "[design]\n\"V8.3.1\" = { answer = \"yes\", by = \"ai-tool\", confirmed = { by = \"ai-tool\", how = \"Read it.\" } }\n".into(),
            "Type your name, or `owner`",
        ),
        (
            "confirmed check by hand",
            "[checked-by-hand.\"V12.2.2\"]\nresult = \"done\"\non = \"2026-12-20\"\nby = \"ai-tool\"\nhow = \"Opened it.\"\n\
             confirmed = { by = \"ai-tool\", how = \"Opened it.\" }\n".into(),
            "Type your name, or `owner`",
        ),
        (
            "own design answer",
            "[design]\n\"V8.3.1\" = { answer = \"yes\", by = \"owner\" }\n".into(),
            "Type `owner` if this is your own answer",
        ),
        (
            "own answers together",
            "[design]\n\"V8.3.1\" = { answer = \"yes\", by = \"owner\" }\n\"V2.2.2\" = { answer = \"yes\", by = \"owner\" }\n".into(),
            "Type `owner` to record all 2",
        ),
        (
            "own check by hand",
            "[checked-by-hand.\"V12.2.2\"]\nresult = \"done\"\non = \"2026-12-20\"\nby = \"owner\"\nhow = \"Opened it.\"\n".into(),
            "Type `owner` if you made this check",
        ),
        (
            "folder left out",
            "[[left-out]]\nfolder = \"old\"\nwhy = \"Drafts from before the app, which nothing in it uses.\"\n".into(),
            "Type `owner` if this is your app and the folder should be left out",
        ),
        ("level", String::new(), "Type `owner` if this is your app and both answers"),
        (
            "time frames",
            "[policy]\nfix-within-days = { critical = 7 }\n".into(),
            "Type `owner` if these are the time frames",
        ),
        (
            "account changes",
            "[stack.run.users]\nnot-offered = [\"phone\"]\n".into(),
            "Type `owner` if this is your app and it has none of these",
        ),
        (
            "capabilities",
            "[capabilities]\nuploads = true\n".into(),
            "Type `owner` if this is your app and every answer above",
        ),
    ]
}

fn app(name: &str, more: &str) -> Scratch {
    let s = Scratch::new(name);
    with_app(&s, &format!("{HEAD}\n{more}"));
    if more.contains("left-out") {
        std::fs::create_dir_all(s.app().join("old")).unwrap();
        std::fs::write(s.app().join("old/draft.py"), "x = 1\n").unwrap();
    }
    s
}

#[test]
fn every_question_says_the_four_things_before_it_asks() {
    for (n, (kind, more, question)) in kinds().into_iter().enumerate() {
        let s = app(&format!("four-{n}"), &more);
        // Enter at everything: each question is reached, and nothing is recorded.
        let (result, out) = s.run(&"\n".repeat(12));
        result.unwrap();
        let asked = out
            .find(question)
            .unwrap_or_else(|| panic!("the setup: {kind} was asked: {out}"));
        // The four, in order, between the question before this one and this one.
        let start = out[..asked].rfind("\n> ").map_or(0, |i| i + 3);
        let mut at = start;
        for label in LABELS {
            at += out[at..asked].find(label).unwrap_or_else(|| {
                panic!(
                    "{kind}: no {label:?} before it asks: {}",
                    &out[start..asked]
                )
            });
        }
        assert!(out[start..asked].contains("`I do not know`"), "{kind}");
    }
}

#[test]
fn not_knowing_records_nothing_and_says_how_to_find_out() {
    for (n, (kind, more, question)) in kinds().into_iter().enumerate() {
        if kind == "own answers together" {
            continue; // Below: its question goes on to each answer alone.
        }
        let s = app(&format!("unsure-{n}"), &more);
        s.run("").0.unwrap();
        let before = std::fs::read_to_string(s.app().join("stackvet.toml")).unwrap();
        let (result, out) = s.run(&"I don't know.\n".repeat(12));
        result.unwrap();
        let asked = out
            .find(question)
            .unwrap_or_else(|| panic!("the setup: {kind}: {out}"));
        assert!(
            out[asked..].contains("Nothing was recorded. To find out: "),
            "{kind}: {out}"
        );
        let after = std::fs::read_to_string(s.app().join("stackvet.toml")).unwrap();
        assert_eq!(after, before, "{kind} was recorded");
    }
}

#[test]
fn not_knowing_about_several_together_goes_through_them_one_at_a_time() {
    let (_, more, _) = kinds()
        .into_iter()
        .find(|k| k.0 == "own answers together")
        .unwrap();
    let s = app("unsure-together", &more);
    s.run("").0.unwrap();
    let before = std::fs::read_to_string(s.app().join("stackvet.toml")).unwrap();
    let (result, out) = s.run(&"not sure\n".repeat(12));
    result.unwrap();
    assert!(out.contains("[2 of 2]"), "{out}");
    assert_eq!(
        out.matches("Nothing was recorded. To find out: ").count(),
        3,
        "the two, and the level: {out}"
    );
    assert_eq!(
        std::fs::read_to_string(s.app().join("stackvet.toml")).unwrap(),
        before
    );
}

#[test]
fn only_words_for_not_knowing_are_taken_as_that() {
    for word in [
        "?",
        "I do not know",
        "i don’t know",
        "`I do not know`",
        "Not sure.",
        "idk",
    ] {
        assert!(unsure(word), "{word}");
    }
    for word in ["", "owner", "Sam Lee", "I know", "Noel Sure"] {
        assert!(!unsure(word), "{word}");
    }
}

/// The dates and words a person decides on: an accepted risk says when it lapses, and that it still fails a build.
#[test]
fn an_accepted_risk_says_when_it_lapses_and_a_false_alarm_does_not_claim_to() {
    let s = app(
        "lapse",
        &proposal(WHY).replace("false-alarm", "accepted-risk"),
    );
    let out = s.run("\n").1;
    let day = Day::today().unwrap().plus(90).show();
    assert!(
        out.contains(&format!("How long it lasts: 90 days, to {day}")),
        "{out}"
    );
    assert!(
        out.contains("It still fails a build set to stop on findings"),
        "{out}"
    );
    let s = app("holds", &proposal(WHY));
    let out = s.run("\n").1;
    assert!(
        out.contains("How long it lasts: until the flagged line changes"),
        "{out}"
    );
    assert!(out.contains(LINE), "the setup: the line was shown: {out}");
}
