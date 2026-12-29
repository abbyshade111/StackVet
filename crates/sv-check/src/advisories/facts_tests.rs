//! What a finding about a known vulnerability says for a program (ADR-181). The tests that matter most hold the fixed
//! versions that would mislead: a program may close an item on one, so a version anything still calls affected is not named.

use super::super::{Advisory, Day, audit_against};
use crate::finding::{Finding, KnownVulnerability};
use crate::sbom::{Component, Sbom, VersionSource};
use sv_manifest::FixWithinDays;

const HIGH: &str = "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:N/A:N";

fn component(ecosystem: &str, version: &str, source: VersionSource) -> Component {
    Component {
        name: "lodash".into(),
        version: version.into(),
        ecosystem: ecosystem.into(),
        source,
    }
}

/// A record rated high and published on 1 January 2020, whose `affected` entries are these.
fn record(id: &str, aliases: &str, affected: &str) -> Advisory {
    serde_json::from_str(&format!(
        r#"{{"id":"{id}","aliases":[{aliases}],"summary":"A flaw.","published":"2020-01-01T00:00:00Z",
            "severity":[{{"type":"CVSS_V3","score":"{HIGH}"}}],"affected":[{affected}]}}"#
    ))
    .expect("the record parses")
}

/// One `affected` entry about lodash with these ranges, each a list of events.
fn affected(ranges: &[&str]) -> String {
    let ranges: Vec<String> = (ranges.iter())
        .map(|events| format!(r#"{{"type":"ECOSYSTEM","events":[{events}]}}"#))
        .collect();
    format!(
        r#"{{"package":{{"ecosystem":"npm","name":"lodash"}},"ranges":[{}]}}"#,
        ranges.join(",")
    )
}

fn between(introduced: &str, fixed: &str) -> String {
    format!(r#"{{"introduced":"{introduced}"}},{{"fixed":"{fixed}"}}"#)
}

/// The one finding about `component`, which each test needs before it says anything.
fn found(component: Component, records: &[Advisory]) -> (Finding, KnownVulnerability) {
    let frames = FixWithinDays {
        high: Some(30),
        ..FixWithinDays::default()
    };
    found_with(component, records, Some(&frames), Day::parse("2020-03-01"))
}

fn found_with(
    component: Component,
    records: &[Advisory],
    frames: Option<&FixWithinDays>,
    today: Option<Day>,
) -> (Finding, KnownVulnerability) {
    let sbom = Sbom {
        components: vec![component],
        ..Sbom::default()
    };
    let mut result = audit_against(&sbom, records, frames, today);
    assert_eq!(
        result.findings.len(),
        1,
        "the setup: one finding: {result:?}"
    );
    let finding = result.findings.remove(0);
    let facts = finding.vulnerability.clone().expect("it has the facts");
    (finding, facts)
}

fn fixed_in(version: &str, records: &[Advisory]) -> Vec<String> {
    found(component("npm", version, VersionSource::Locked), records)
        .1
        .fixed_in
}

#[test]
fn each_line_of_versions_has_its_fix_named_nearest_first() {
    // Written with the later line first, so the order is not the file's.
    let two_lines = [record(
        "GHSA-1",
        "",
        &affected(&[&between("2.0.0", "2.0.5"), &between("0", "1.2.3")]),
    )];
    assert_eq!(fixed_in("1.0.0", &two_lines), ["1.2.3", "2.0.5"]);
    // From 2.0.1, 1.2.3 is a step back, not a fix.
    assert_eq!(fixed_in("2.0.1", &two_lines), ["2.0.5"]);
}

#[test]
fn a_version_another_part_of_the_advisory_calls_affected_is_not_named() {
    let parts = [record(
        "GHSA-1",
        "",
        &format!(
            "{},{}",
            affected(&[&between("0", "1.2.3")]),
            affected(&[&between("1.2.0", "1.4.0")])
        ),
    )];
    assert_eq!(fixed_in("1.0.0", &parts), ["1.4.0"]);
}

#[test]
fn a_version_another_record_of_the_same_vulnerability_calls_affected_is_not_named() {
    let ours = || record("GHSA-1", r#""CVE-1""#, &affected(&[&between("0", "1.2.3")]));
    let other = |aliases: &str| record("PYSEC-1", aliases, &affected(&[&between("0", "1.2.4")]));
    let theirs = || other(r#""CVE-1""#);
    // Whichever of the two is read first.
    assert_eq!(fixed_in("1.0.0", &[ours(), theirs()]), ["1.2.4"]);
    assert_eq!(fixed_in("1.0.0", &[theirs(), ours()]), ["1.2.4"]);

    // The control: alone, the first record's version stands.
    assert_eq!(fixed_in("1.0.0", &[ours()]), ["1.2.3"]);
}

#[test]
fn a_version_listed_by_name_as_affected_is_not_named() {
    let listed = |version: &str| {
        let ranges = affected(&[&between("0", "2.0")]).replace(r#""npm""#, r#""PyPI""#);
        let entry = ranges.replacen('{', &format!(r#"{{"versions":["{version}"],"#), 1);
        let python = component("Python", "1.0", VersionSource::Locked);
        found(python, &[record("PYSEC-1", "", &entry)]).1.fixed_in
    };
    assert!(listed("2.0").is_empty());
    // The same version written another way.
    assert!(listed("2.0.0").is_empty());
    assert_eq!(listed("1.9"), ["2.0"], "the control");
}

#[test]
fn a_range_that_cannot_be_read_leaves_the_version_out() {
    let unread = r#"{"introduced":"1.0.0"},{"something-new":"9.9.9"}"#;
    let first = between("0", "1.2.3");
    assert!(
        fixed_in(
            "1.0.0",
            &[record("GHSA-1", "", &affected(&[&first, unread]))]
        )
        .is_empty()
    );
    assert_eq!(
        fixed_in("1.0.0", &[record("GHSA-1", "", &affected(&[&first]))]),
        ["1.2.3"],
        "the control"
    );
}

#[test]
fn commits_and_other_packages_versions_are_not_named_and_do_not_get_in_the_way() {
    let commits = r#"{"package":{"ecosystem":"npm","name":"lodash"},"ranges":[
        {"type":"GIT","events":[{"introduced":"0"},{"fixed":"9f8e7d6"}]},
        {"type":"SEMVER","events":[{"introduced":"0"},{"fixed":"1.2.3"}]}]}"#;
    let other = affected(&[&between("0", "7.0.0")]).replace("lodash", "lodash-es");
    let record = record("GHSA-1", "", &format!("{commits},{other}"));
    assert_eq!(fixed_in("1.0.0", &[record]), ["1.2.3"]);
}

#[test]
fn a_commit_that_reads_as_a_version_is_not_named() {
    // A commit's short name can be all digits, which Python reads as a version newer than any real one.
    let entry = r#"{"package":{"ecosystem":"PyPI","name":"lodash"},"versions":["1.0"],
        "ranges":[{"type":"GIT","events":[{"introduced":"0"},{"fixed":"7391827"}]}]}"#;
    let python = component("Python", "1.0", VersionSource::Locked);
    let (_, facts) = found(python, &[record("PYSEC-1", "", entry)]);
    assert!(facts.fixed_in.is_empty(), "{:?}", facts.fixed_in);
}

#[test]
fn none_named_says_it_does_not_mean_there_is_none() {
    let last = r#"{"introduced":"0"},{"last_affected":"1.9.0"}"#;
    let (finding, facts) = found(
        component("npm", "1.0.0", VersionSource::Locked),
        &[record("GHSA-1", "", &affected(&[last]))],
    );
    assert!(facts.fixed_in.is_empty());
    assert!(
        finding.fix.contains("does not mean there is none"),
        "{}",
        finding.fix
    );
}

#[test]
fn the_advice_names_the_same_versions_as_the_facts() {
    let fix = |ranges: &[&str]| {
        let c = component("npm", "1.0.0", VersionSource::Locked);
        found(c, &[record("GHSA-1", "", &affected(ranges))]).0.fix
    };
    let (one, two) = (between("0", "1.2.3"), between("2.0.0", "2.0.5"));
    assert!(fix(&[&one]).starts_with("Upgrade lodash to 1.2.3, which"));
    assert!(fix(&[&one, &two]).contains("(1.2.3, 2.0.5)"));
    // The same version named by two ranges is named once.
    let again = between("0.5.0", "1.2.3");
    assert!(fix(&[&one, &again]).starts_with("Upgrade lodash to 1.2.3, which"));
}

#[test]
fn the_dates_are_those_the_words_give() {
    let records = || {
        [record(
            "GHSA-1",
            r#""CVE-1""#,
            &affected(&[&between("0", "1.2.3")]),
        )]
    };
    let locked = || component("npm", "1.0.0", VersionSource::Locked);
    let (finding, late) = found(locked(), &records());
    assert_eq!(late.advisory, "GHSA-1");
    assert_eq!(
        (late.package.as_str(), late.version.as_str()),
        ("lodash", "1.0.0")
    );
    assert_eq!(late.ecosystem, "npm");
    assert!(late.installed && late.rated);
    assert_eq!(late.published.as_deref(), Some("2020-01-01"));
    assert_eq!(late.days_allowed, Some(30));
    assert_eq!(late.due.as_deref(), Some("2020-01-31"));
    assert_eq!(late.overdue, Some(true));
    assert_eq!(late.no_due_date, None);
    assert!(finding.description.contains("due by 2020-01-31"));

    // On its last day it is still in time.
    let frames = FixWithinDays {
        high: Some(30),
        ..FixWithinDays::default()
    };
    let last_day = Day::parse("2020-01-31");
    let (_, on_time) = found_with(locked(), &records(), Some(&frames), last_day);
    assert_eq!(on_time.overdue, Some(false));
    assert_eq!(on_time.due.as_deref(), Some("2020-01-31"));
}

#[test]
fn with_no_time_frame_there_is_no_due_date_and_the_reason_is_given() {
    let records = [record("GHSA-1", "", &affected(&[&between("0", "1.2.3")]))];
    let locked = component("npm", "1.0.0", VersionSource::Locked);
    let (finding, facts) = found_with(locked, &records, None, Day::parse("2020-03-01"));
    let why = facts.no_due_date.clone().expect("the reason");
    assert!(
        finding.description.contains(&why),
        "{}",
        finding.description
    );
    assert_eq!(
        facts.published.as_deref(),
        Some("2020-01-01"),
        "it is known"
    );

    // A program must not read "not late" from it: the three are absent, not false or empty.
    let json = serde_json::to_value(&facts).unwrap();
    for absent in ["due", "overdue", "days_allowed"] {
        assert!(json.get(absent).is_none(), "{absent}: {json}");
    }
}

#[test]
fn a_version_only_asked_for_and_a_missing_rating_are_said() {
    let mut unrated = record("GHSA-1", "", &affected(&[&between("0", "1.2.3")]));
    unrated.severity.clear();
    let declared = component("npm", "1.0.0", VersionSource::Declared);
    let (_, facts) = found(declared, &[unrated]);
    assert!(!facts.installed);
    assert!(!facts.rated);
    assert_eq!(facts.days_allowed, Some(30), "the shortest time set");
}

#[test]
fn every_other_name_is_given_once() {
    let entry = affected(&[&between("0", "1.2.3")]);
    let records = [
        record("GHSA-1", r#""CVE-1","GHSA-2""#, &entry),
        record("GHSA-2", r#""CVE-1""#, &entry),
        record("GHSA-3", r#""CVE-1""#, &entry),
    ];
    let (_, facts) = found(component("npm", "1.0.0", VersionSource::Locked), &records);
    assert_eq!(facts.advisory, "GHSA-1");
    assert_eq!(facts.also_named, ["CVE-1", "GHSA-2", "GHSA-3"]);
}
