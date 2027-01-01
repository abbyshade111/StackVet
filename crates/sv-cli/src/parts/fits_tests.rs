//! An answer given whole keeps room for the list of where the app's text is in it, added after it is measured
//! (ADR-030, 25 December 2026; backlog 0988).

use super::*;

/// An answer's text of `size` bytes.
fn of(size: usize) -> Told {
    let words: &'static str = "x".repeat(size).leak();
    told(|out| out.say(&[&words]))
}

/// A structured result that is `size` bytes as compact JSON.
fn sized(size: usize) -> Value {
    let made = json!("x".repeat(size - 2));
    assert_eq!(made.to_string().len(), size, "the setup");
    made
}

#[test]
fn the_structured_result_leaves_room_for_what_is_added_to_it() {
    let most = ANSWER_BUDGET - APP_TEXT_ROOM;
    assert!(fits_whole(&of(0), &sized(most)));
    assert!(!fits_whole(&of(0), &sized(most + 1)));
    // Nothing is added to the text.
    assert!(fits_whole(&of(ANSWER_BUDGET), &sized(10)));
    assert!(!fits_whole(&of(ANSWER_BUDGET + 1), &sized(10)));
}

/// Both answers given whole are measured this way: the check that says only what changed was measured without the room.
#[test]
fn no_answer_is_measured_against_the_budget_by_itself() {
    for (name, source) in [
        ("mcp/tools.rs", include_str!("../mcp/tools.rs")),
        ("parts.rs", include_str!("../parts.rs")),
    ] {
        let by_itself = source.matches("<= ANSWER_BUDGET").count()
            + source.matches("<= crate::parts::ANSWER_BUDGET").count();
        assert_eq!(by_itself, if name == "parts.rs" { 2 } else { 0 }, "{name}");
    }
}
