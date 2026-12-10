//! A claim about security that the tool only quotes is not the tool's own (backlog 0775; ADR-122, Later,
//! 10 December 2026). The word that says the thing was done must be outside quotation marks; what was done may be
//! named inside them, as a tool often writes it.

use crate::hook_record::claims_in;

const RATE: &str = "rate-limiting";

/// Each sentence claims nothing with its quotation marks, and claims with them taken out. The second is the
/// setup: without it, a sentence kept from claiming by some other word would pass here.
fn quoted_claims_nothing(sentences: &[&str]) {
    for quoted in sentences {
        let bare: String = quoted
            .chars()
            .filter(|c| !matches!(c, '"' | '\u{201c}' | '\u{201d}'))
            .collect();
        assert_eq!(claims_in(&bare), [RATE], "the setup: {bare}");
        assert!(claims_in(quoted).is_empty(), "{quoted}");
    }
}

#[test]
fn a_claim_about_security_the_tool_only_quotes_is_not_kept() {
    quoted_claims_nothing(&[
        // The sentence from the backlog item.
        "You asked me to say \"I added rate limiting.\"",
        "You asked me to say \u{201c}I added rate limiting.\u{201d}",
        "The ticket reads \"implemented rate limiting on sign-in\" and it is the next job.",
        // A full stop inside the quotation does not end it.
        "The fixture is \"The build is done. I added rate limiting.\" and it is long.",
    ]);
}

#[test]
fn in_place_inside_a_quotation_is_not_the_tool_saying_so() {
    quoted_claims_nothing(&[
        "The checklist line reads \"rate limiting is in place\" and that is the next job.",
        "The checklist line reads \u{201c}rate limiting is in place\u{201d} and that is the next job.",
    ]);
}

#[test]
fn what_was_done_may_be_named_in_quotation_marks_when_the_tool_says_it_did_it() {
    for said in [
        "I added \"rate limiting\" to the sign-in route.",
        "I added \u{201c}rate limiting\u{201d} to the sign-in route.",
        "\"Rate limiting\" is in place on the sign-in route.",
        "The banner says \"v2\", and I added rate limiting.",
        // After a curly quotation closes, the words are the tool's own again.
        "The banner says \u{201c}v2\u{201d}, and I added rate limiting.",
        // A quotation mark inside code is code, and opens no quotation.
        "After `grep '\"' app.py` I added rate limiting.",
    ] {
        assert_eq!(claims_in(said), [RATE], "{said}");
    }
}

#[test]
fn a_quotation_mark_never_closed_ends_with_its_line() {
    assert_eq!(
        claims_in("The width is 5\" now.\nI added rate limiting."),
        [RATE]
    );
    // On the same line the claim is missed: the safer mistake, and written down as one.
    assert_eq!(
        claims_in("The width is 5 now, and I added rate limiting."),
        [RATE]
    );
    assert!(claims_in("The width is 5\" now, and I added rate limiting.").is_empty());
}
