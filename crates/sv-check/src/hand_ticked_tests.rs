//! ADR-174: a check by hand that a tick on the checklist recorded counts for nothing, sealed or not, and is named.

use super::*;
use crate::human::HumanCheck;

fn outcome(
    how: &str,
    by: &str,
    result: &str,
    recorded: Result<crate::seal::Sealed, String>,
) -> Outcome {
    let checks = HumanChecks {
        checks: vec![HumanCheck {
            id: "V13.3.1".into(),
            title: "Secrets live in something built to hold them".into(),
            how: "List where each password, key, and token comes from.".into(),
        }],
    };
    let answer = Answer {
        result: result.into(),
        on: Some("2026-12-28".into()),
        by: Some(by.into()),
        how: Some(how.into()),
        recorded,
    };
    evaluate(
        &checks,
        &BTreeMap::from([("V13.3.1".to_owned(), answer)]),
        &|_| true,
        Day::parse("2026-12-28").unwrap(),
    )
}

const TICK: &str = "Ticked on the checklist before going live: Take the key out of the code and set it at your host.";

#[test]
fn a_tick_sealed_as_the_owners_check_credits_nothing_and_is_named() {
    // The setup: the same sealed entry in a person's own words is the owner's check.
    let own = outcome(
        "I listed all four secrets; each is in the host's store.",
        "owner",
        DONE,
        Ok(crate::seal::Sealed::Here),
    );
    assert_eq!(own.by_owner.len(), 1, "the setup: {own:?}");
    assert!(own.from_a_tick.is_empty());

    for (by, recorded) in [
        ("owner", Ok(crate::seal::Sealed::Here)),
        ("owner", Err("it was not recorded".to_owned())),
        ("ai-tool", Err("it was not recorded".to_owned())),
    ] {
        for how in [TICK.to_owned(), format!("  {TICK}")] {
            let out = outcome(&how, by, DONE, recorded.clone());
            assert!(
                out.by_owner.is_empty() && out.stated.is_empty(),
                "{by}: {out:?}"
            );
            assert_eq!(out.from_a_tick, ["V13.3.1"], "{by}");
        }
    }
}

#[test]
fn a_person_who_mentions_the_checklist_is_still_read() {
    let out = outcome(
        "I went through the list. Ticked on the checklist before going live: yes, and I looked at each secret.",
        "owner",
        DONE,
        Ok(crate::seal::Sealed::Here),
    );
    assert_eq!(out.by_owner.len(), 1, "{out:?}");
}
