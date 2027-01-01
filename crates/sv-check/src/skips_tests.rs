use super::Skips;

#[test]
fn each_line_is_kept_in_the_order_it_was_said() {
    let mut first = Skips::default();
    first.skip("V6.2.1", "there is no sign-up form".to_owned());
    let mut more = Skips::default();
    more.skip("V3.4.1, V3.4.2", "the app did not answer");
    first.extend(more);
    let read: Vec<(&str, &str)> = first
        .iter()
        .map(|(what, why)| (what.as_str(), why.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("V6.2.1", "there is no sign-up form"),
            ("V3.4.1, V3.4.2", "the app did not answer"),
        ]
    );
}

/// A line with no reason would read, in the report, as a gap nobody can act on.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "says what and why")]
fn a_line_with_no_reason_is_refused() {
    Skips::default().skip("V6.2.1", " ");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "says what and why")]
fn a_line_about_nothing_is_refused() {
    Skips::default().skip("", "the app did not answer");
}
