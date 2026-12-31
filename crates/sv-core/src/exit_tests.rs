use super::*;

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

fn asked(attention: Option<Severity>, not_assessed: bool) -> FailOn {
    FailOn {
        attention,
        not_assessed,
    }
}

/// Whichever way two are given, and in either order, both count, and of two bars the lower.
#[test]
fn what_is_asked_for_twice_is_added_up() {
    use Severity::{Critical, High, Info, Low};
    for (one, other, both) in [
        ("attention", "not-assessed", asked(Some(Low), true)),
        ("attention:high", "not-assessed", asked(Some(High), true)),
        (
            "attention:high",
            "attention:critical",
            asked(Some(High), false),
        ),
        (
            "attention:low",
            "attention:critical",
            asked(Some(Low), false),
        ),
        ("any", "attention:critical", asked(Some(Low), true)),
        ("any", "attention:info", asked(Some(Info), true)),
        ("not-assessed", "not-assessed", asked(None, true)),
        (
            "attention:critical",
            "attention:critical",
            asked(Some(Critical), false),
        ),
    ] {
        for (a, b) in [(one, other), (other, one)] {
            assert_eq!(FailOn::parse(&format!("{a},{b}")), Ok(both), "{a},{b}");
            let args = words(&["--fail-on", a, "app", "--fail-on", b]);
            assert_eq!(FailOn::take(&args), Ok((both, words(&["app"]))), "{a} {b}");
        }
    }
}

#[test]
fn a_word_there_is_not_is_refused_wherever_it_stands() {
    for value in [
        "",
        "atention",
        "attention,",
        "attention,nope",
        "nope,attention",
        "attention:",
        "attention:worst",
        "not-assessed:high",
    ] {
        assert!(FailOn::parse(value).is_err(), "{value}");
    }
}

#[test]
fn a_finding_counts_at_the_bar_and_above_it() {
    let high = asked(Some(Severity::High), false);
    for (severity, counts) in [
        (Severity::Critical, true),
        (Severity::High, true),
        (Severity::Medium, false),
        (Severity::Info, false),
    ] {
        assert_eq!(high.attention_for([severity]), counts, "{severity:?}");
    }
    assert!(!high.attention_for([]));
    // Nothing asked for, nothing counts, however bad.
    assert!(!asked(None, true).attention_for([Severity::Critical]));
}

#[test]
fn the_four_numbers_are_the_ones_every_pipeline_was_told() {
    assert_eq!((CLEAN, ATTENTION, NOT_ASSESSED, FAILED), (0, 1, 2, 3));
}
