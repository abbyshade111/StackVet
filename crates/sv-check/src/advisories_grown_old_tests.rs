//! When a folder of advisories nobody named for the run has grown too old to credit anything (ADR-179).

use super::*;

fn about(ecosystems: &[&str], published: Option<&str>) -> Advisory {
    let affected: Vec<_> = ecosystems
        .iter()
        .map(|e| serde_json::json!({"package": {"ecosystem": e, "name": "x"}}))
        .collect();
    serde_json::from_value(serde_json::json!({
        "id": "T-1", "affected": affected, "published": published
    }))
    .unwrap()
}

fn app_with(ecosystems: &[&str]) -> Sbom {
    let dir = sv_frameworks::scratch::Scratch::new("grown-old");
    for ecosystem in ecosystems {
        let (name, text) = match *ecosystem {
            "npm" => (
                "package-lock.json",
                r#"{"name":"d","version":"1.0.0","lockfileVersion":3,"packages":{"":{"name":"d"},"node_modules/a":{"version":"1.0.0"}}}"#,
            ),
            "Python" => ("requirements.txt", "flask==3.0.0\n"),
            other => panic!("{other}"),
        };
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    if ecosystems.contains(&"npm") {
        std::fs::write(
            dir.path().join("package.json"),
            r#"{"name":"d","version":"1.0.0","dependencies":{"a":"1.0.0"}}"#,
        )
        .unwrap();
    }
    let sbom = crate::sbom::build(dir.path());
    let used: BTreeSet<&str> = sbom
        .components
        .iter()
        .map(|c| c.ecosystem.as_str())
        .collect();
    assert_eq!(
        used,
        ecosystems.iter().copied().collect(),
        "the setup: {:?}",
        sbom.components
    );
    sbom
}

fn old(ecosystems: &[&str], database: &[Advisory]) -> Vec<(String, Option<String>)> {
    grown_old(&app_with(ecosystems), database, Day::parse("2026-12-28"))
        .into_iter()
        .map(|o| (o.ecosystem, o.newest.map(Day::show)))
        .collect()
}

#[test]
fn thirty_days_after_its_newest_record_is_recent_and_thirty_one_is_old() {
    let older = about(&["npm"], Some("2020-01-01T00:00:00Z"));
    let on_the_day = about(&["npm"], Some("2026-11-28T09:00:00Z"));
    assert!(old(&["npm"], &[on_the_day, older]).is_empty());
    let newest = about(&["npm"], Some("2026-11-27T09:00:00Z"));
    let older = about(&["npm"], Some("2020-01-01T00:00:00Z"));
    assert_eq!(
        old(&["npm"], &[newest, older]),
        [("npm".to_owned(), Some("2026-11-27".to_owned()))]
    );
}

#[test]
fn a_fresh_download_of_one_kind_does_not_speak_for_another() {
    let database = [
        about(&["npm"], Some("2026-12-27T00:00:00Z")),
        about(&["PyPI"], Some("2025-01-01T00:00:00Z")),
        // Names both, as a few records in every export do, so it says nothing of which was downloaded.
        about(&["PyPI", "npm"], Some("2026-12-27T00:00:00Z")),
    ];
    assert_eq!(
        old(&["npm", "Python"], &database),
        [("Python".to_owned(), Some("2025-01-01".to_owned()))]
    );
    assert!(
        old(&["npm"], &database).is_empty(),
        "a kind the app does not use is not asked about"
    );
}

/// Records made to look new: a day that has not come, and days that cannot be read.
#[test]
fn a_day_to_come_or_no_day_at_all_is_not_recent() {
    for published in [Some("2999-01-01T00:00:00Z"), Some("soon"), None] {
        assert_eq!(
            old(&["npm"], &[about(&["npm"], published)]),
            [("npm".to_owned(), None)],
            "{published:?}"
        );
    }
    let recent = about(&["npm"], Some("2026-12-28T00:00:00Z"));
    assert_eq!(
        grown_old(&app_with(&["npm"]), &[recent], None).len(),
        1,
        "no clock to judge by"
    );
}

#[test]
fn a_kind_the_database_does_not_cover_is_left_to_uncovered() {
    assert!(old(&["npm"], &[about(&["PyPI"], Some("2020-01-01"))]).is_empty());
}
