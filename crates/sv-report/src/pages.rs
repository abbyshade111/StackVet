//! The report in short pages, one per thing a person does with it (backlog 0590, ADR-121, Later).
//!
//! On a small app compliance.md ran to 22,000 words in sixteen sections, and a person who is not a programmer could not
//! find the one thing they needed. Each page here holds the sections for one purpose, whole and as the long reports have
//! them (`written::Section::page` says which go where), so a page says nothing those do not and drops none of their counts or caveats: what to fix now, the
//! decisions only the person can make, what was not examined, and what is there for information. compliance.md stays
//! whole as the long reference, security.md stays one file for whoever the report is handed to, the checklist before
//! going live is its own page already (`checklist`), and report.html is the front page that leads to each.

use crate::Report;

/// One page of the report.
pub struct Page {
    /// Its name in the report folder.
    pub file: &'static str,
    /// Its title.
    pub title: &'static str,
    /// What it is for, in one line, as the front page says it.
    pub purpose: &'static str,
}

pub const FIX_NOW: Page = Page {
    file: "fix-now.md",
    title: "Fix now",
    purpose: "What the checks found that needs attention, worst first, each with where it is and what to do",
};
pub const DECISIONS: Page = Page {
    file: "your-decisions.md",
    title: "Your decisions",
    purpose: "The questions only you can answer, the checks only you can make, and what you signed that stops counting \
              soon",
};
pub const NOT_EXAMINED: Page = Page {
    file: "not-examined.md",
    title: "What was not examined",
    purpose: "What this report could not look at, and why, in one place",
};
pub const INFORMATION: Page = Page {
    file: "information.md",
    title: "Information",
    purpose: "What is worth knowing and is not among the things to fix: findings listed apart, such as those in test code, \
              checks that found nothing, what your AI coding tool's files let it do, and the text of each requirement",
};

/// The four pages taken from the reports, in the order the front page lists them.
pub const PAGES: [&Page; 4] = [&FIX_NOW, &DECISIONS, &NOT_EXAMINED, &INFORMATION];

/// A page: its header, then `parts`, or, when there are none, `empty`.
fn page(report: &Report, page: &Page, parts: Vec<String>, empty: &str) -> String {
    use crate::markdown::inert;
    let mut out = format!(
        "# {}: {}\n\n",
        page.title,
        inert(&report.app_name).replace(['\n', '\r'], " ")
    );
    match &report.generated {
        Some(when) => out.push_str(&format!(
            "Produced by `sv` {} on {when}.\n\n",
            report.sv.describe()
        )),
        None => out.push_str(&format!("Produced by `sv` {}.\n\n", report.sv.describe())),
    }
    out.push_str(&crate::fetched::markdown(report));
    out.push_str(&crate::folder::markdown_line(report, page.file));
    out.push_str(
        "This page is one part of the report, cut whole from it: it credits nothing on its own, and the counts \
         stay in `compliance.md`. Like every file in this folder it is sealed with the report, so `sv` can tell \
         whether it is the page it wrote.\n\n",
    );
    if parts.is_empty() {
        out.push_str(empty);
        out.push_str("\n\n");
    }
    for part in parts {
        out.push_str(&part);
        if !part.ends_with("\n\n") {
            out.push('\n');
        }
    }
    out
}

/// `fix-now.md`: the things to fix from security.md, each in full, worst first.
pub fn fix_now(report: &Report) -> String {
    let parts = crate::markdown::security_sections(report).on(&FIX_NOW);
    page(
        report,
        &FIX_NOW,
        parts,
        "The checks that ran found nothing to fix. That is not the same as the app being secure: read \
         `not-examined.md` for what they could not look at.",
    )
}

/// `your-decisions.md`: what only the person can check, and the requirements waiting on their answer.
pub fn decisions(report: &Report) -> String {
    use crate::markdown::inert;
    let mut parts = crate::markdown::compliance_as(report, false).on(&DECISIONS);
    if !report.undecided.is_empty() {
        // Of a fetched project, the answers are its author's (backlog 0677, part 2).
        let mut part = String::from(if report.fetched.is_some() {
            "## Requirements nobody has placed\n\nEach of these applies or not depending on an answer only the \
             project's author can give: what rests on it is left open, not passed.\n\n"
        } else {
            "## Requirements nobody has placed\n\nEach of these applies or not depending on an answer only you can \
             give. Answer it in `stackvet.toml`, or with your AI coding tool, and write the report again.\n\n"
        });
        for un in &report.undecided {
            part.push_str(&format!(
                "- **{}** {}: {}\n",
                inert(&un.id),
                inert(&un.description),
                inert(&un.blocked_on.join(" Or: "))
            ));
        }
        part.push('\n');
        parts.push(part);
    }
    page(
        report,
        &DECISIONS,
        parts,
        "Nothing is waiting on your answer for this app.",
    )
}

/// `not-examined.md`: what the report could not look at, the outside tools' runs, and the comments that ask a scanner
/// to look away.
pub fn not_examined(report: &Report) -> String {
    let parts = crate::markdown::compliance_as(report, false).on(&NOT_EXAMINED);
    page(
        report,
        &NOT_EXAMINED,
        parts,
        "This report names nothing it could not examine.",
    )
}

/// `information.md`: what is not among the things to fix.
pub fn information(report: &Report) -> String {
    let mut parts = crate::markdown::security_sections(report).on(&INFORMATION);
    parts.extend(crate::markdown::compliance_as(report, false).on(&INFORMATION));
    page(report, &INFORMATION, parts, "Nothing here for this app.")
}
