//! Backlog 0876: with a file of the kind a sign-in server's settings are written in not read, a setting nobody
//! wrote is not known to be unwritten, so the library's default is not credited and a missing limit is not a
//! finding. Until 25 December 2026 both were concluded from the files that happened to be read.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};

const PACKAGES: &str = "django==5.1.2\ndjango-oauth-toolkit==3.0.1\n";

fn report_of(files: &[(&str, &str)]) -> ConfigReport {
    let dir = scratch("");
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let listing = Listing::of(&dir);
    let sbom = crate::sbom::build_in(&listing);
    let mut report = ConfigReport::default();
    check(&listing, &sbom, &mut report);
    report
}

fn ids(lines: &[(String, String)]) -> Vec<&str> {
    lines.iter().map(|(id, _)| id.as_str()).collect()
}

#[test]
fn a_settings_file_not_read_is_named_and_neither_a_default_nor_a_missing_limit_is_concluded() {
    // The setup: with no settings written at all, the default code lifetime is credited and the refresh token
    // that never expires is a finding, so both conclusions are ones this check draws from what it read.
    let bare = report_of(&[
        ("requirements.txt", PACKAGES),
        ("app/urls.py", "urlpatterns = []\n"),
    ]);
    assert_eq!(
        bare.passed
            .iter()
            .map(|v| v.check_id.as_str())
            .collect::<Vec<_>>(),
        [CODE_LIFETIME]
    );
    assert_eq!(
        bare.findings
            .iter()
            .map(|f| f.rule_id.as_str())
            .collect::<Vec<_>>(),
        [REFRESH_EXPIRY]
    );

    // The same app, with a settings file over 2 MB that sets a code lifetime of an hour.
    let settings = past_the_whole_read(
        "OAUTH2_PROVIDER = {\n    \"AUTHORIZATION_CODE_EXPIRE_SECONDS\": 3600,\n    \
         \"REFRESH_TOKEN_EXPIRE_SECONDS\": 2592000,\n}\n",
        "# a generated line\n",
    );
    let report = report_of(&[
        ("requirements.txt", PACKAGES),
        ("app/urls.py", "urlpatterns = []\n"),
        ("app/settings.py", &settings),
    ]);
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    assert_eq!(ids(&report.not_assessed), [CODE_LIFETIME, REFRESH_EXPIRY]);
    for (_, why) in &report.not_assessed {
        assert!(
            why.contains("`app/settings.py` (larger than 2 MB)")
                && why.contains("django-oauth-toolkit"),
            "{why}"
        );
    }
}

#[test]
fn a_script_not_read_does_not_hold_back_what_is_said_of_django() {
    let large = past_the_whole_read("", "// a generated line\n");
    let report = report_of(&[
        ("requirements.txt", PACKAGES),
        ("app/urls.py", "urlpatterns = []\n"),
        ("static/vendor.js", &large),
    ]);
    assert_eq!(
        report
            .passed
            .iter()
            .map(|v| v.check_id.as_str())
            .collect::<Vec<_>>(),
        [CODE_LIFETIME]
    );
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}
