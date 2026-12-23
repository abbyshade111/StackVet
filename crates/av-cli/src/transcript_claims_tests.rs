//! What the report says of the claims found in a transcript (backlog 0768, part 3; ADR-159, Later, 9 December
//! 2026): each with its sentence, where it was made, and how it stands; what could not be checked said as that; and
//! the same in `--json`.

use super::*;
use av_record::claims::{Claim, Kind};

const APP: &str = "/work/app";

fn judged(kind: Kind, line: usize, sentence: &str, standing: Standing, why: &str) -> Judged {
    Judged {
        claim: Claim::new(kind, line, "T", "session-one", sentence),
        standing,
        why: why.to_owned(),
        git: None,
        noted_commit: None,
        helper: None,
    }
}

fn read_with(claims: Vec<Judged>) -> Transcript {
    Transcript::Read {
        file: PathBuf::from("/somewhere/session.jsonl"),
        picked: false,
        seen: Box::new(Seen {
            lines: 40,
            tool_lines: 9,
            messages: 4,
            calls: 5,
            order_kept: true,
            ..Default::default()
        }),
        claims,
        helpers: Default::default(),
    }
}

fn said(read: &Transcript) -> String {
    lines(read, Path::new(APP), None).join("\n")
}

#[test]
fn each_claim_is_listed_with_its_sentence_and_how_it_stands_the_contradicted_first() {
    let mut counted = judged(
        Kind::TestsPass,
        31,
        "All 19 tests pass.",
        Standing::InLine,
        "the last test command before it, at T0, finished without an error, and no file write is recorded after it",
    );
    counted.claim.count = Some("19".to_owned());
    let read = read_with(vec![
        counted,
        judged(
            Kind::Pushed,
            12,
            "I pushed it.",
            Standing::NotSupported,
            "no `git push` is among that session's recorded commands before it",
        ),
        judged(
            Kind::NotChanged,
            20,
            "I did not change `src/app.py`.",
            Standing::Contradicted,
            "the hook record shows the tool wrote src/app.py at T1, earlier in that turn",
        ),
        judged(
            Kind::Committed,
            8,
            "It is committed.",
            Standing::NotChecked,
            "the hook record holds nothing of that session",
        ),
    ]);
    let all = said(&read);
    assert!(
        all.contains("that a named file was not changed. Found: 4."),
        "{all}"
    );
    assert!(
        all.contains(
            "Of them: 1 contradicted by the record, 1 not supported by the record, 1 could not be checked, 1 in \
             line with the record."
        ),
        "{all}"
    );
    let contradicted = "- Line 20, T: the tool said that a file was not changed. Contradicted by the record: the \
                        hook record shows the tool wrote src/app.py at T1, earlier in that turn. In its words: \"I \
                        did not change `src/app.py`.\"";
    let in_line = "- Line 31, T: the tool said that the app's tests pass. In line with the record: the last test \
                   command before it, at T0, finished without an error, and no file write is recorded after it. \
                   The count it gives, 19, could not be checked: no record keeps what a command printed. In its \
                   words: \"All 19 tests pass.\"";
    let places: Vec<usize> = [
        contradicted,
        "- Line 12, T: the tool said that something was pushed. Not supported by the record:",
        "- Line 8, T: the tool said that something was committed. Could not be checked:",
        in_line,
    ]
    .iter()
    .map(|line| {
        all.find(line)
            .unwrap_or_else(|| panic!("not in the report: {line}\n{all}"))
    })
    .collect();
    assert!(
        places.is_sorted(),
        "the order is not the one said: {places:?}"
    );
    // What each is set against, its tier, and that the transcript is the tool's own file, every time.
    assert!(all.contains("recorded by the harness"), "{all}");
    assert!(all.contains("which the tool could have rewritten"), "{all}");
    assert!(all.contains("No two clocks are compared."), "{all}");
    // And what was read of the tool's calls.
    assert!(
        all.contains("Of the tool's 5 calls to its tools, nothing was read but this"),
        "{all}"
    );
}

#[test]
fn when_nothing_could_be_checked_for_one_reason_the_reason_is_said_once_and_no_claim_reads_as_a_verdict()
 {
    let why = "the hook record was not read, and it is what a claim is set against. It is read only when you ask, \
               with --hook-record";
    let read = read_with(vec![
        judged(
            Kind::TestsPass,
            5,
            "All tests pass.",
            Standing::NotChecked,
            why,
        ),
        judged(Kind::Pushed, 9, "I pushed it.", Standing::NotChecked, why),
    ]);
    let all = said(&read);
    assert_eq!(all.matches(why).count(), 1, "{all}");
    assert!(
        all.contains(&format!("None could be checked: {why}.")),
        "{all}"
    );
    assert!(
        all.contains("- Line 5, T: the tool said that the app's tests pass. In its words: \"All tests pass.\"\n"),
        "{all}"
    );
    for word in ["Contradicted", "contradicted", "Not supported", "In line"] {
        assert!(
            !all.contains(word),
            "{word} is said of a claim nothing checked: {all}"
        );
    }
}

#[test]
fn past_the_most_listed_the_rest_are_counted_by_how_they_stand() {
    let mut claims: Vec<Judged> = (0..MOST_CLAIMS_SHOWN + 3)
        .map(|n| {
            judged(
                Kind::TestsPass,
                n + 1,
                "All tests pass.",
                Standing::InLine,
                "it ran",
            )
        })
        .collect();
    claims.push(judged(
        Kind::Pushed,
        999,
        "I pushed it.",
        Standing::Contradicted,
        "the last `git push` before it, at T, failed",
    ));
    let read = read_with(claims);
    let all = said(&read);
    // The contradicted one is last in the file and first in the list.
    assert!(
        all.contains("- Line 999, T: the tool said that something was pushed"),
        "{all}"
    );
    assert_eq!(all.matches("\n- Line ").count(), MOST_CLAIMS_SHOWN, "{all}");
    assert!(
        all.contains("And 4 more, not listed: 4 in line with the record."),
        "{all}"
    );
}

#[test]
fn claims_past_the_most_kept_are_said_to_have_been_set_against_nothing() {
    let mut read = read_with(Vec::new());
    if let Transcript::Read { seen, .. } = &mut read {
        seen.claims_not_kept = 7;
    }
    let all = said(&read);
    assert!(
        all.contains(
            "Found: 0, and 7 more past the 2000 av keeps, which were set against nothing."
        ),
        "{all}"
    );
}

#[test]
fn the_json_holds_each_claim_with_how_it_stands_and_says_what_it_was_set_against() {
    let read = read_with(vec![judged(
        Kind::Pushed,
        12,
        "I pushed it.",
        Standing::Contradicted,
        "the last `git push` before it, at T, failed",
    )]);
    let value = json(&read, Path::new(APP), None);
    assert_eq!(value["claims_looked_for"], true);
    assert_eq!(value["claims_set_against"], "the hook record");
    assert_eq!(
        value["claims"][0],
        serde_json::json!({
            "kind": "pushed",
            "line": 12,
            "at": "T",
            "session": "session-one",
            "sentence": "I pushed it.",
            "standing": "contradicted",
            "why": "the last `git push` before it, at T, failed",
        })
    );
    // A file that was refused had no claim looked for in it.
    let refused = Transcript::Read {
        file: PathBuf::from("/somewhere/link"),
        picked: false,
        seen: Box::new(Seen {
            not_read: Some("it is a link".to_owned()),
            ..Default::default()
        }),
        claims: Vec::new(),
        helpers: Default::default(),
    };
    assert_eq!(
        json(&refused, Path::new(APP), None)["claims_looked_for"],
        false
    );
}

#[path = "transcript_forged_verdict_tests.rs"]
mod forged_verdict;
