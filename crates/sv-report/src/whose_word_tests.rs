//! The one rule for whose word a status rests on (`confirmed_only_by`), held here where the report
//! reads it. Before 9 October 2026 nothing in this crate failed when it was broken: the only witness
//! was `sv explain`'s test (backlog 0226, part 1, item 2).

use super::*;

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn the_tools_word_confirmed_through_review_is_labeled_as_the_tools() {
    let none: Vec<String> = Vec::new();
    for (status, attested, by_hand, documented, label) in [
        (
            Status::Attested,
            ids(&["design.stated-by-ai"]),
            none.clone(),
            none.clone(),
            "stated by the AI coding tool, confirmed through sv review",
        ),
        (
            Status::ByHand,
            none.clone(),
            ids(&[sv_check::confirm::HAND_CONFIRMED]),
            none.clone(),
            "checked by the AI coding tool, confirmed through sv review",
        ),
        (
            Status::Documented,
            none.clone(),
            none.clone(),
            ids(&[sv_check::notes::CONFIRMED]),
            "written by the AI coding tool, confirmed through sv review",
        ),
    ] {
        assert!(
            confirmed_only_by(status, &attested, &by_hand, &documented),
            "{status:?}"
        );
        assert_eq!(status.shown(true), label);
    }
}

#[test]
fn the_owners_own_record_is_labeled_as_theirs() {
    let none: Vec<String> = Vec::new();
    assert!(!confirmed_only_by(
        Status::Attested,
        &ids(&["design.attested", "design.stated-by-ai"]),
        &none,
        &none
    ));
    assert!(!confirmed_only_by(
        Status::ByHand,
        &none,
        &ids(&[sv_check::confirm::HAND_CONFIRMED, "hand.recorded"]),
        &none
    ));
    assert!(!confirmed_only_by(
        Status::Documented,
        &none,
        &none,
        &ids(&[sv_check::notes::CONFIRMED, "notes.documented"])
    ));
    // A status that is nobody's word is never read as confirmed.
    for status in [Status::Checked, Status::NeedsAttention, Status::Stated] {
        assert!(
            !confirmed_only_by(status, &none, &none, &none),
            "{status:?}"
        );
        assert_eq!(status.shown(false), status.label());
    }
}

/// A row at `status`, resting on one credit with `check_id`.
fn row_on(status: Status, check_id: &str) -> RequirementLine {
    let credit = vec![CheckedBy {
        check_id: check_id.to_owned(),
        scope: String::new(),
        in_part: false,
        whose: None,
        word: None,
    }];
    let on = |s: Status| {
        if s == status {
            credit.clone()
        } else {
            Vec::new()
        }
    };
    RequirementLine {
        id: "V1.2.1".into(),
        description: String::new(),
        chapter: String::new(),
        level: 1,
        status,
        findings: Vec::new(),
        finding_fingerprints: Vec::new(),
        information: Vec::new(),
        checked_by: on(Status::Checked),
        supported_by: Vec::new(),
        tested_by: on(Status::AppTested),
        documented_by: on(Status::Documented),
        attested_by: on(Status::Attested),
        by_hand: on(Status::ByHand),
        withheld_by: Vec::new(),
        whose_word: None,
    }
}

const CONFIRMING: &str = "somebody confirming the AI coding tool's answer through sv review";

/// Each tier a person's word can put a row at, with the check that credits it when the tool answered and somebody
/// confirmed it, the check that credits the owner's own record, and the words for the owner's own.
fn tiers_of_a_word() -> [(
    Status,
    sv_check::Tier,
    &'static str,
    &'static str,
    &'static str,
); 3] {
    use sv_check::Tier;
    [
        (
            Status::Attested,
            Tier::Attested,
            "design.stated-by-ai",
            "design.attested",
            "your word",
        ),
        (
            Status::ByHand,
            Tier::ByHand,
            sv_check::confirm::HAND_CONFIRMED,
            "hand.recorded",
            "your word, from a check you made by hand",
        ),
        (
            Status::Documented,
            Tier::Documented,
            sv_check::notes::CONFIRMED,
            "notes.answered",
            "your AI coding tool's word",
        ),
    ]
}

/// The tool's answer, confirmed by somebody, never reads as the owner's own record: not in the row's own words, not in
/// the word `report.json` holds for it, and not beside the credit (backlog 1065).
#[test]
fn a_confirmed_answer_is_never_said_to_be_the_owners_own() {
    for (status, tier, confirmed, own, owner_word) in tiers_of_a_word() {
        let row = row_on(status, confirmed);
        assert!(row.confirmed_only(), "{status:?}");
        assert_eq!(row.rests_on_whom(), Some(CONFIRMING), "{status:?}");
        assert_eq!(
            row.whose_word(),
            "the word of whoever confirmed it through sv review",
            "{status:?}"
        );
        assert_eq!(credit_from_whom(tier, confirmed), CONFIRMING, "{status:?}");

        // The control: the owner's own record at the same tier is theirs.
        let row = row_on(status, own);
        assert!(!row.confirmed_only(), "{status:?}");
        assert_eq!(row.rests_on_whom(), Some("the owner"), "{status:?}");
        assert_eq!(row.whose_word(), owner_word, "{status:?}");
        assert_eq!(credit_from_whom(tier, own), "the owner", "{status:?}");
    }
}

#[test]
fn the_tools_own_answer_is_the_tools_and_a_check_is_nobodys_word() {
    let stated = row_on(Status::Stated, "design.stated");
    assert_eq!(stated.rests_on_whom(), Some("the AI coding tool"));
    assert_eq!(stated.whose_word(), "your AI coding tool's word");
    assert_eq!(
        credit_from_whom(sv_check::Tier::Stated, "design.stated"),
        "the AI coding tool"
    );
    for status in [Status::Checked, Status::AppTested, Status::NotVerified] {
        assert_eq!(
            row_on(status, "config.something").rests_on_whom(),
            None,
            "{status:?}"
        );
    }
}

#[test]
fn what_keeps_a_requirement_out_says_whether_it_is_an_answer_or_the_code() {
    let kept_out = |rests_on: &'static str| ExcludedRequirement {
        id: "V6.1.1".into(),
        description: String::new(),
        chapter: String::new(),
        reason: String::new(),
        condition: String::new(),
        rests_on,
    };
    assert_eq!(
        kept_out("claim").rests_on_words(),
        "the answer in stackvet.toml, which your AI coding tool writes with you"
    );
    assert_eq!(
        kept_out("derived").rests_on_words(),
        "what the app's code contains"
    );
}

#[test]
fn an_answer_nobody_gave_is_svs_default_and_says_when_the_code_shows_it_too() {
    let claim = |name: &str, found_in_code: Option<bool>| ClaimLine {
        name: name.into(),
        claimed: Some(true),
        found_in_code,
        state: String::new(),
        note: "as it was".into(),
        by: Some("ai-tool"),
    };
    let mut claims = vec![
        claim("shown", Some(true)),
        claim("not shown", Some(false)),
        claim("answered", Some(true)),
    ];
    mark_defaulted(&mut claims, &ids(&["shown", "not shown"]));
    let takes = "Nobody has said, so sv takes the answer that keeps the requirements that turn on this switched on.";
    assert!(claims[0].defaulted());
    assert_eq!(claims[0].note, format!("{takes} The code shows it too."));
    assert!(claims[1].defaulted());
    assert_eq!(claims[1].note, takes);
    // The one somebody did answer is left as it was.
    assert!(!claims[2].defaulted());
    assert_eq!(claims[2].note, "as it was");
}
