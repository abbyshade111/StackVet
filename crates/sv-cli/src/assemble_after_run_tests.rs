//! A run that shows an answer in stackvet.toml to be wrong makes the requirements that answer set aside apply
//! again, in the same report (backlog 0963; ADR-015, Later, 27 December 2026).
//!
//! The app here says a proxy signs people in, so the questions about sessions are set aside on its word. The
//! run's finding that it keeps a session of its own is handed to everything that comes after a run, with no app
//! started: the requirements come back as not verified, a gap names them, and the answer's line says the run
//! showed it. A finding made to look like that one, and the questions about passwords, which the run showed
//! nothing about, are left as they were.

use super::*;
use sv_check::{Confidence, Location, Severity};
use sv_frameworks::scratch::Scratch;

const MANIFEST: &str = "manifest-version = 1\n[app]\nname = \"Header app\"\n\n[capabilities]\nauth = true\n\n\
    [stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";

const HEADER_ONLY: &str = "from flask import Flask, request, abort\n\napp = Flask(__name__)\n\n\
    def who():\n    login = request.headers.get('Tailscale-User-Login')\n    if not login:\n        abort(401)\n    \
    return login\n\n@app.get('/')\ndef index():\n    return 'hello ' + who()\n";

const TITLE: &str = "A cookie opens a private page without the proxy's header";

fn finding(rule: &str) -> sv_check::Finding {
    sv_check::finding::found(sv_check::Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: TITLE.into(),
        severity: Severity::Medium,
        confidence: Confidence::High,
        location: Location::running_app(),
        secret: None,
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: "Seen.".into(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: format!("fp-{rule}"),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    })
}

/// The report for the app above, were its run to have come to `findings`.
fn report_after(name: &str, findings: Vec<sv_check::Finding>) -> sv_report::Report {
    let root = Scratch::new(format!("sv-after-run-{name}-{}", std::process::id()));
    let app_dir = root.path();
    std::fs::write(app_dir.join("stackvet.toml"), MANIFEST).unwrap();
    std::fs::write(app_dir.join("requirements.txt"), "flask==3.0.3\n").unwrap();
    std::fs::write(app_dir.join("app.py"), HEADER_ONLY).unwrap();
    let loaded = Loaded::load().unwrap();
    let manifest = Manifest::parse(MANIFEST, &app_dir.join("stackvet.toml")).unwrap();
    let static_scan =
        static_scan::StaticScan::read(app_dir, &manifest.set_apart(), &loaded, &|_| {}).unwrap();
    let (ctx, resolved) =
        sv_manifest::resolve(&manifest, &static_scan.scan_report.as_corroborator());
    let buckets = bucket(
        &loaded.frameworks,
        &loaded.config_rules,
        &ctx,
        manifest.target_level(),
    );
    let seals = sv_check::seal::Checker::for_app(app_dir);
    let options = ReportOptions::reading_only("a test");
    let scene = Scene {
        app_dir,
        options: &options,
        loaded: &loaded,
        manifest: &manifest,
        manifest_file: "stackvet.toml",
        static_scan: &static_scan,
        ctx: &ctx,
        resolved: &resolved,
        buckets: &buckets,
        seals: &seals,
    };
    let why = "a test starts no app";
    after_the_run(
        &scene,
        AfterTheRun {
            findings,
            gaps: Vec::new(),
            examined: Vec::new(),
            run: RunningApp {
                status: sv_report::RunStatus::NotAsked {
                    why: why.to_owned(),
                },
                note: None,
                steps: Vec::new(),
                test_output: None,
                tests_examined: sv_report::Examined::not_run("the app's own tests", why),
                probe_verified: Vec::new(),
                test_verified: Vec::new(),
                seen: None,
                token_fields: None,
                timings: Vec::new(),
                request_timings: Vec::new(),
                asked_routes: None,
                check_timings: Vec::new(),
            },
            tools: Tools {
                verified: Vec::new(),
                gaps: Vec::new(),
            },
            advisories_gaps: Vec::new(),
            advisories_verified: Vec::new(),
            run_record: report_lock::run_record(std::time::SystemTime::now(), MANIFEST.as_bytes()),
        },
        &|| {},
    )
    .expect("the report is put together")
}

fn set_aside_for(report: &sv_report::Report, condition: &str) -> Vec<String> {
    report
        .excluded
        .iter()
        .filter(|e| e.condition == condition)
        .map(|e| e.id.clone())
        .collect()
}

fn claim<'r>(report: &'r sv_report::Report, name: &str) -> &'r sv_report::ClaimLine {
    report
        .claims
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("{name} is listed"))
}

/// The gap `decided_again` writes, if it wrote one.
fn came_back(report: &sv_report::Report) -> Option<&sv_report::Gap> {
    report
        .gaps
        .iter()
        .find(|g| g.what.contains("the running app showed to apply"))
}

#[test]
fn the_requirements_an_answer_set_aside_apply_again_in_the_same_report() {
    // The setup: with no such finding, the questions about sessions and about passwords are set aside.
    let before = report_after("before", Vec::new());
    let sessions = set_aside_for(&before, "sessions");
    // The ids of the requirements the other answer sets aside, which the run showed nothing about.
    let untouched = set_aside_for(&before, "passwords");
    assert!(sessions.contains(&"V7.2.1".to_owned()), "{sessions:?}");
    assert!(sessions.len() >= 10, "{sessions:?}");
    assert!(untouched.contains(&"V6.2.1".to_owned()), "{untouched:?}");
    assert_eq!(claim(&before, "sessions").state, "unverifiable");
    assert!(came_back(&before).is_none());

    let after = report_after(
        "after",
        vec![finding(sv_check::signed_in::KEEPS_A_SESSION_RULE)],
    );
    // Every one of them is among what applies, as not verified, and none is set aside.
    assert_eq!(set_aside_for(&after, "sessions"), Vec::<String>::new());
    for id in &sessions {
        let line = after
            .requirements
            .iter()
            .find(|r| r.id == *id)
            .unwrap_or_else(|| panic!("{id} applies again"));
        assert_eq!(line.status, sv_report::Status::NotVerified, "{id}");
    }
    // The finding is still reported, and a gap names each requirement that came back, and no other.
    assert!(after.findings.iter().any(|f| f.title == TITLE));
    let gap = came_back(&after).unwrap_or_else(|| panic!("{:#?}", after.gaps));
    let mut named = gap.requirements.clone();
    named.sort();
    let mut expected = sessions.clone();
    expected.sort();
    assert_eq!(named, expected);
    assert_eq!(gap.reason, sv_report::GapReason::Partial);
    assert!(
        gap.why.contains(&format!("`sessions` (\"{TITLE}\")"))
            && gap.why.contains("none of their questions was asked"),
        "{}",
        gap.why
    );
    assert!(
        gap.what
            .starts_with(&format!("{} requirements that", sessions.len())),
        "{}",
        gap.what
    );

    // The answer's line says the run showed it, and what the code showed is as it was.
    let line = claim(&after, "sessions");
    assert_eq!(line.state, "contradicted");
    assert_eq!(line.claimed, Some(false));
    assert_eq!(line.found_in_code, claim(&before, "sessions").found_in_code);
    assert_ne!(line.found_in_code, Some(true));
    assert!(
        line.note
            .starts_with("The running app did this when `sv` ran it")
            && line
                .note
                .ends_with(&format!("What the run showed: \"{TITLE}\".")),
        "{}",
        line.note
    );

    // Made to fool it: the run showed a session, and nothing about passwords.
    assert_eq!(set_aside_for(&after, "passwords"), untouched);
    assert_eq!(claim(&after, "passwords").state, "unverifiable");
    assert_eq!(
        claim(&after, "passwords").note,
        claim(&before, "passwords").note
    );
}

#[test]
fn a_finding_that_only_looks_like_it_changes_nothing() {
    let before = report_after("plain", Vec::new());
    let rule = sv_check::signed_in::KEEPS_A_SESSION_RULE;
    let after = report_after(
        "look-alike",
        vec![
            finding(&format!("semgrep.{rule}")),
            finding(&format!("{rule}-fixed")),
        ],
    );
    // The setup: the look-alikes reached the report.
    assert_eq!(
        after.findings.iter().filter(|f| f.title == TITLE).count(),
        2
    );
    assert_eq!(
        set_aside_for(&after, "sessions"),
        set_aside_for(&before, "sessions")
    );
    assert!(!set_aside_for(&after, "sessions").is_empty());
    assert!(came_back(&after).is_none(), "{:#?}", after.gaps);
    assert_eq!(claim(&after, "sessions").state, "unverifiable");
    assert_eq!(
        claim(&after, "sessions").note,
        claim(&before, "sessions").note
    );
}
