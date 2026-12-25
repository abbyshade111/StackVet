//! Backlog 0876: a start command that hands over to a package.json script, where that package.json is there and
//! cannot be read, is not assessed. Until 25 December 2026 it read as a command that starts no development server,
//! and the check passed.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};

fn report_of(package_json: &str) -> ConfigReport {
    let dir = scratch("");
    std::fs::write(dir.join("Procfile"), "web: npm start\n").unwrap();
    std::fs::write(dir.join("package.json"), package_json).unwrap();
    let mut report = ConfigReport::default();
    development_server(&Listing::of(&dir), &mut report);
    report
}

fn not_assessed(report: &ConfigReport) -> &str {
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, DEV_SERVER);
    why
}

#[test]
fn a_package_json_that_is_not_json_leaves_the_start_script_not_assessed() {
    // The setup: read, the script decides it either way.
    let dev = report_of("{\"scripts\": {\"start\": \"next dev\"}}\n");
    assert_eq!(dev.findings.len(), 1, "{:#?}", dev.findings);
    let served = report_of("{\"scripts\": {\"start\": \"node server.js\"}}\n");
    assert_eq!(served.passed.len(), 1, "{:?}", served.passed);
    assert!(served.not_assessed.is_empty());

    // The development script again, in a file with a comma JSON does not allow.
    let report = report_of("{\"scripts\": {\"start\": \"next dev\"},}\n");
    let why = not_assessed(&report);
    assert!(
        why.contains("`Procfile` starts the app with `npm start`")
            && why.contains("`package.json` (it is not written as JSON)")
            && why.contains("`start` script"),
        "{why}"
    );
}

#[test]
fn a_package_json_too_large_to_read_leaves_the_start_script_not_assessed() {
    let large = past_the_whole_read("{\"scripts\": {\"start\": \"next dev\"},\n", "\"x\": 1,\n");
    let report = report_of(&large);
    let why = not_assessed(&report);
    assert!(why.contains("`package.json` (larger than 2 MB)"), "{why}");
}

#[test]
fn a_package_json_with_no_such_script_reads_as_it_did() {
    let report = report_of("{\"scripts\": {\"build\": \"next build\"}}\n");
    assert_eq!(report.passed.len(), 1, "{:?}", report.passed);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}
