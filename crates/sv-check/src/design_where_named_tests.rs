//! Backlog 0935: two design questions answered with the same file, which is not there, are two findings, and until
//! 26 December 2026 they had one title, and so one review fingerprint.

use super::*;

fn question(id: &str) -> Question {
    Question {
        id: id.into(),
        title: format!("The control {id} asks for"),
        asks: "Is it there?".into(),
        plain: None,
        where_means: "the file where it is".into(),
        how_to_find_out: None,
        why_not_checked: None,
    }
}

#[test]
fn one_missing_file_named_for_two_questions_is_two_findings_with_a_title_each() {
    let questions = Questions {
        questions: vec![question("V8.3.1"), question("V2.2.2")],
    };
    let answer = || Answer {
        on: None,
        answer: YES.into(),
        location: Some("old/auth.py".into()),
        by: Some(OWNER.into()),
        recorded: Ok(crate::seal::Sealed::Here),
    };
    let answers = BTreeMap::from([
        ("V8.3.1".to_owned(), answer()),
        ("V2.2.2".to_owned(), answer()),
    ]);
    let out = evaluate(&questions, &answers, &|_| true, &|_| false, true);
    let found: Vec<&Finding> = out
        .findings
        .iter()
        .filter(|f| f.rule_id == "design.where-is-not-there")
        .collect();
    crate::test_support::one_verdict_each(&found, 2);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "`old/auth.py` is not in this app: named for V8.3.1",
            "`old/auth.py` is not in this app: named for V2.2.2",
        ]
    );
}
