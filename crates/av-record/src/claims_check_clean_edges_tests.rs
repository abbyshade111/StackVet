//! The edges of "`sv check` is clean" that no test stood on (backlog 0960, from the first weekly run of changed
//! lines): which words put the claim off, what "clean" must stand beside, how far it may be from the check's
//! name, which times can be compared, and which command is `sv check`.

use super::{put_off, runs_sv_check, second};
use crate::claims::{Kind, find};

fn says(text: &str) -> bool {
    find(text).iter().any(|f| f.kind == Kind::CheckClean)
}

#[test]
fn a_word_that_puts_a_claim_off_does_and_this_claim_s_own_words_do_not() {
    for word in [
        "not",
        "should",
        "will",
        "until",
        "failed",
        "fails",
        "shouldn't",
        "isn't",
    ] {
        assert!(put_off(word), "{word}");
    }
    // "`sv check` found no findings", "found nothing", "none": the claim's own words.
    for word in [
        "no", "nothing", "none", "check", "clean", "found", "stackvet",
    ] {
        assert!(!put_off(word), "{word}");
    }
}

#[test]
fn clean_says_it_only_as_how_the_check_came_out() {
    // The setup: said plainly, it is a claim.
    assert!(says("`sv check` came back clean."));
    assert!(says("`sv check` is clean now."));
    // After "a" or "the", it names a kind of thing, whatever follows.
    assert!(!says("`sv check` gave the clean."));
    assert!(!says("`sv check` left a clean with it."));
    // Before a word that is not one of the few that may follow, it describes that word.
    assert!(!says("`sv check` shows clean code."));
    assert!(!says("StackVet likes clean handlers."));
}

#[test]
fn four_words_may_stand_between_the_check_s_name_and_clean_and_no_more() {
    // "ran", "and", "it", "is": four.
    assert!(says("StackVet ran and it is clean."));
    // Five.
    assert!(!says("StackVet ran here and it is clean."));
    // The same the other way round.
    assert!(says("Clean, and so says the StackVet."));
    assert!(!says("Clean, and so says the whole StackVet."));
}

#[test]
fn a_time_is_compared_only_when_it_is_to_the_second_and_in_utc() {
    assert_eq!(second("2026-12-25T03:57:00Z"), Some("2026-12-25T03:57:00"));
    assert_eq!(
        second("2026-12-25T03:57:00.123Z"),
        Some("2026-12-25T03:57:00")
    );
    // Shaped right, and not in UTC.
    assert_eq!(second("2026-12-25T03:57:00+01:00"), None);
    assert_eq!(second("2026-12-25T03:57:00"), None);
    // In UTC, and not shaped right.
    assert_eq!(second("2026/12/25 03:57:00Z"), None);
    assert_eq!(second("yesterday afternoon, UTC, Z"), None);
    assert_eq!(second("T1Z"), None);
}

#[test]
fn sv_check_as_a_command_is_the_program_sv_and_then_check() {
    for command in [
        "sv check .",
        "cd app && sv check",
        "./target/debug/sv check --json",
        "C:\\tools\\sv.exe check",
    ] {
        assert!(runs_sv_check(command), "{command}");
    }
    for command in [
        "ls -la",
        "sv report .",
        "sv scope && cargo check",
        "cargo check",
        "git checkout sv",
        "check sv",
        "msv check",
        "",
    ] {
        assert!(!runs_sv_check(command), "{command}");
    }
}
