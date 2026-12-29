//! An entry about one of ConfigVet's findings, which `cv check` reads and only `sv review` can record (backlog 0903): the
//! person is sent to `cv`'s report, is told when it ends, and what they record is sealed as `cv` checks it.

use super::tests::{HEAD, Scratch, WHY, with_app};
use sv_check::advisories::Day;

const RULE: &str = "cv.container-root";

/// The app with a Dockerfile running as root, and the AI coding tool's proposal about that line.
fn app(name: &str) -> Scratch {
    let s = Scratch::new(name);
    std::fs::write(s.app().join("Dockerfile"), "FROM alpine:3.20\nUSER root\n").unwrap();
    let named = sv_check::review::fingerprint_now(&s.app(), RULE, "Dockerfile", 2).unwrap();
    with_app(
        &s,
        &format!(
            "{HEAD}\n[[finding-review]]\nrule = \"{RULE}\"\nfile = \"Dockerfile\"\nfingerprint = \"{named}\"\n\
             verdict = \"false-alarm\"\nwhy = \"{WHY}\"\nby = \"ai-tool\"\n"
        ),
    );
    s
}

#[test]
fn a_configvet_finding_is_asked_about_as_one_and_its_false_alarm_ends_after_90_days() {
    let s = app("configvet-ask");
    let out = s.run("\n").1;
    assert!(out.contains("Line 2: USER root"), "the setup: {out}");
    assert!(
        out.contains("Found by `cv check`, not by `sv`: read what it found in `security.md`"),
        "{out}"
    );
    let day = Day::today().unwrap().plus(90).show();
    assert!(
        out.contains(&format!("How long it lasts: 90 days, to {day}, or until")),
        "{out}"
    );
}

#[test]
fn what_is_recorded_for_a_configvet_finding_carries_a_seal_that_holds() {
    let s = app("configvet-record");
    let (result, out) = s.run("Sam Lee\nyes\n");
    result.unwrap();
    assert!(out.contains("Recorded as Sam Lee's decision"), "{out}");
    let manifest = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    let entry = &manifest.finding_review[0];
    assert_eq!(entry.rule, RULE);
    let fields = sv_check::seal::finding_review_fields(entry);
    s.checker()
        .check(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
        .expect("the seal holds");
}
