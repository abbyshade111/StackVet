//! Backlog 1006 (ADR-026, Later, 28 December 2026): the report says which day the owner signed an answer to a design
//! question, or that the day was not recorded.

use super::*;

#[test]
fn the_report_says_the_day_an_answer_was_signed_or_that_it_has_none() {
    let questions = Questions {
        questions: vec![Question {
            id: "V8.3.1".into(),
            title: "Who may do what is enforced on the server".into(),
            asks: "Are the authorization rules enforced on the server?".into(),
            plain: None,
            where_means: "the file where authorization is enforced".into(),
            how_to_find_out: None,
            why_not_checked: None,
        }],
    };
    for (on, says) in [
        (Some("2026-12-28"), ", on 2026-12-28. This is your word"),
        (None, ", on a day that was not recorded. This is your word"),
    ] {
        let answers = BTreeMap::from([(
            "V8.3.1".to_owned(),
            Answer {
                on: on.map(str::to_owned),
                answer: YES.into(),
                location: Some("auth.py".into()),
                by: Some(OWNER.into()),
                recorded: Ok(crate::seal::Sealed::Here),
            },
        )]);
        let out = evaluate(&questions, &answers, &|_| true, &|_| true, true);
        assert_eq!(out.attested.len(), 1, "{out:?}");
        let credit = &out.attested[0];
        assert!(credit.scope.contains(says), "{}", credit.scope);
        assert_eq!(credit.word.as_ref().unwrap().on.as_deref(), on);
    }
}
