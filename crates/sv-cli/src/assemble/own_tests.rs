//! What a report makes of the app's own tests, once the run ran them (ADR-050).

use sv_check::secrets::SecretRules;
use sv_frameworks::Frameworks;

/// What the app's own tests showed when the run ran them: whether they were examined, the output of a failing run, and
/// what they credit. Part of `running_app`, moved out of it on 22 October 2026 (backlog 0324), word for word but for
/// reading the run's test result alone rather than the whole outcome; it sets the three it hands back as the arms there
/// did.
pub(super) fn own_tests(
    tests: &Option<sv_run::TestResult>,
    listing: &sv_scan::files::Listing,
    frameworks: &Frameworks,
    secret_rules: &SecretRules,
    findings: &mut Vec<sv_check::Finding>,
    gaps: &mut Vec<sv_report::Gap>,
) -> (
    sv_report::Examined,
    Option<sv_check::suite::FailingOutput>,
    Vec<sv_check::Verified>,
) {
    let tests_examined;
    let mut test_output = None;
    let mut test_verified = Vec::new();
    match tests {
        // Neither a pass nor a failure of theirs is the app's: they ran, or would have, without its database.
        Some(sv_run::TestResult {
            database_lost: Some(lost),
            ..
        }) => {
            tests_examined = sv_report::Examined::not_run("tests.", lost.clone());
            gaps.push(sv_report::Gap {
                what: "anything the app's own tests would have shown".to_owned(),
                why: format!("{lost}."),
                reason: sv_report::GapReason::Stopped,
                requirements: Vec::new(),
                kind: None,
                paths: Vec::new(),
            });
        }
        // Nothing ran, so nothing passed or failed (backlog 0923).
        Some(sv_run::TestResult {
            not_started: Some(why),
            ..
        }) => {
            tests_examined =
                sv_report::Examined::not_run("tests.", "the app's own tests could not be started");
            gaps.push(sv_report::Gap {
                what: "anything the app's own tests would have shown".to_owned(),
                why: format!("they could not be started: {why}."),
                reason: sv_report::GapReason::Stopped,
                requirements: Vec::new(),
                kind: None,
                paths: Vec::new(),
            });
        }
        Some(result) if result.stopped_after.is_some() => {
            let after = result.stopped_after.unwrap_or(sv_run::TEST_LIMIT);
            tests_examined = sv_report::Examined::not_run(
                "tests.",
                "the app's own tests were stopped before they finished",
            );
            gaps.push(sv_report::Gap {
                what: "anything the app's own tests would have shown".to_owned(),
                why: format!(
                    "they had not finished after {}, the most a test run may take, \
                     and were stopped. A suite cut short credits nothing, whatever it \
                     printed before it was stopped.",
                    sv_run::minutes(after)
                ),
                reason: sv_report::GapReason::Stopped,
                requirements: Vec::new(),
                kind: None,
                paths: Vec::new(),
            });
            test_output =
                sv_check::suite::failing_output(result.exit_code, &result.output, secret_rules)
                    .map(|t| sv_check::suite::FailingOutput {
                        stopped_after: Some(sv_run::minutes(after)),
                        ..t
                    });
        }
        Some(result) => {
            // Only tests that name a requirement count, and only when something says
            // they passed. Matching a test to a requirement by what it is called would
            // credit one on the strength of a name somebody chose for other reasons.
            let known: std::collections::BTreeSet<&str> =
                frameworks.requirements.keys().map(String::as_str).collect();
            let named = sv_check::suite::tests_naming_requirements_in(listing, &known);
            let describe = |id: &str| {
                frameworks
                    .requirements
                    .get(id)
                    .map(|r| r.description.clone())
            };

            // The runner's own report says which tests passed, and then only those count, whether the suite passed or
            // not (backlog 1100). One that cannot be read credits nothing from a suite that failed, and is as good as
            // none for one that passed.
            let (reported_cases, unread) =
                match sv_check::suite::reported_cases(result.report.as_deref()) {
                    Some(Ok(cases)) => (Some(cases), None),
                    Some(Err(none)) if none.names_none && result.exit_code == 0 => {
                        (Some(Vec::new()), None)
                    }
                    None if result.report_empty && result.exit_code == 0 => {
                        (Some(Vec::new()), None)
                    }
                    // The reason may quote the report, and a report may hold a key the tests printed.
                    Some(Err(unreadable)) => (
                        None,
                        Some(sv_check::secrets::redact_text(secret_rules, &unreadable.why).0),
                    ),
                    None => (None, None),
                };
            let none_passed = none_passed(result);
            if let (Some(why), true) = (&unread, result.exit_code != 0) {
                gaps.push(sv_report::Gap {
                    what: "which of the app's own tests passed".to_owned(),
                    why: format!(
                        "the suite failed (exit {}) and its report could not \
                         be read: {why}. Nothing is credited from it.",
                        result.exit_code
                    ),
                    reason: sv_report::GapReason::CouldNotRead,
                    requirements: Vec::new(),
                    kind: None,
                    paths: Vec::new(),
                });
            }
            tests_examined = match (result.exit_code, &reported_cases) {
                (0, _) if none_passed => sv_report::Examined::not_run(
                    "tests.",
                    "the test command ended well, and its report names no test that passed",
                ),
                (0, _) => sv_report::Examined::ran("tests."),
                (_, Some(_)) => sv_report::Examined::partly(
                    "tests.",
                    "the suite failed, and only the tests its runner reported as \
                     passing were read",
                ),
                (_, None) => sv_report::Examined::not_run(
                    "tests.",
                    "the suite failed and nothing says which of its tests passed",
                ),
            };
            let cases = reported_cases.as_deref();
            let suite_outcome = if result.exit_code == 0 {
                sv_check::suite::SuiteOutcome::Passed { cases }
            } else {
                sv_check::suite::SuiteOutcome::Failed { cases }
            };
            let (credited, mismatches) = sv_check::suite::credit(&named, suite_outcome, &describe);

            test_output =
                sv_check::suite::failing_output(result.exit_code, &result.output, secret_rules);
            if result.exit_code != 0 {
                gaps.push(sv_report::Gap {
                    what: "anything the failing tests would have shown".to_owned(),
                    why: match (&reported_cases, credited.len()) {
                        (Some(_), 0) => format!(
                            "the suite failed (exit {}) and no test its runner \
                             reported as passing names a requirement",
                            result.exit_code
                        ),
                        (Some(_), n) => format!(
                            "the suite failed (exit {}); {n} requirement {} from \
                             tests its runner reported as passing, and the rest of \
                             the suite says nothing either way",
                            result.exit_code,
                            if n == 1 { "claim comes" } else { "claims come" }
                        ),
                        (None, _) => format!(
                            "they failed (exit {}) and nothing says which of them did, \
                             so nothing can be concluded from them either way. {}",
                            result.exit_code,
                            result.report_note.as_deref().unwrap_or(
                                "Declare test-report in stackvet.toml to have the \
                                 tests that did pass still count."
                            )
                        ),
                    },
                    reason: if reported_cases.is_some() {
                        sv_report::GapReason::Partial
                    } else {
                        sv_report::GapReason::Stopped
                    },
                    requirements: Vec::new(),
                    kind: None,
                    paths: Vec::new(),
                });
            } else if none_passed {
                gaps.push(sv_report::Gap {
                    what: "anything the app's own tests would have shown".to_owned(),
                    why: "the test command ended well, and the report it wrote names no test that passed: either \
                          no test ran, or every one was skipped. Nothing is credited from it, whatever it printed."
                        .to_owned(),
                    reason: sv_report::GapReason::Stopped,
                    requirements: Vec::new(),
                    kind: None,
                    paths: Vec::new(),
                });
            } else if named.is_empty() {
                gaps.push(sv_report::Gap {
                    what: "what the app's own tests cover".to_owned(),
                    why: "the suite passed, and no test names the requirement it is \
                          for, so nothing here can say which requirements they are \
                          evidence about. `sv init` explains how to name them."
                        .to_owned(),
                    reason: sv_report::GapReason::NotAsked,
                    requirements: Vec::new(),
                    kind: None,
                    paths: Vec::new(),
                });
            } else if let Some(cases) = &reported_cases {
                gaps.extend(named_and_not_counted(&named, cases, &credited));
            } else {
                let why = match (&unread, result.report_note.as_deref()) {
                    (Some(why), _) => format!("the report it wrote could not be read: {why}"),
                    (None, Some(note)) if note != sv_run::NO_REPORT_DECLARED => note.to_owned(),
                    _ => "stackvet.toml names no report that it writes".to_owned(),
                };
                let n = credited
                    .iter()
                    .flat_map(|v| &v.requirement_ids)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                gaps.push(sv_report::Gap {
                    what: "which of the app's own tests ran".to_owned(),
                    why: format!(
                        "the test command ended well, and {why}. So the {n} requirement{} its tests name still \
                         count{} as tested by them, but a test that was skipped, or that the command never ran, \
                         counts too. To have each test checked, have the command write a report under /sv-reports, \
                         and name it as `test-report` in stackvet.toml.",
                        if n == 1 { "" } else { "s" },
                        if n == 1 { "s" } else { "" },
                    ),
                    reason: sv_report::GapReason::Partial,
                    requirements: Vec::new(),
                    kind: None,
                    paths: Vec::new(),
                });
            }
            findings.extend(mismatches);
            test_verified = credited;
        }
        None => {
            tests_examined =
                sv_report::Examined::not_run("tests.", "stackvet.toml declares no test command");
            gaps.push(sv_report::Gap {
                what: "the app's own tests".to_owned(),
                why: "stackvet.toml declares no test command".to_owned(),
                reason: sv_report::GapReason::NotAsked,
                requirements: Vec::new(),
                kind: None,
                paths: Vec::new(),
            })
        }
    }
    (tests_examined, test_output, test_verified)
}

/// Whether the test command ended well and the report it wrote names no test that passed: either none ran, or every one was
/// skipped (backlog 1100). Nobody can say so without a report.
pub(super) fn none_passed(result: &sv_run::TestResult) -> bool {
    result.exit_code == 0
        && match sv_check::suite::reported_cases(result.report.as_deref()) {
            Some(Ok(cases)) => !cases.iter().any(|c| c.passed),
            Some(Err(refused)) => refused.names_none,
            None => result.report_empty,
        }
}

/// The requirements that tests in the code name and that no test counts for, since the suite passed and its report does not
/// say that the test did. Each is said by file and line, so a person can go and look: the report may only know the test by
/// another name.
fn named_and_not_counted(
    named: &[sv_check::suite::NamedTest],
    cases: &[sv_check::junit::TestCase],
    credited: &[sv_check::Verified],
) -> Option<sv_report::Gap> {
    let counted: std::collections::BTreeSet<&str> = credited
        .iter()
        .flat_map(|v| v.requirement_ids.iter().map(String::as_str))
        .collect();
    let mut left = std::collections::BTreeSet::new();
    let (mut did_not_pass, mut not_named) = (Vec::new(), Vec::new());
    for test in named {
        let ids: Vec<&str> = test
            .requirement_ids
            .iter()
            .map(String::as_str)
            .filter(|id| !counted.contains(id))
            .collect();
        if ids.is_empty() {
            continue;
        }
        left.extend(ids.iter().map(|id| (*id).to_owned()));
        let said = format!("{}:{} ({})", test.file, test.line, ids.join(", "));
        match test.fared(cases) {
            sv_check::suite::Fared::DidNotPass => did_not_pass.push(said),
            // One that passed is counted above, so nothing is left of it.
            _ => not_named.push(said),
        }
    }
    if left.is_empty() {
        return None;
    }
    let some = |tests: &[String]| {
        let more = tests.len().saturating_sub(5);
        let shown = tests[..tests.len() - more].join(", ");
        if more == 0 {
            shown
        } else {
            format!("{shown}, and {more} more")
        }
    };
    let mut why =
        "the test command ended well, and StackVet counts only the tests its report says passed."
            .to_owned();
    if !did_not_pass.is_empty() {
        why.push_str(&format!(
            " Skipped, or not passed: {}.",
            some(&did_not_pass)
        ));
    }
    if !not_named.is_empty() {
        why.push_str(&format!(
            " Not found in the report: {}. Either the command did not run them, or the report gives them a name that \
             StackVet could not match. An id in the test's own name, or in a comment on the line above it, is matched \
             best.",
            some(&not_named)
        ));
    }
    Some(sv_report::Gap {
        what: "requirements that tests name and that no test counts for".to_owned(),
        why,
        reason: sv_report::GapReason::Partial,
        requirements: left.into_iter().collect(),
        kind: None,
        paths: Vec::new(),
    })
}
