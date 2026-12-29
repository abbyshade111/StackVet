//! ADR-180: the last day is inside, the day after is not, and the warning begins 30 days before and not 31.

use super::*;
use crate::review::{ACCEPTED_RISK, FALSE_ALARM};

fn day(text: &str) -> Day {
    Day::parse(text).unwrap()
}

#[test]
fn the_warning_begins_thirty_days_before_and_ends_with_the_last_day() {
    let last = day("2026-12-31");
    for (today, is_soon, has_lapsed) in [
        ("2026-11-30", false, false),
        ("2026-12-01", true, false),
        ("2026-12-31", true, false),
        ("2027-01-01", false, true),
    ] {
        assert_eq!(soon(last, day(today)), is_soon, "{today}");
        assert_eq!(lapsed(last, day(today)), has_lapsed, "{today}");
    }
}

#[test]
fn a_false_alarm_on_a_line_has_no_last_day_and_an_accepted_risk_always_has_one() {
    let on = day("2026-10-01");
    let ninety = Some(day("2026-12-30"));
    assert_eq!(of_a_verdict(ACCEPTED_RISK, "ast.x", 4, on), ninety);
    assert_eq!(of_a_verdict(FALSE_ALARM, "ast.x", 4, on), None);
    assert_eq!(of_a_verdict(FALSE_ALARM, "ast.x", 0, on), ninety);
    assert_eq!(of_a_verdict(FALSE_ALARM, "advisory.x", 4, on), ninety);
    // One of ConfigVet's, on a line, ends by the calendar too: it may rest on other lines (backlog 0903).
    assert_eq!(of_a_verdict(FALSE_ALARM, "cv.x", 4, on), ninety);
    assert_eq!(of_a_verdict(FALSE_ALARM, "cvx.x", 4, on), None);
}

#[test]
fn a_confirmation_ends_with_the_check_it_confirms_when_that_is_sooner() {
    let on = day("2026-10-01");
    assert_eq!(of_a_confirmation(on, None), day("2026-12-30"));
    assert_eq!(
        of_a_confirmation(on, Some(day("2026-09-01"))),
        day("2026-11-30")
    );
    assert_eq!(
        of_a_confirmation(on, Some(day("2026-10-20"))),
        day("2026-12-30")
    );
}

/// What the report says of a confirmation is that day too, not only the one it would have by itself.
#[test]
fn the_credit_for_a_confirmation_carries_the_sooner_day() {
    use crate::confirm::{DESIGN_CONFIRMED, HAND_CONFIRMED, Holds, credit};
    use crate::verified::Word;
    let stated = crate::Verified::new("hand.stated-by-ai", &["V1.1.1"], "a scope".to_owned())
        .in_the_words(Word {
            on: Some("2026-09-01".into()),
            ..Word::default()
        });
    let holds = Holds {
        who: "Sam Lee".into(),
        on: day("2026-10-01"),
        how: "What was seen.".into(),
    };
    let until = |check: &str| {
        credit(&stated, check, &holds, &crate::seal::Sealed::Here)
            .word
            .and_then(|w| w.until)
    };
    assert_eq!(until(HAND_CONFIRMED).as_deref(), Some("2026-11-30"));
    // An answer to a design question does not lapse, so its day, if it has one, ends nothing.
    assert_eq!(until(DESIGN_CONFIRMED).as_deref(), Some("2026-12-30"));
}
