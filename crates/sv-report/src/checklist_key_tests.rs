//! What the checklist asks about a key in a file git ignores and no commit holds (backlog 0994).

use super::*;

#[test]
fn a_key_that_is_only_on_this_computer_is_not_asked_out_of_the_code() {
    let mut report = empty_report(Vec::new());
    let mut here = finding(
        "secrets.private-key-block",
        "Private key found in a file",
        sv_check::Severity::Critical,
        "keys/signing.pem",
    );
    here.fix = format!("{}: more.", sv_check::finding::KEY_ONLY_ON_THIS_COMPUTER);
    let mut committed = here.clone();
    committed.fix = "Remove the key from the file.".into();
    committed.location.file = "config.py".into();
    committed.fingerprint = "v2-other".into();
    report.findings = vec![here, committed];
    let lines = checklist::lines(&report);
    let at = |place: &str| -> Vec<&Line> {
        lines
            .iter()
            .filter(|l| l.place.as_deref() == Some(place))
            .collect()
    };
    // Each once, and each still a line to do: this one with something that can be done.
    let (here, committed) = (at("keys/signing.pem:7"), at("config.py:7"));
    assert_eq!((here.len(), committed.len()), (1, 1), "{lines:?}");
    assert!(
        here[0]
            .what
            .starts_with("Give the live app a key of its own")
    );
    assert!(!here[0].what.contains("no longer secret"), "{here:?}");
    assert_eq!(here[0].requirements, ["V13.3.1"]);
    assert!(!here[0].tick, "the next report settles it");
    assert!(
        committed[0]
            .what
            .starts_with("Take the key out of the code")
    );
}
