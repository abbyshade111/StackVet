//! Two or three tools that report the same thing, where `cv` has no rule of its own, are one finding (backlog 0757).

use super::*;
use crate::tools::tools_tests::finding;

#[test]
fn two_tools_saying_the_same_thing_in_one_file_are_one_finding_naming_both() {
    let mut findings = vec![
        finding("checkov.CKV_DOCKER_2", "Dockerfile"),
        finding("trivy.DS-0026", "Dockerfile"),
        finding("checkov.CKV_DOCKER_2", "api/Dockerfile"),
        finding("trivy.DS-0026", "api/Dockerfile"),
        finding("hadolint.DL3008", "Dockerfile"),
    ];
    assert_eq!(fold_shared(&mut findings), 2);
    let ids: Vec<(&str, &str)> = findings
        .iter()
        .map(|f| (f.rule_id.as_str(), f.location.file.as_str()))
        .collect();
    assert_eq!(
        ids,
        [
            ("checkov.CKV_DOCKER_2", "Dockerfile"),
            ("checkov.CKV_DOCKER_2", "api/Dockerfile"),
            ("hadolint.DL3008", "Dockerfile")
        ]
    );
    assert_eq!(findings[0].also_reported_by, ["trivy.DS-0026"]);
}

#[test]
fn three_tools_fold_into_one_and_a_rule_in_no_group_stays() {
    let mut findings = vec![
        finding("hadolint.DL3020", "Dockerfile"),
        finding("checkov.CKV_DOCKER_4", "Dockerfile"),
        finding("trivy.DS-0005", "Dockerfile"),
        finding("checkov.CKV_DOCKER_3", "Dockerfile"),
    ];
    fold_shared(&mut findings);
    assert_eq!(findings.len(), 2);
    assert_eq!(
        findings[0].also_reported_by,
        ["checkov.CKV_DOCKER_4", "trivy.DS-0005"]
    );
    assert_eq!(findings[1].rule_id, "checkov.CKV_DOCKER_3");
}

#[test]
fn two_of_one_rule_in_one_file_could_be_two_workloads_and_are_left_alone() {
    let mut findings = vec![
        finding("checkov.CKV_K8S_16", "deploy.yaml"),
        finding("checkov.CKV_K8S_16", "deploy.yaml"),
        finding("trivy.KSV-0017", "deploy.yaml"),
    ];
    assert_eq!(fold_shared(&mut findings), 0);
    assert_eq!(findings.len(), 3);
}

#[test]
fn every_shared_rule_is_named_once_and_each_group_spans_two_tools() {
    let mut seen = std::collections::BTreeSet::new();
    for group in SHARED {
        let tools: std::collections::BTreeSet<&str> =
            group.iter().map(|r| r.split_once('.').unwrap().0).collect();
        assert!(tools.len() >= 2, "{group:?} names one tool");
        assert_eq!(tools.len(), group.len(), "{group:?} names one tool twice");
        for rule in *group {
            assert!(seen.insert(*rule), "{rule} is in two groups");
            assert!(
                !AGREES.iter().any(|(_, theirs)| theirs.contains(rule)),
                "{rule} is folded into cv's own already"
            );
        }
    }
}
