//! The words for what the session's own file marks (backlog 0798 and 0804): one mark, several for one call asked
//! about more than once, and a call that went unanswered both after an asking and with none.

use super::*;
use av_record::marks::Says;

#[test]
fn a_call_that_went_unanswered_with_and_without_an_asking_is_counted_each_way() {
    let both = mark_words(&Says::NotSaidWhich {
        askings: 1,
        unasked: 2,
        refused: 1,
        stopped: 0,
        helper: None,
    });
    assert_eq!(
        both,
        "This call went unanswered 3 times in its session (1 after you were asked, 2 with no asking), and the \
         session's own file marks 1 as refused before it ran and 0 as stopped while it was running: which time each \
         mark is for cannot be said"
    );
    let unasked_only = mark_words(&Says::NotSaidWhich {
        askings: 0,
        unasked: 2,
        refused: 0,
        stopped: 1,
        helper: None,
    });
    assert!(
        unasked_only.starts_with(
            "This call went unanswered 2 times in its session (each time with no asking), and"
        ) && unasked_only
            .contains("marks 0 as refused before it ran and 1 as stopped while it was running"),
        "{unasked_only}"
    );
    // Asked about each time: the words are the ones a report has used since backlog 0798.
    let asked_only = mark_words(&Says::NotSaidWhich {
        askings: 2,
        unasked: 0,
        refused: 1,
        stopped: 0,
        helper: None,
    });
    assert!(
        asked_only.starts_with("This call was asked for 2 times with no run after, and")
            && asked_only.ends_with("which asking each is cannot be said"),
        "{asked_only}"
    );
    assert!(
        mark_words(&Says::Refused {
            line: 4,
            helper: None
        })
        .contains("one you refused before it ran (line 4 of that file)")
    );
    assert!(
        mark_words(&Says::StoppedDuringRun {
            line: 9,
            helper: None
        })
        .contains("stopped while it was running")
    );
}
