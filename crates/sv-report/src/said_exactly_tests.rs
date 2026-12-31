//! The sentences a report opens and closes with, word for word (backlog 1065). Each says a number, a date, or whose
//! doing something was, and until 31 December 2026 each could have been empty, or counted wrong, with no test red.

use crate::next_step_tests::empty_report;
use crate::*;

fn counts(applicable: usize, checked: usize, not_verified: usize) -> Counts {
    Counts {
        applicable,
        checked,
        not_verified,
        ..Default::default()
    }
}

#[test]
fn the_opening_sentence_leaves_out_a_group_with_nothing_in_it() {
    assert_eq!(
        lede(&counts(5, 2, 3), "", ""),
        "5 requirements apply to this app. Of those, 2 have been looked at by something and 3 have not been looked at \
         at all."
    );
    // The control: each of the two groups is said when it holds one.
    let mut both = counts(3, 0, 1);
    both.app_tested = 1;
    both.attested = 1;
    let said = lede(&both, "", "");
    assert!(
        said.contains("1 has been tested only by the app's own tests"),
        "{said}"
    );
    assert!(said.contains("1 rests only on somebody's word"), "{said}");
}

fn process(routes: &[&'static str], not_applicable: usize, not_assessed: usize) -> AiProcess {
    AiProcess {
        lines: routes
            .iter()
            .enumerate()
            .map(|(n, route)| AiProcessLine {
                id: format!("AC.1.{n}"),
                level: 1,
                description: String::new(),
                route,
            })
            .collect(),
        not_applicable,
        not_assessed,
    }
}

#[test]
fn the_ai_process_paragraph_says_only_the_groups_that_hold_something() {
    let opening = |n: &str, them: &str, they: &str| {
        format!(
            "{n} of OWASP AISVS Appendix C (AI-Assisted Secure Coding) apply to how this app is built with an AI coding \
             tool, rather than to the app itself, and nothing has checked {them}. {they} listed here rather than in the \
             counts above."
        )
    };
    let one = opening("1 requirement", "it", "It is");
    let two = opening("2 requirements", "them", "They are");
    let rules = |n: &str, met: &str| {
        format!(
            " {n} what the rules given to your AI coding tool come from (`sv rules`, or `stackvet_guidance` from inside \
             the tool); the rules are instructions, and following them is not evidence that {met} met."
        )
    };
    let rest = |n: usize| {
        format!(
            " Nothing in `sv` reaches the other {n}: most are about a CI pipeline or an organization's AI tooling."
        )
    };
    let wait = |said: &str| format!(" {said} on a question nobody has answered.");
    for (routes, not_applicable, not_assessed, said) in [
        (
            &["rules-given"][..],
            0,
            0,
            format!("{one}{}", rules("1 is", "it is")),
        ),
        (
            &["rules-given", "rules-given"],
            0,
            0,
            format!("{two}{}", rules("2 are", "they are")),
        ),
        (
            &["your-decision", "your-decision"],
            0,
            0,
            format!("{two} 2 are your decisions, and are among your questions."),
        ),
        (
            &["nothing-reaches-it"],
            1,
            0,
            format!(
                "{one}{} 1 more does not apply to this app, and is listed with the others that do not.",
                rest(1)
            ),
        ),
        (
            &["nothing-reaches-it", "nothing-reaches-it"],
            0,
            1,
            format!("{two}{}{}", rest(2), wait("1 more waits")),
        ),
        (
            &["your-decision"],
            0,
            2,
            format!(
                "{one} 1 is your decision, and is among your questions.{}",
                wait("2 more wait")
            ),
        ),
    ] {
        assert_eq!(
            process(routes, not_applicable, not_assessed).summary(),
            said,
            "{routes:?}"
        );
    }
}

#[test]
fn each_route_of_the_ai_process_says_what_it_means_and_whose_project_it_is() {
    let own = empty_report(Vec::new());
    let mut fetched = empty_report(Vec::new());
    fetched.fetched = Some(fetched::FetchedProject {
        address: "https://github.com/owner/project".into(),
        commit: None,
        answers: fetched::Answers::Author,
    });
    assert_eq!(
        AiProcess::route_text(&own, "rules-given"),
        "given to your AI coding tool as a rule"
    );
    assert_eq!(
        AiProcess::route_text(&fetched, "rules-given"),
        "a rule sv gives an AI coding tool, which says nothing of how this project was built"
    );
    for report in [&own, &fetched] {
        assert_eq!(
            AiProcess::route_text(report, "your-decision"),
            "your decision, among your questions"
        );
        assert_eq!(
            AiProcess::route_text(report, "nothing-reaches-it"),
            "nothing in `sv` reaches it"
        );
    }
}

#[test]
fn a_report_names_the_sv_and_the_run_that_made_it() {
    let made_by = |commit: &str| {
        MadeBy {
            version: "0.1.0".into(),
            commit: commit.into(),
            uncommitted_changes: false,
        }
        .describe()
    };
    assert_eq!(
        made_by("9573c0d1a2b3e4f5a6b7c8d9e0f1a2b3c4d5e6f7"),
        "0.1.0 (commit 9573c0d1a2b3)"
    );
    assert_eq!(made_by("unknown"), "0.1.0 (commit unknown)");
    // Only a commit is cut short: cut, a word would read as one.
    assert_eq!(
        made_by("given by whoever built it"),
        "0.1.0 (commit given by whoever built it)"
    );

    let mut run = RunRecord {
        started: "2026-10-10T00:01:02Z".into(),
        started_unix_ms: 0,
        securevibe_toml_sha256: String::new(),
        run_id: "1a2b3c4d5e6f".into(),
        inputs: None,
        options: None,
    };
    assert_eq!(run.describe(), "2026-10-10 00:01:02 UTC, run 1a2b3c4d5e6f");
    run.run_id.clear();
    assert_eq!(run.describe(), "2026-10-10 00:01:02 UTC");
}

#[test]
fn the_advisory_database_is_named_with_its_size_and_how_old_it_is() {
    let mut report = empty_report(Vec::new());
    assert_eq!(advisories_line(&report), None);
    let mut with = |records: usize, newest: Option<&str>| {
        report.examined = vec![
            Examined::ran("ast."),
            Examined::ran("advisory.").with_advisories(AdvisoryDatabase {
                folder: "advisories".into(),
                records,
                newest: newest.map(str::to_owned),
            }),
        ];
        advisories_line(&report).unwrap()
    };
    assert_eq!(
        with(2, Some("2026-12-30")),
        "The app's packages were compared with the advisory database in advisories: 2 records, the newest published \
         2026-12-30. A vulnerability published after that is not in it."
    );
    assert_eq!(
        with(1, None),
        "The app's packages were compared with the advisory database in advisories: 1 record, none of them saying when \
         it was published."
    );
}

#[test]
fn the_pdf_is_named_with_the_paper_it_is_on() {
    let mut report = empty_report(Vec::new());
    report.paper = pdf::Paper::Letter;
    assert_eq!(
        pdf_line(&report),
        "report.pdf beside this report is the same report as one file to read or print, on US Letter paper \
         (`report-paper = \"a4\"` under `[app]` in stackvet.toml makes it A4)."
    );
    report.paper = pdf::Paper::A4;
    assert_eq!(
        pdf_line(&report),
        "report.pdf beside this report is the same report as one file to read or print, on A4 paper, as stackvet.toml \
         asks."
    );
}

#[test]
fn the_slowest_parts_are_the_reports_own() {
    let mut report = empty_report(Vec::new());
    assert_eq!(slowest_line(&report), None);
    report.timings = vec![Timing {
        what: "Reading the app's files".into(),
        took_ms: 1_500,
    }];
    assert_eq!(
        slowest_line(&report).as_deref(),
        Some("This run took 1.5 s. The slowest parts: Reading the app's files (1.5 s).")
    );
}

/// Tests that stopped on writing into the app's folder are neither passed nor failed, and never read as no tests at all.
#[test]
fn tests_that_could_not_write_are_not_said_to_be_missing() {
    let line = RunStatus::Started {
        image: "app".into(),
        asked: 1,
        answered: 1,
        signed_in: false,
        tests: "could-not-write".into(),
        database_lost: None,
    }
    .line();
    assert!(
        line.contains("Its own tests stopped on writing into the app's folder"),
        "{line}"
    );
    assert!(
        line.contains("whether they pass is not known from this run"),
        "{line}"
    );
}

pub(crate) fn finding() -> sv_check::Finding {
    sv_check::Finding {
        evidence: Vec::new(),
        rule_id: "semgrep.rule".into(),
        title: String::new(),
        severity: sv_check::Severity::High,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: "app.py".into(),
            line: 1,
        },
        secret: None,
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    }
}

#[test]
fn another_rule_is_said_to_agree_only_when_one_does() {
    let mut f = finding();
    let agreeing = |f: &sv_check::Finding| {
        finding_notes(f)
            .into_iter()
            .find(|n| n.starts_with("Also reported by"))
    };
    assert_eq!(agreeing(&f), None);
    f.also_reported_by = vec!["bandit.B307".into(), "ast.eval".into()];
    assert_eq!(
        agreeing(&f).as_deref(),
        Some(
            "Also reported by: `bandit.B307`, `ast.eval`. One problem, found more than once, so it is listed once."
        )
    );
}

#[test]
fn a_rule_for_another_language_names_the_languages_as_a_person_writes_them() {
    let mut f = finding();
    f.outranked = Some(sv_check::finding::Outranked::OtherLanguage {
        languages: [
            "javascript",
            "typescript",
            "csharp",
            "cpp",
            "php",
            "html",
            "ruby",
        ]
        .map(str::to_owned)
        .to_vec(),
    });
    let notes = finding_notes(&f).join("\n");
    assert!(
        notes.contains(
            "From a rule written for JavaScript, TypeScript, C#, C++, PHP, HTML, and Ruby, in a file of another \
             language"
        ),
        "{notes}"
    );
}

/// What the section of findings listed apart is called: each kind alone is named by itself, and never said to be in
/// test code when it is not.
#[test]
fn each_kind_of_finding_listed_apart_is_named_for_what_it_is() {
    use sv_check::finding::Outranked;
    for (outranked, named) in [
        (
            Outranked::NotHeldTo,
            "about requirements this app is not held to",
        ),
        (
            Outranked::OtherFramework {
                framework: "Django".into(),
            },
            "from rules written for a framework this app does not use",
        ),
        (
            Outranked::LogsOnlyIds {
                names: vec!["user_id".into()],
            },
            "log lines that log only ids",
        ),
        (
            Outranked::OtherLanguage {
                languages: vec!["ruby".into()],
            },
            "from rules written for another language than the file's",
        ),
    ] {
        let mut f = finding();
        f.outranked = Some(outranked);
        assert!(!f.in_test_code(), "the setup");
        assert_eq!(apart_named(&[&f]), named);
    }
}
