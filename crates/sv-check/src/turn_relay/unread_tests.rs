//! Backlog 0876: a relay settings file or a compose file that is there and could not be read is said, and the relays
//! that were read are not credited as if they were all of them. Until 25 December 2026 the file was passed over.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};

const SAFE: &str = "listening-port=3478\n\
    denied-peer-ip=0.0.0.0-0.255.255.255\n\
    denied-peer-ip=10.0.0.0-10.255.255.255\n\
    denied-peer-ip=100.64.0.0-100.127.255.255\n\
    denied-peer-ip=169.254.0.0-169.254.255.255\n\
    denied-peer-ip=172.16.0.0-172.31.255.255\n\
    denied-peer-ip=192.168.0.0-192.168.255.255\n\
    denied-peer-ip=fc00::-fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff\n\
    denied-peer-ip=fe80::-febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff\n\
    no-multicast-peers\n\
    user-quota=12\n\
    total-quota=1200\n";

fn report_of(files: &[(&str, &str)]) -> ConfigReport {
    let dir = scratch("");
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut report = ConfigReport::default();
    check(&Listing::of(&dir), &mut report);
    report
}

fn credited(report: &ConfigReport) -> Vec<&str> {
    report.passed.iter().map(|v| v.check_id.as_str()).collect()
}

fn not_assessed(report: &ConfigReport) -> Vec<&str> {
    report
        .not_assessed
        .iter()
        .map(|(id, _)| id.as_str())
        .collect()
}

#[test]
fn a_compose_file_not_read_withholds_the_credit_for_the_relay_that_was() {
    // The setup: the safe relay alone is credited for both, and nothing is not assessed.
    let alone = report_of(&[("turnserver.conf", SAFE)]);
    assert_eq!(credited(&alone), [PEERS, QUOTA]);
    assert!(alone.not_assessed.is_empty());

    let large = past_the_whole_read("services:\n", "  # a note\n");
    let report = report_of(&[("turnserver.conf", SAFE), ("deploy/compose.yml", &large)]);
    assert!(credited(&report).is_empty(), "{:?}", report.passed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    assert_eq!(not_assessed(&report), [PEERS, QUOTA]);
    for (_, why) in &report.not_assessed {
        assert!(
            why.contains("`deploy/compose.yml` (larger than 2 MB)"),
            "{why}"
        );
    }
}

#[test]
fn a_relay_left_open_in_a_file_that_was_read_is_still_a_finding() {
    let open = SAFE.replace("denied-peer-ip=10.0.0.0-10.255.255.255\n", "");
    let large = past_the_whole_read("services:\n", "  # a note\n");
    let report = report_of(&[("turnserver.conf", &open), ("compose.yaml", &large)]);
    let found: Vec<&str> = report.findings.iter().map(|f| f.rule_id.as_str()).collect();
    assert_eq!(found, [PEERS]);
    assert!(credited(&report).is_empty());
    assert_eq!(not_assessed(&report), [PEERS, QUOTA]);
}

#[test]
fn a_large_file_that_is_neither_kind_is_not_mentioned() {
    let large = past_the_whole_read("", "a,b,c\n");
    let report = report_of(&[("turnserver.conf", SAFE), ("data/export.csv", &large)]);
    assert_eq!(credited(&report), [PEERS, QUOTA]);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}
