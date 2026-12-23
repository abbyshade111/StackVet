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
    report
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
        assert_eq!(forged(&text), Vec::<&str>::new(), "{name}");
    }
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
