//! What the report says of an answer in stackvet.toml that the running app showed to be wrong (backlog 0963): that
//! the run showed it, never that the code did.

use super::*;

fn line(found_in_code: Option<bool>, shown_by_run: bool) -> ClaimLine {
    claim_line(&ResolvedClaim {
        condition: sv_frameworks::Condition::Sessions,
        claimed: Some(false),
        found_in_code,
        state: ClaimState::Contradicted,
        effective: Some(true),
        shown_by_run,
    })
}

#[test]
fn an_answer_the_run_showed_wrong_is_said_of_the_run_and_never_of_the_code() {
    for found_in_code in [None, Some(false)] {
        let line = line(found_in_code, true);
        assert_eq!(line.state, "contradicted");
        assert_eq!(line.claimed, Some(false));
        // What the code showed is passed on as it was.
        assert_eq!(line.found_in_code, found_in_code);
        assert_eq!(
            line.note,
            "The running app did this when `sv` ran it, so the requirements this would have switched off are \
             switched on. The run asked none of their questions, since stackvet.toml said they did not apply, so \
             they show as not assessed. The finding from the run says what it saw."
        );
        assert!(!line.note.contains("The code names"), "{}", line.note);
    }
}

#[test]
fn an_answer_the_code_contradicts_is_said_as_it_was() {
    // Whether or not a run showed it too: what in the code shows it is what the person can go and read.
    for shown_by_run in [false, true] {
        let line = line(Some(true), shown_by_run);
        assert!(
            line.note
                .starts_with("The code names something that usually means the app does this"),
            "{}",
            line.note
        );
        assert!(!line.note.contains("running app"), "{}", line.note);
    }
}
