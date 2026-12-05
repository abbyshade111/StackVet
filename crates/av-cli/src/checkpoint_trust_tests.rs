//! `av checkpoint` says when it adds the owner's key to this computer's list of keys trusted for the app, as `sv review`
//! says it, and says nothing when the key was already there (backlog 0743).

use super::tests::Scratch;
use sv_check::signed::{SigningKey, TRUSTED_FILE};

const SAID: &str = "list of keys trusted for this app";

#[test]
fn the_first_checkpoint_says_it_named_the_key_as_trusted_and_the_next_does_not() {
    let s = Scratch::new("trust-said");
    SigningKey::make_in(&s.keys, None).unwrap();
    s.call("2026-12-04T10:00:00Z");
    let list = s.keys.join(TRUSTED_FILE);
    assert!(!list.exists(), "the setup: no list of trusted keys yet");

    let (done, said) = s.checkpoint("");
    assert_eq!(done, Ok(true), "{said}");
    let lines = std::fs::read_to_string(&list).expect("the key was added to the list");
    assert_eq!(
        lines.lines().filter(|l| !l.trim().is_empty()).count(),
        1,
        "{lines}"
    );
    assert!(
        said.contains(SAID) && said.contains(&list.display().to_string()),
        "it said nothing of the list: {said}"
    );

    // The key is on the list now: nothing is added, and nothing is said.
    s.call("2026-12-04T11:00:00Z");
    let (done, said) = s.checkpoint("");
    assert_eq!(done, Ok(true), "{said}");
    assert!(
        !said.contains(SAID),
        "it spoke of a line it did not add: {said}"
    );
    assert_eq!(
        std::fs::read_to_string(&list).unwrap(),
        lines,
        "the list changed again"
    );
}
