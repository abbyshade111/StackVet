//! Java, .NET, Dart, and Swift packages compared with known vulnerabilities (backlog 0892; ADR-189): what is found, and
//! which clean results are counted.

use super::*;
use crate::sbom::VersionSource;

const GRADLE: &str = "Java (Gradle)";
const NET: &str = sv_scan::ecosystems::NUGET;
const DART: &str = sv_scan::ecosystems::PUB;
const SWIFT: &str = sv_scan::ecosystems::SWIFT;

fn package(ecosystem: &str, name: &str, version: &str) -> Component {
    Component {
        name: name.into(),
        version: version.into(),
        ecosystem: ecosystem.into(),
        source: VersionSource::Locked,
    }
}

fn of(components: Vec<Component>) -> Sbom {
    Sbom {
        components,
        ..Default::default()
    }
}

fn record(id: &str, osv: &str, name: &str, introduced: &str, fixed: &str) -> Advisory {
    serde_json::from_value(serde_json::json!({
        "id": id, "summary": "x", "published": "2026-12-01T00:00:00Z",
        "affected": [{"package": {"ecosystem": osv, "name": name},
            "ranges": [{"type": "ECOSYSTEM", "events": [{"introduced": introduced}, {"fixed": fixed}]}]}]
    }))
    .unwrap()
}

/// One record for each kind.
fn database() -> Vec<Advisory> {
    vec![
        record(
            "J",
            "Maven",
            "org.apache.logging.log4j:log4j-core",
            "2.0-beta9",
            "2.15.0",
        ),
        record("N", "NuGet", "Newtonsoft.Json", "0", "13.0.1"),
        record("D", "Pub", "http", "0", "0.13.3"),
        record("S", "SwiftURL", "github.com/apple/swift-nio", "0", "2.39.1"),
    ]
}

const LOG4J: &str = "org.apache.logging.log4j:log4j-core";

#[test]
fn a_vulnerable_package_of_each_kind_is_found_and_the_fixed_one_is_not() {
    for (kind, name, bad, good) in [
        (GRADLE, LOG4J, "2.14.1", "2.15.0"),
        ("Java (Maven)", LOG4J, "2.15.0-rc1", "2.17.1"),
        (NET, "newtonsoft.json", "12.0.3", "13.0.1"),
        (DART, "http", "0.13.2+1", "0.13.3"),
        (SWIFT, "github.com/Apple/swift-nio", "2.39.0", "2.39.1"),
    ] {
        let found = audit(&of(vec![package(kind, name, bad)]), &database());
        assert_eq!(found.findings.len(), 1, "{kind} {bad}");
        let facts = found.findings[0].vulnerability.as_ref().unwrap();
        assert_eq!(facts.fixed_in.len(), 1, "{kind}: {facts:?}");
        let clean = audit(&of(vec![package(kind, name, good)]), &database());
        assert!(clean.findings.is_empty(), "{kind} {good}");
        assert!(
            clean.uncovered.is_empty() && clean.uncomparable.is_empty(),
            "{kind}"
        );
    }
}

#[test]
fn a_clean_result_counts_for_java_and_dotnet_and_never_for_dart_or_swift() {
    for (kind, runs_on) in [
        (GRADLE, "what the app runs on: the Java runtime"),
        (
            NET,
            "what the app runs on: .NET and ASP.NET Core themselves",
        ),
    ] {
        let clean = audit(&of(vec![package(kind, "a:b", "1.0")]), &database());
        assert_eq!(clean.verified.len(), 1, "{kind}");
        assert!(
            clean.verified[0].scope.contains(runs_on),
            "{}",
            clean.verified[0].scope
        );
        assert_eq!(clean.few_records_said(), None);
    }
    for kind in [DART, SWIFT] {
        // Beside an npm app that is clean, too: the claim is about the whole app.
        let mut all = database();
        all.push(record("P", "npm", "lodash", "0", "4.17.20"));
        let packages = vec![
            package(kind, "a", "1.0.0"),
            package("npm", "left-pad", "1.3.0"),
        ];
        let clean = audit(&of(packages), &all);
        assert!(
            clean.findings.is_empty() && clean.verified.is_empty(),
            "{kind}"
        );
        let said = clean.few_records_said().unwrap();
        assert!(
            said.contains(&format!("only 1 record about {kind}")),
            "{said}"
        );
        // One shared with another kind is counted, and one taken back is not.
        let osv = osv_ecosystem(kind).unwrap();
        for (id, withdrawn) in [("Q", None), ("W", Some("2026-12-02T00:00:00Z".to_owned()))] {
            let mut shared = record(id, "npm", "q", "0", "2.0.0");
            shared
                .affected
                .extend(record(id, osv, "q", "0", "2.0.0").affected);
            shared.withdrawn = withdrawn;
            all.push(shared);
        }
        let read = audit(&of(vec![package(kind, "a", "1.0.0")]), &all);
        let said = read.few_records_said().unwrap();
        assert!(
            said.contains(&format!("only 2 records about {kind}")),
            "{said}"
        );
    }
}

/// Ways a clean Java result could look right when it is not (ADR-169).
#[test]
fn what_only_looks_like_a_clean_java_or_dotnet_app_is_not_counted() {
    let clean = |sbom: Sbom, database: &[Advisory]| audit(&sbom, database).verified.len();
    let good = || of(vec![package(GRADLE, "a:b", "1.0")]);
    assert_eq!(clean(good(), &database()), 1, "the setup");

    let mut asked_for = good();
    asked_for.components[0].source = VersionSource::Declared;
    assert_eq!(clean(asked_for, &database()), 0, "asked for, not installed");

    let mut another_unread = good();
    another_unread
        .unread
        .push((NET.into(), "no lockfile".into()));
    assert_eq!(
        clean(another_unread, &database()),
        0,
        "a project beside it with none"
    );

    // A record that also names a Java package is in another kind's download: it is no list of Java's.
    let mut shared = record("X", "npm", "x", "0", "2.0.0");
    shared
        .affected
        .extend(record("Y", "Maven", "c:d", "0", "2.0").affected);
    assert_eq!(clean(good(), &[shared]), 0, "a list about something else");

    let odd = of(vec![
        package(GRADLE, "a:b", "1.0"),
        package(GRADLE, LOG4J, "${log4j}"),
    ]);
    let read = audit(&odd, &database());
    assert_eq!((read.verified.len(), read.uncomparable.len()), (0, 1));
}

#[test]
fn a_short_list_is_not_called_old() {
    let today = Day::parse("2026-12-30");
    let old = |kind: &str, osv: &str| {
        let mut r = record("O", osv, "a", "0", "1.0.0");
        r.published = Some("2026-10-01T00:00:00Z".into());
        grown_old(&of(vec![package(kind, "a", "1.0.0")]), &[r], today).len()
    };
    assert_eq!(
        (
            old(GRADLE, "Maven"),
            old(DART, "Pub"),
            old(SWIFT, "SwiftURL")
        ),
        (1, 0, 0)
    );
}

/// Maven has no lockfile to reinstall from, so nobody is told to.
#[test]
fn what_is_only_asked_for_is_not_to_be_reinstalled_from_a_lockfile() {
    let mut sbom = of(vec![package("Java (Maven)", LOG4J, "2.14.1")]);
    let locked = audit(&sbom, &database()).findings[0].fix.clone();
    sbom.components[0].source = VersionSource::Declared;
    let asked_for = audit(&sbom, &database()).findings[0].fix.clone();
    assert!(locked.contains("from the lockfile"), "{locked}");
    assert!(
        !asked_for.contains("lockfile") && asked_for.contains("2.15.0"),
        "{asked_for}"
    );
}

/// Each kind is held to its own order: versions the order of the others reads wrongly, or not at all.
#[test]
fn each_kind_is_compared_in_its_own_order() {
    for (kind, osv, introduced, fixed, bad, good) in [
        (
            GRADLE,
            "Maven",
            "0",
            "7.6.13.v20130916",
            "7.6.12.v20130726",
            "7.6.13.v20130916",
        ),
        (
            "Java (Maven)",
            "Maven",
            "0",
            "1.0.0",
            "1.0.0.CR5",
            "1.0.0.Final",
        ),
        (NET, "NuGet", "0", "4.6.0-RC1", "4.6.0-beta2", "4.6.0-rc1"),
        (DART, "Pub", "0", "0.5.14+2", "0.5.14+1", "0.5.14+2"),
    ] {
        let database = [record("V", osv, "a:b", introduced, fixed)];
        let read = |version: &str| {
            let read = audit(&of(vec![package(kind, "a:b", version)]), &database);
            (read.findings.len(), read.uncomparable.len())
        };
        assert_eq!(read(bad), (1, 0), "{kind} {bad} is before {fixed}");
        assert_eq!(read(good), (0, 0), "{kind} {good} is not");
    }
}
