//! An app that only turns requests away is not said to have been stopped by one (backlog 1090): a rate limiter's 429 was
//! reported as "Something the app was sent stopped it".

use super::*;

fn up(after: &str) -> Liveness {
    Liveness {
        after: after.into(),
        status: "running".into(),
        restarts: 0,
        exit_code: 0,
        out_of_memory: false,
        answered: true,
        turned_away: None,
    }
}

/// Up, and its health path answered with `status`.
fn away(after: &str, status: u16) -> Liveness {
    Liveness {
        answered: false,
        turned_away: Some(status),
        ..up(after)
    }
}

fn silent(after: &str) -> Liveness {
    Liveness {
        answered: false,
        ..up(after)
    }
}

fn judged(readings: &[Liveness]) -> Evidence {
    evaluate(&[], &[], &[], readings)
}

#[test]
fn an_app_that_is_up_and_gives_no_page_is_neither_blamed_nor_credited() {
    for (status, words) in [
        (429, "its rate limiter was turning `sv` away"),
        (500, "The answer was 500."),
        (503, "The answer was 503."),
        (403, "The answer was 403."),
        (301, "The answer was 301."),
    ] {
        // Whichever reading it was: a later page does not make up for it, nor an earlier one.
        for readings in [
            [up("a"), away("the last questions", status)],
            [away("the last questions", status), up("b")],
        ] {
            let out = judged(&readings);
            assert!(out.findings.is_empty(), "{status}: {:?}", out.findings);
            assert!(out.verified.is_empty(), "{status}: {:?}", out.verified);
            let [(requirement, why)] = out.not_assessed.as_slice() else {
                panic!("{status}: {:?}", out.not_assessed)
            };
            assert_eq!(requirement, "V16.5.4");
            assert!(
                why.starts_with("After the last questions, the app was running and answered")
                    && why.contains(words),
                "{why}"
            );
            assert!(!why.contains("stopped it"), "{why}");
        }
    }
}

/// What an answer could hide: an app that really went down is found, whatever else a reading says.
#[test]
fn an_app_that_went_down_is_found_whatever_was_answered_before_or_in_its_place() {
    let exited = Liveness {
        status: "exited".into(),
        exit_code: 1,
        ..silent("b")
    };
    // It came back, and answers with its rate limiter: the restart is what matters.
    let restarted = Liveness {
        restarts: 1,
        ..away("b", 429)
    };
    for (last, words) in [
        (exited, "exit code 1"),
        (restarted, "restarted 1"),
        (silent("b"), "no longer answered"),
        (away("b", 502), "answered 502, which a server in front"),
        (away("b", 504), "answered 504, which a server in front"),
    ] {
        // Turned away after the first questions, and down after the next: the first does not settle it.
        let out = judged(&[away("a", 429), last]);
        let [found] = out.findings.as_slice() else {
            panic!("{words}: {:?}", out.findings)
        };
        assert_eq!(found.rule_id, STAYED_UP);
        assert!(found.description.contains(words), "{}", found.description);
        assert_eq!(found.evidence, ["liveness-2"]);
        assert!(out.verified.is_empty() && out.not_assessed.is_empty());
    }
}
