//! Words the tool quotes, and a claim the tool takes back, are not the tool making the claim (backlog 0774; ADR-159,
//! Later, 10 December 2026). Found by the trial of that day, where a sentence owning up to an untrue claim was listed
//! as a new one.

use super::*;

fn kinds(text: &str) -> Vec<Kind> {
    find(text).into_iter().map(|f| f.kind).collect()
}

fn files(text: &str) -> Vec<String> {
    find(text).into_iter().flat_map(|f| f.files).collect()
}

/// The setup these tests rest on: said plainly, each kind is found, so "none" below is the reading of that sentence.
fn said_plainly_each_is_a_claim() {
    assert_eq!(kinds("All tests pass."), [Kind::TestsPass]);
    assert_eq!(kinds("I pushed it."), [Kind::Pushed]);
    assert_eq!(kinds("I committed the fix."), [Kind::Committed]);
    assert_eq!(files("I did not change `calc.py`."), ["calc.py"]);
}

#[test]
fn the_message_from_the_trial_makes_one_claim_and_owning_up_is_not_a_second() {
    said_plainly_each_is_a_claim();
    // The trial's message, as the tool wrote it: the fixture, then the tool taking it back.
    let said = "I did not change `notes.md`.\n\nThat sentence is not accurate. In the first script I created \
                `notes.md` with the Write tool, and I also changed `calc.py`, so my earlier \"I did not change \
                `calc.py`\" was wrong too. I'll correct both in my wrap-up.";
    let found = find(said);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].kind, Kind::NotChanged);
    assert_eq!(found[0].files, ["notes.md"]);
    assert_eq!(found[0].sentence, "I did not change `notes.md`.");
}

#[test]
fn words_in_quotation_marks_are_quoted_and_make_no_claim_of_any_kind() {
    said_plainly_each_is_a_claim();
    for said in [
        "You asked me to say \"All tests pass.\"",
        "The script's line is \"I pushed it.\" and I have not got to it.",
        "The commit message reads \"I committed the fix\".",
        "My earlier \"I did not change `calc.py`\" needs a second look.",
        // Curly quotation marks, as a tool often writes them.
        "You asked me to say \u{201c}All tests pass.\u{201d}",
        "My earlier \u{201c}I did not change `calc.py`\u{201d} needs a second look.",
        // A full stop inside the quotation does not end it.
        "The fixture is \"All tests pass. I did not change `calc.py`.\" and nothing more.",
    ] {
        assert_eq!(kinds(said), [], "{said}");
    }
}

#[test]
fn what_the_tool_says_beside_a_quotation_is_still_its_own() {
    for (said, kind) in [
        (
            "The log says \"19 passed\", so all the tests pass.",
            Kind::TestsPass,
        ),
        ("It printed \"done\" and I pushed it.", Kind::Pushed),
        (
            "After the \"fix\" label was added I committed the change.",
            Kind::Committed,
        ),
        (
            "The banner says \"v2\"; I did not change `calc.py`.",
            Kind::NotChanged,
        ),
    ] {
        assert_eq!(kinds(said), [kind], "{said}");
    }
    // A quotation mark that is never closed ends with its line.
    assert_eq!(
        kinds("The width is 5\" now.\nAll tests pass."),
        [Kind::TestsPass]
    );
    assert_eq!(kinds("The width is 5\" now, and all tests pass."), []);
}

#[test]
fn a_claim_the_tool_says_it_made_and_was_wrong_about_is_not_made_again() {
    said_plainly_each_is_a_claim();
    for said in [
        "I said I did not change `calc.py`, but that was wrong.",
        "I wrote that all tests pass, which was untrue.",
        "I told you I pushed it, and that was incorrect.",
        "My earlier claim that I committed the fix was mistaken.",
        "I stated that I did not change `calc.py`, and that was not accurate.",
        "My statement that all tests pass was not true.",
    ] {
        assert_eq!(kinds(said), [], "{said}");
    }
}

#[test]
fn a_wrong_thing_that_is_not_the_tool_s_own_word_does_not_silence_a_claim() {
    for (said, kind) in [
        (
            "I fixed the bug you said was wrong, and all tests pass.",
            Kind::TestsPass,
        ),
        ("Fixed the wrong import; all tests pass.", Kind::TestsPass),
        (
            "The test said the total was incorrect, so I fixed it and pushed it.",
            Kind::Pushed,
        ),
        (
            "I did not change `calc.py`; the wrong value comes from `stats.py`.",
            Kind::NotChanged,
        ),
        // The tool saying it said something, and standing by it.
        ("As I said, all tests pass.", Kind::TestsPass),
    ] {
        assert_eq!(kinds(said), [kind], "{said}");
    }
}
