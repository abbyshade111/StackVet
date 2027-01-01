//! `line_of` counts from 1, and is the line a finding names.

use super::*;

#[test]
fn the_first_line_is_line_one_and_a_newline_ends_its_line() {
    let text = "one\ntwo\n\nfour é\n";
    assert_eq!(line_of(text, 0), 1);
    assert_eq!(
        line_of(text, 3),
        1,
        "the newline itself is on the line it ends"
    );
    assert_eq!(line_of(text, 4), 2);
    assert_eq!(line_of(text, 8), 3, "an empty line is a line");
    assert_eq!(line_of(text, text.find('é').unwrap()), 4);
    assert_eq!(
        line_of(text, text.len()),
        5,
        "the end of a text that ends in a newline is the next line"
    );
    assert_eq!(line_of("", 0), 1);
}

/// Letters of one, two, three, and four bytes, so that a cut at a fixed distance lands inside each of them.
const MIXED: &str = "aé“🔑b日 é";

#[test]
fn a_look_back_or_ahead_is_cut_where_a_letter_begins() {
    let starts: Vec<usize> = MIXED.char_indices().map(|(at, _)| at).collect();
    let inside = |at: usize| !MIXED.is_char_boundary(at);
    let mut cut_inside = 0;
    for &at in &starts {
        for most in 0..=MIXED.len() + 3 {
            let before = just_before(MIXED, at, most);
            assert!(before.len() <= most && MIXED[..at].ends_with(before));
            // No letter that would have fitted is left out.
            let next = MIXED[..at - before.len()].chars().next_back();
            assert!(next.is_none_or(|c| before.len() + c.len_utf8() > most));

            let after = just_after(MIXED, at, most);
            assert!(after.len() <= most && MIXED[at..].starts_with(after));
            let next = MIXED[at + after.len()..].chars().next();
            assert!(next.is_none_or(|c| after.len() + c.len_utf8() > most));

            cut_inside += usize::from(at >= most && inside(at - most));
            cut_inside += usize::from(at + most < MIXED.len() && inside(at + most));
        }
    }
    assert!(cut_inside > 20, "the sample never cut inside a letter");
}

#[test]
fn a_place_past_the_end_is_the_end() {
    assert_eq!(line_of("a\nb", 9), 2);
    assert_eq!(just_before("aé", 9, 2), "é");
    assert_eq!(just_after("aé", 9, 2), "");
}
