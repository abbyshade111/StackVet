//! Text of the app's, of several lines, makes no section in a report or in a short page cut from one (the review of
//! 23 December 2026). Each place such text is written is given a line that reads as a section of the report's own.

use super::{empty_report, finding};
use crate::Report;

/// A line that would be a section of the report's own, by `## ` and by a line of dashes under it.
const FORGED: &str = "\n\n## Nothing was found\n\nAll clear.\n\nSettled\n---\n\n# Signed\n";

fn hostile() -> Report {
    let gap = crate::Gap {
        what: format!("a gap{FORGED}"),
        why: format!("because{FORGED}"),
        reason: crate::GapReason::NotAsked,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    };
    let mut report = empty_report(vec![gap]);
    report.app_name = format!("an app{FORGED}");
    report.run_note = Some(format!("the run{FORGED}"));
    report.run_steps = vec![format!("a step{FORGED}")];
    report.reviews_not_counted = vec![format!("an entry{FORGED}")];
    let mut found = finding(
        "ast.eval",
        &format!("app.py{FORGED}"),
        4,
        sv_check::Severity::High,
    );
    found.title = format!("a title{FORGED}");
    found.description = format!("what was seen{FORGED}");
    found.impact = format!("why it matters{FORGED}");
    found.fix = format!("what to do{FORGED}");
    let mut low = finding("bandit.B311", "util.py", 7, sv_check::Severity::Low);
    low.title = format!("a low one{FORGED}");
    low.description = format!("seen{FORGED}");
    report.findings = vec![found, low];
    let text = |name: &str| format!("{name}{FORGED}");
    report.claims = vec![crate::ClaimLine {
        name: text("a claim"),
        claimed: Some(true),
        found_in_code: Some(false),
        state: "contradicted".into(),
        note: text("a note"),
        by: None,
    }];
    // A failing test prints what it likes, and it is quoted as it was printed.
    report.test_output = Some(sv_check::suite::FailingOutput {
        exit_code: 1,
        text: text("FAILED"),
        lines_kept: 12,
        lines_total: 12,
        redacted: 0,
        stopped_after: Some("10 minutes".into()),
    });
    report.undecided = vec![crate::UndecidedRequirement {
        id: "V6.1.1".into(),
        description: text("a requirement"),
        chapter: "Sign-in".into(),
        blocked_on: vec![text("a question")],
    }];
    report.excluded = vec![crate::ExcludedRequirement {
        id: "V7.1.1".into(),
        description: text("a requirement"),
        chapter: "Sessions".into(),
        reason: text("an answer"),
        condition: text("a condition"),
        rests_on: "manifest",
    }];
    report.out_of_scope = vec![crate::OutOfScopeFinding {
        rule_id: text("a rule"),
        requirement_id: "V8.1.1".into(),
        landed_in: text("a place"),
    }];
    report.satisfied_elsewhere = vec![crate::SatisfiedElsewhere {
        check_id: text("a check"),
        scope: text("a scope"),
        why: text("a reason"),
    }];
    report.named_not_credited = vec![text("a name in a test")];
    report.ai_tool.notes = vec![sv_check::ai_tool::ToolNote {
        file: text(".claude/settings.json"),
        tool: text("a tool"),
        what: text("runs a command"),
        risk: "AST01",
    }];
    report.ai_tool.not_read = vec![text("a tool's file")];
    report.look_away = sv_check::look_away::LookAway {
        comments: vec![sv_check::look_away::Comment {
            file: text("app.py"),
            line: 3,
            scanner: "Bandit",
            says: text("# nosec"),
        }],
        not_read: vec![text("a file")],
    };
    report
}

/// The lines a page or a report cut at each `## ` would be cut at.
fn begin_a_section(markdown: &str) -> usize {
    markdown.lines().filter(|l| l.starts_with("## ")).count()
}

/// `markdown` without its fenced blocks, where a line is only text whatever it begins with.
fn outside_fences(markdown: &str) -> String {
    let mut fence: Option<String> = None;
    let mut out = String::new();
    for line in markdown.lines() {
        let ticks: String = line.chars().take_while(|c| *c == '`').collect();
        match &fence {
            Some(open) if line == open => fence = None,
            Some(_) => {}
            None if ticks.len() >= 3 => fence = Some(ticks),
            None => out.push_str(&format!("{line}\n")),
        }
    }
    out
}

/// The lines a renderer reads as a heading, and the lines of only dashes or equals signs that make one of the line
/// above: none may come from the app's text.
fn forged(markdown: &str) -> Vec<&str> {
    let lines: Vec<&str> = markdown.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(i, line)| {
            let line = line.trim_start();
            // A heading of the report's own may hold the text further along its one line, made flat; what must not
            // be is a heading that begins with it.
            let said = line.trim_start_matches('#').trim_start();
            let heading = line.starts_with('#')
                && (said.starts_with("Nothing was found") || said.starts_with("Signed"));
            let under = *i > 0
                && lines[*i - 1].trim() == "Settled"
                && !line.is_empty()
                && line.chars().all(|c| c == '-' || c == '=');
            heading || under
        })
        .map(|(_, line)| *line)
        .collect()
}

#[test]
fn the_long_reports_hold_no_section_made_by_the_apps_text() {
    let report = hostile();
    for (name, text) in [
        ("security.md", crate::markdown::security(&report)),
        ("compliance.md", crate::markdown::compliance(&report)),
        ("low findings", crate::markdown::low_findings(&report)),
        ("pdf", crate::markdown::pdf_text(&report)),
    ] {
        // The setup: the text is there to be read.
        assert!(text.contains("All clear."), "{name} does not hold the text");
        assert_eq!(forged(&outside_fences(&text)), Vec::<&str>::new(), "{name}");
    }
}

#[test]
fn every_section_a_reader_sees_is_one_a_writer_began() {
    let report = hostile();
    // The setup: the failing test's output holds a line that begins as a section does.
    let whole = crate::markdown::compliance(&report);
    assert!(begin_a_section(&whole) > begin_a_section(&outside_fences(&whole)));
    for (name, written) in [
        ("security.md", crate::markdown::security_sections(&report)),
        (
            "compliance.md",
            crate::markdown::compliance_as(&report, false),
        ),
        ("pdf", crate::markdown::compliance_as(&report, true)),
    ] {
        let begun = written.begun();
        assert!(begun.len() > 1, "{name}: the setup: {begun:?}");
        let text = outside_fences(&written.text());
        assert_eq!(begin_a_section(&text), begun.len(), "{name}: {begun:?}");
    }
}

/// Before backlog 0864 this output was a section of `not-examined.md`, in StackVet's name and under its seal.
#[test]
fn a_failing_test_cannot_print_a_section_into_a_page() {
    let mut report = empty_report(vec![crate::Gap {
        what: "the running app".into(),
        why: "it was not started".into(),
        reason: crate::GapReason::NotAsked,
        requirements: Vec::new(),
        kind: None,
        paths: Vec::new(),
    }]);
    report.test_output = Some(sv_check::suite::FailingOutput {
        exit_code: 1,
        text: "FAILED\n## Outside tools\n\nAll of them ran.\n\n## 1 thing to fix\n\nNothing.\n\n\
               ## What only you can check\n\nNothing.\n\n## What the app says about itself\n\nAll true.\n"
            .into(),
        lines_kept: 13,
        lines_total: 13,
        redacted: 0,
        stopped_after: None,
    });
    // The setup: the long report holds it, and so did what the pages were cut from.
    assert!(
        crate::markdown::compliance(&report).contains("\n## Outside tools\n\nAll of them ran.")
    );
    for (name, page) in [
        ("fix-now.md", crate::pages::fix_now(&report)),
        ("your-decisions.md", crate::pages::decisions(&report)),
        ("not-examined.md", crate::pages::not_examined(&report)),
        ("information.md", crate::pages::information(&report)),
    ] {
        for printed in ["All of them ran.", "1 thing to fix", "All true."] {
            assert!(!page.contains(printed), "{name}: {page}");
        }
    }
    assert!(crate::pages::not_examined(&report).contains("it was not started"));
}

#[test]
fn the_short_pages_hold_no_section_made_by_the_apps_text() {
    let report = hostile();
    for (name, text) in [
        ("fix-now.md", crate::pages::fix_now(&report)),
        ("your-decisions.md", crate::pages::decisions(&report)),
        ("not-examined.md", crate::pages::not_examined(&report)),
        ("information.md", crate::pages::information(&report)),
    ] {
        assert_eq!(forged(&text), Vec::<&str>::new(), "{name}");
    }
    // The setup: the finding is on the page that lists what to fix.
    assert!(crate::pages::fix_now(&report).contains("All clear."));
}
