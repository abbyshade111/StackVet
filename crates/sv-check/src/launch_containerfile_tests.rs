//! Backlog 1041: a start command is looked for in every file the shared list of names says is a Dockerfile, and a script
//! that is only named like one is not counted as a file that was looked in.

use super::*;
use crate::test_support::scratch;

fn report_of(file: &str, text: &str) -> ConfigReport {
    let dir = scratch("");
    std::fs::write(dir.join(file), text).unwrap();
    let mut report = ConfigReport::default();
    development_server(&Listing::of(&dir), &mut report);
    report
}

#[test]
fn a_development_server_is_found_under_every_name() {
    for file in [
        "Dockerfile",
        "Containerfile",
        "Containerfile.prod",
        "api.Containerfile",
        "Dockerfile-prod",
    ] {
        let report = report_of(file, "FROM node:22\nCMD npx nodemon index.js\n");
        let [finding] = report.findings.as_slice() else {
            panic!("{file}: one finding: {:?}", report.not_assessed);
        };
        assert_eq!(finding.rule_id, DEV_SERVER);
        assert_eq!(finding.location.file, file);
    }
}

#[test]
fn a_script_named_like_one_earns_no_pass() {
    let report = report_of("dockerfile-lint", "#!/bin/sh\nexit 0\n");
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("{:?}", report.not_assessed);
    };
    assert_eq!(id, DEV_SERVER);
    assert!(why.contains("no Dockerfile"), "{why}");
    // The control: the same name on a file that is one is looked in, and passes.
    let report = report_of("dockerfile-lint", "FROM node:22\nCMD node index.js\n");
    assert_eq!(report.passed.len(), 1, "{:?}", report.not_assessed);
}
