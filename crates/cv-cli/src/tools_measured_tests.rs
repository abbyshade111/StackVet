//! A tool's version beside the version its offline flags were measured at (backlog 0746): said when they differ, or when
//! the version line names none, and never changing a credit.

use super::*;

fn adapter(measured: Option<&str>) -> Adapter {
    let mut a = load()
        .expect("cv's tools load")
        .all()
        .iter()
        .find(|a| a.id == "trivy")
        .unwrap()
        .clone();
    a.measured_version = measured.map(str::to_owned);
    a
}

#[test]
fn each_tool_s_version_line_names_its_version() {
    assert_eq!(
        version_in("Haskell Dockerfile Linter 2.15.1"),
        Some("2.15.1")
    );
    assert_eq!(version_in("3.4.6"), Some("3.4.6"));
    assert_eq!(version_in("Version: 0.74.0"), Some("0.74.0"));
    assert_eq!(
        version_in("v0.80.1-dev"),
        None,
        "a letter before it is not a version on its own"
    );
    assert_eq!(version_in("Trivy 1.2"), None);
}

#[test]
fn the_measured_version_is_said_the_same_and_another_is_said_not_measured() {
    let a = adapter(Some("0.74.0"));
    let same = measured(&a, Some("Version: 0.74.0")).unwrap();
    assert_eq!(same.same, Some(true));
    let other = measured(&a, Some("Version: 0.80.1")).unwrap();
    assert_eq!(other.same, Some(false));
    assert!(
        other
            .said
            .contains("measured at 0.74.0; this is 0.80.1, not measured"),
        "{}",
        other.said
    );
    assert_eq!(measured(&a, Some("trivy, a build")).unwrap().same, None);
    assert_eq!(measured(&a, None).unwrap().same, None);
    assert!(
        measured(&adapter(None), Some("0.74.0")).is_none(),
        "no measured version, nothing said"
    );
}

#[test]
fn every_one_of_cv_s_tools_says_the_version_its_flags_were_measured_at() {
    let loaded = load().unwrap();
    let tools = loaded.all();
    assert!(tools.len() >= 3, "the setup: cv's tools were read");
    for tool in tools {
        let at = tool
            .measured_version
            .as_deref()
            .unwrap_or_else(|| panic!("{} names no measured version", tool.id));
        assert_eq!(version_in(at), Some(at), "{}: {at}", tool.id);
    }
}
