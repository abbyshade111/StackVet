//! One finding in full for a report not `sv`'s own (backlog 0735: `cv`'s pages), and `sv`'s own pages unchanged by it.
//! Both of `cv`'s kinds of finding can be set aside (backlogs 0903 and 1032), and one of `cv live`'s says what that takes.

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

/// Words that are true only of `sv`'s reports.
const SV_ONLY: [&str; 2] = ["sv review", "Next step"];

#[test]
fn a_finding_in_full_outside_sv_says_it_all_without_svs_own_lines() {
    let f = finding();
    for (name, page) in [
        ("markdown", crate::markdown::finding_in_full(&f, &[])),
        ("html", crate::html::finding_in_full(&f, &[])),
    ] {
        for said in [
            "The container runs as root",
            "compose.yaml",
            "How sure: confirmed.",
            "A flaw in the app gives root in the container.",
            "user:",
            "V13.2.2",
            "Also on this line",
            "Fingerprint",
            "finding-review",
        ] {
            assert!(page.contains(said), "{name} leaves out {said:?}:\n{page}");
        }
        for not in SV_ONLY {
            assert!(!page.contains(not), "{name} says {not:?}:\n{page}");
        }
    }
    // What a configuration file says is text, never markup.
    assert!(crate::html::finding_in_full(&f, &[]).contains("&lt;web&gt;"));
    assert!(crate::markdown::finding_in_full(&f, &[]).contains("&lt;web>"));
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

#[test]
fn only_a_live_finding_says_which_folder_its_entries_are_read_in() {
    let mut f = finding();
    let note = "`cv live` reads that file only with `--app";
    assert!(!crate::finding_notes(&f).concat().contains(note));
    f.fingerprint = sv_check::review::live_fingerprint("github.com/o/r", "cv.x", "a", "b");
    assert!(crate::finding_notes(&f).concat().contains(note));
}
