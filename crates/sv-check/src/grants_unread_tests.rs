//! Backlog 0876: with a sign-in server library in use, a file of the kind its settings are written in that could not
//! be read may be the one that switches a retired grant on, so "nothing switches one on" is not said. Until
//! 25 December 2026 it was, of the files that happened to be read.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};

const PACKAGES: &str = "django==5.1.2\ndjango-oauth-toolkit==3.0.1\n";
const IMPLICIT: &str = "[{\"model\": \"oauth2_provider.application\", \"fields\": {\"name\": \"spa\", \
                        \"authorization_grant_type\": \"implicit\"}}]\n";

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

fn credited(report: &ConfigReport) -> bool {
    report.passed.iter().any(|v| v.check_id == RETIRED_GRANT)
}

#[test]
fn a_fixture_not_read_is_named_in_place_of_nothing_switches_a_grant_on() {
    // The setup: read whole, the fixture is a finding, and without it the check passes.
    let small = report_of(&[
        ("requirements.txt", PACKAGES),
        ("fixtures/clients.json", IMPLICIT),
    ]);
    assert_eq!(small.findings.len(), 1, "{:#?}", small.findings);
    assert!(credited(&report_of(&[("requirements.txt", PACKAGES)])));

    // The same fixture, with enough rows after it to pass 2 MB.
    let large = past_the_whole_read(IMPLICIT, "{\"model\": \"notes.note\", \"fields\": {}}\n");
    let report = report_of(&[
        ("requirements.txt", PACKAGES),
        ("fixtures/clients.json", &large),
    ]);
    assert!(!credited(&report), "{:?}", report.passed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, RETIRED_GRANT);
    assert!(
        why.contains("`fixtures/clients.json` (larger than 2 MB)")
            && why.contains("implicit grant"),
        "{why}"
    );
}

#[test]
fn with_no_sign_in_server_library_a_large_data_file_leaves_the_reading_as_it_was() {
    let large = past_the_whole_read("[\n", "{\"id\": 1},\n");
    let report = report_of(&[
        ("requirements.txt", "flask==3.0.3\n"),
        ("data/catalog.json", &large),
    ]);
    assert!(credited(&report), "{:?}", report.passed);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}
