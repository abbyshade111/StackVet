//! One finding in full for a report not `sv`'s own (backlog 0735: `cv`'s pages), and `sv`'s own pages unchanged by it.
//! `cv live`'s findings cannot be set aside, so its pages say nothing of it; `cv check`'s can (backlog 0903).

use crate::next_step_tests::empty_report;

fn finding() -> sv_check::Finding {
    let mut f = sv_check::finding::found(sv_check::Finding {
        evidence: Vec::new(),
        rule_id: "cv.container-root".into(),
        title: "The container runs as root".into(),
        severity: sv_check::Severity::Medium,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: "compose.yaml".into(),
            line: 4,
        },
        secret: None,
        requirement_ids: vec!["V13.2.2".into()],
        cwe: vec!["CWE-250".into()],
        description: "Service <web> runs as root.".into(),
        impact: "A flaw in the app gives root in the container.".into(),
        fix: "Set `user:`.".into(),
        also_reported_by: Vec::new(),
        fingerprint: "v2-cv.container-root-4".into(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    });
    let mut other = f.clone();
    other.rule_id = "cv.other".into();
    other.fingerprint = "v2-cv.other-4".into();
    f.also_on_this_line.push(other);
    f
}

/// Words that are true only of `sv`'s reports: setting a finding aside, the manifest, and `sv review`.
const SV_ONLY: [&str; 5] = [
    "finding-review",
    "stackvet.toml",
    "sv review",
    "Fingerprint",
    "Next step",
];

#[test]
fn a_finding_in_full_outside_sv_says_it_all_without_svs_own_lines() {
    let f = finding();
    for (name, page) in [
        ("markdown", crate::markdown::finding_in_full(&f, None)),
        ("html", crate::html::finding_in_full(&f, None)),
    ] {
        for said in [
            "The container runs as root",
            "compose.yaml",
            "How sure: confirmed.",
            "A flaw in the app gives root in the container.",
            "user:",
            "V13.2.2",
            "Also on this line",
        ] {
            assert!(page.contains(said), "{name} leaves out {said:?}:\n{page}");
        }
        for not in SV_ONLY {
            assert!(!page.contains(not), "{name} says {not:?}:\n{page}");
        }
    }
    // What a configuration file says is text, never markup.
    assert!(crate::html::finding_in_full(&f, None).contains("&lt;web&gt;"));
    assert!(crate::markdown::finding_in_full(&f, None).contains("&lt;web>"));
}

#[test]
fn svs_own_pages_keep_their_set_aside_lines() {
    let mut report = empty_report(vec![]);
    report.findings.push(finding());
    let security = crate::markdown::security(&report);
    let html = crate::html::page(&report);
    for page in [&security, &html] {
        assert!(page.contains(
            "Fingerprint: `v2-cv.container-root-4`. A person who has looked and found it a false alarm"
        ));
        assert!(page.contains("Fingerprint: `v2-cv.other-4`, to set it aside on its own."));
        assert!(page.contains("Next step."));
    }
}
