//! The reports as Markdown.
//!
//! Escaping is the whole risk here and it is not theoretical: a requirement description containing a
//! pipe breaks the table it is in, and a file path containing one breaks the row that names the file
//! a credential was found in. `cell` escapes the backslash **before** the pipe, because doing it the
//! other way turns `\` into `\\` after `|` has already become `\|`, leaving `\\|` — an escaped
//! backslash followed by a live pipe, which is the bug back again.

use crate::written::{Section, Written};
use crate::{Report, Status};

/// Escapes one table cell.
pub fn cell(text: &str) -> String {
    // Backslash first. See the module comment; the order is the entire point of this function.
    let escaped = inert(text).replace('|', "\\|");
    // A newline inside a cell ends the row, whatever else has been escaped.
    escaped.replace(['\n', '\r'], " ")
}

/// Text that came from the app, or passed through it, made inert: no link, image, or HTML of its
/// own, while `sv`'s own code spans (`` `.env` ``) still read as code. Until 5 October 2026 an app
/// name, a file path, or a value the app sent back went into security.md and compliance.md as it
/// was, so `[click](https://…)`, `![](https://tracker…)`, or `<img src=…>` in any of them was live
/// wherever the Markdown was shown, and a backtick in a file name let the rest of it out of the code
/// span it was put in (R13 of the deep review). report.html already escaped them.
///
/// Code spans are found as CommonMark finds them, a run of backticks closed by the next run of the
/// same length, so what is escaped is exactly what a renderer would read as Markdown. Outside them,
/// `\`, `[`, `]`, and `<` are escaped; inside, nothing is, since nothing there is read as Markdown.
///
/// And no line of it is a heading (the review of 23 December 2026). Text of several lines (a finding's words, an
/// answer in `stackvet.toml`, what a test printed) could hold a line `## Nothing was found`, which a renderer shows
/// as a section of the report's own and the short pages, cut from the report by its `## ` lines, took as one. A `#`
/// that begins a line is escaped, and so is a line of only `=` or `-`, which makes a heading of the line above it.
pub fn inert(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let run_at = |i: usize| chars[i..].iter().take_while(|c| **c == '`').count();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut line_start = true;
    while i < chars.len() {
        if line_start {
            line_start = false;
            let indent = chars[i..]
                .iter()
                .take_while(|c| **c == ' ' || **c == '\t')
                .count();
            let line: Vec<char> = chars[i + indent..]
                .iter()
                .copied()
                .take_while(|c| *c != '\n' && *c != '\r')
                .collect();
            let rule = |mark: char| {
                line.contains(&mark) && line.iter().all(|c| *c == mark || *c == ' ' || *c == '\t')
            };
            if line.first() == Some(&'#') || rule('=') || rule('-') {
                out.extend(&chars[i..i + indent]);
                out.push('\\');
                out.push(line[0]);
                i += indent + 1;
                continue;
            }
        }
        let c = chars[i];
        if c == '\n' || c == '\r' {
            line_start = true;
        }
        if c == '`' {
            let n = run_at(i);
            // The closing run: the next run of exactly `n` backticks.
            let mut j = i + n;
            let mut close = None;
            // Never past the end of the line: a blank line, a list item, or a heading ends the
            // paragraph, and a span with it (the review of 6 October, item 15). Stopping at any line
            // end escapes a little more than a renderer would read, never less.
            while j < chars.len() && chars[j] != '\n' {
                if chars[j] == '`' {
                    let m = run_at(j);
                    if m == n {
                        close = Some(j);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            match close {
                Some(j) => {
                    out.extend(&chars[i..j + n]);
                    i = j + n;
                }
                None => {
                    // An unclosed run is plain backticks, and must not open a span later.
                    for _ in 0..n {
                        out.push_str("\\`");
                    }
                    i += n;
                }
            }
            continue;
        }
        match c {
            '\\' => out.push_str("\\\\"),
            '[' => out.push_str("\\["),
            ']' => out.push_str("\\]"),
            '<' => out.push_str("&lt;"),
            other => out.push(other),
        }
        i += 1;
    }
    out
}

/// A file path or other value of the app's, shown as code whatever it holds: a code span opened
/// with more backticks than any run inside it, so a backtick in a file name cannot close it early.
pub fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let text = text.replace(['\n', '\r'], " ");
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// One requirement's status, in the words the table prints. Shared so the grouped tables and
/// anything else that lists a requirement cannot drift apart in how they describe the same state.
fn status_cell(line: &crate::RequirementLine) -> String {
    let shown = match line.status {
        Status::NeedsAttention => {
            format!("**{}** ({})", line.status.label(), line.findings.join(", "))
        }
        Status::Checked | Status::CheckedInPart => format!(
            "{} ({})",
            line.status.label(),
            line.checked_by
                .iter()
                .map(|c| format!("{} ({})", c.scope, c.check_id))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::AppTested => format!(
            "{} \u{2014} written by your AI coding tool, not a check of sv's: {}",
            line.status.label(),
            line.tested_by
                .iter()
                .map(|c| c.scope.clone())
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::ByHand => format!(
            "{} \u{2014} {}: {}",
            line.shown_label(),
            line.whose_word(),
            line.by_hand
                .iter()
                .map(|c| c.scope.clone())
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::Attested | Status::Stated => format!(
            "{} \u{2014} {}, not a check: {}",
            line.shown_label(),
            line.whose_word(),
            line.attested_by
                .iter()
                .map(|c| c.scope.clone())
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::Documented => format!(
            "{} \u{2014} {} {}",
            line.shown_label(),
            if line.confirmed_only() {
                "your AI coding tool wrote this, and a person confirmed it, in"
            } else {
                "you answered this in"
            },
            line.documented_by
                .iter()
                .map(|c| c.scope.clone())
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::NotVerified if !line.supported_by.is_empty() => format!(
            "{} — a person has to answer it; supporting: {}",
            line.status.label(),
            line.supported_by
                .iter()
                .map(|c| format!("{} ({})", c.scope, c.check_id))
                .collect::<Vec<_>>()
                .join("; ")
        ),
        Status::NotVerified => line.status.label().to_owned(),
    };
    // Information-only findings sit beside whatever the status is, never in place of it.
    format!("{shown}{}{}", line.counting_note(), line.information_note())
}

pub fn compliance(report: &Report) -> String {
    compliance_as(report, false).text()
}

/// The text `report.pdf` is laid out from (ADR-116): `compliance.md`'s order, with each finding written out in full
/// where `compliance.md` gives a line and points to `security.md`, what was set aside with them, and every low-severity
/// finding in full before the appendix, so the one file holds the whole report and nothing in it twice.
pub fn pdf_text(report: &Report) -> String {
    compliance_as(report, true).text()
}

pub(crate) fn compliance_as(report: &Report, pdf: bool) -> Written {
    let mut out = Written::default();
    let c = &report.counts;
    out.push_str(&format!(
        "# {} — {}\n\n",
        inert(&report.app_name).replace(['\n', '\r'], " "),
        if pdf {
            "the security report"
        } else {
            "what applies, and what is known"
        }
    ));
    let made_by = report.sv.describe();
    if let Some(when) = &report.generated {
        out.push_str(&format!(
            "Produced by `sv` {made_by} on {when}. ASVS level {}.\n\n",
            report.target_level
        ));
    } else {
        out.push_str(&format!(
            "Produced by `sv` {made_by}. ASVS level {}.\n\n",
            report.target_level
        ));
    }
    out.push_str(&crate::fetched::markdown(report));
    if pdf {
        // The PDF's own line, then what its fonts cannot show (ADR-116).
        out.push_str(&crate::folder::markdown_line(report, crate::pdf::FILE));
        out.push_str(&format!("*{}*\n\n", crate::pdf::FONTS_NOTE));
    } else {
        out.push_str(&crate::folder::markdown_line(report, "compliance.md"));
    }

    // The short version, before any of the explaining. See `crate::bluf`.
    out.begin(Section::ShortVersion, "The short version");
    out.push_str(&format!("{}\n\n", crate::bluf::headline(report)));
    // The things the headline counts, named under it before anything else (backlog 0635).
    let (worst, rest) = crate::bluf::worst_findings(report);
    if !worst.is_empty() {
        out.push_str(&format!("{}\n\n", crate::bluf::WORST_LEAD));
        for f in worst {
            out.push_str(&format!(
                "- **{}** — {} ({})\n",
                cell(&f.title),
                cell(f.severity.name()),
                cell(&f.rule_id)
            ));
        }
        if rest > 0 {
            out.push_str(&format!(
                "- {}\n",
                crate::bluf::more_line(rest, if pdf { "below" } else { "in security.md" })
            ));
        }
        out.push('\n');
    }
    if let Some(line) = crate::baseline_line(report) {
        out.push_str(&format!("{}\n\n", inert(&line)));
    }
    // The build record in short, and its details in a paragraph of their own (backlog 0635).
    if let Some((lead, details)) = crate::build_loop_lines(report) {
        out.push_str(&format!("{}\n\n", inert(&lead)));
        if !details.is_empty() {
            out.push_str(&format!(
                "*How this record is kept, and what else it says:* {}\n\n",
                inert(&details)
            ));
        }
    }
    if let Some(line) = crate::went_same_line(report) {
        out.push_str(&format!("**{}**\n\n", inert(&line)));
    }
    if let Some(line) = crate::slowest_line(report) {
        out.push_str(&format!("{}\n\n", inert(&line)));
    }
    // The bill of materials beside the report (backlog 0382).
    out.push_str(&format!("{}\n\n", crate::sbom_line(report)));
    out.push_str(&format!("{}\n\n", crate::sarif_line(report)));
    if let Some(line) = crate::advisories_line(report) {
        out.push_str(&format!("{}\n\n", inert(&line)));
    }
    out.push_str("Of the requirements that apply to this app:\n\n");
    for (label, n) in crate::bluf::counted(report) {
        out.push_str(&format!("- **{n}** — {label}\n"));
    }
    out.push('\n');
    out.push_str(&format!("{}\n\n", crate::bluf::held_to(report)));
    if let Some(line) = crate::bluf::not_run_line(report) {
        out.push_str(&format!("{line}\n\n"));
    }
    let steps = crate::bluf::next_steps(report);
    if !steps.is_empty() {
        out.push_str("### What to do next\n\n");
        for (i, step) in steps.iter().enumerate() {
            out.push_str(&format!(
                "{}. {} *({})*\n",
                i + 1,
                step.what,
                step.where_to_look
            ));
        }
        out.push('\n');
    }

    if let Some(line) = crate::lapses::one_line(report) {
        out.push_str(&format!("{line}\n\n"));
    }

    // The things to fix lead, worst first, before how the report was made and what was not examined (ADR-110).
    // Each is set out in full in security.md; here a line each, so the reader of this file meets them first.
    let (app, _) = crate::app_then_tests(report);
    let (fix, notes) = crate::fix_then_notes(app);
    if pdf {
        // Here the findings are set out in full, as security.md sets them out, with what was set aside.
        security_findings(&mut out, report, true);
        set_aside(&mut out, report);
    } else if !fix.is_empty() {
        out.begin(Section::ToFix, &to_fix(fix.len()));
        out.push_str(&format!(
            "Worst first. Each is in security.md, with why it matters and what to do.{}\n\n",
            match notes.len() {
                0 => String::new(),
                1 => " One more is a note worth knowing, not a thing to fix: it is under \"Worth knowing\" in security.md.".to_owned(),
                k => format!(" {k} more are notes worth knowing, not things to fix: they are under \"Worth knowing\" in security.md."),
            }
        ));
        for f in &fix {
            out.push_str(&format!(
                "- **{}** {} — {} line {}\n",
                f.severity.name(),
                cell(&f.title),
                // In a span its own backticks cannot close (`code`). Until 23 December 2026 this was `cell` between
                // two backticks: `cell` leaves a balanced pair of backticks alone as a code span, the two added
                // here paired with them instead, and what stood between the file name's own was live Markdown.
                code(&crate::one_line(&f.location.file)),
                f.location.line
            ));
        }
        out.push('\n');
    }

    crate::lapses::markdown(&mut out, report);

    out.begin(Section::HowMade, "How this report was made");
    if let Some(note) = &report.run_note {
        // The note quotes stackvet.toml (the health path) and what the app sent back, so it is
        // app text, as `report.html` already treats it (backlog 0312).
        out.push_str(&format!("{}\n\n", inert(note)));
    }
    if !report.run_steps.is_empty() {
        out.push_str(&format!(
            "<details>\n<summary>The {} things it did while the app ran</summary>\n\n",
            report.run_steps.len()
        ));
        for step in &report.run_steps {
            out.push_str(&format!("- {}\n", cell(step)));
        }
        out.push_str("\n</details>\n\n");
    }
    if let Some(t) = &report.test_output {
        out.push_str(&format!("{}\n\n", crate::test_output_intro(t)));
        if !t.text.is_empty() {
            // A fence longer than any run of backticks in the output, so nothing in it ends it.
            let longest = t.text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
            let fence = "`".repeat(longest.max(2) + 1);
            out.push_str(&format!("{fence}text\n{}\n{fence}\n\n", t.text));
        }
    }
    out.push_str(&format!("{}\n\n", crate::lede(c, "**", "**")));
    if c.ai_process > 0 {
        out.push_str(&format!(
            "A further {} about how the app is built with an AI coding tool, from OWASP AISVS \
             Appendix C, are counted apart: see \"How the app is built with AI\", below.\n\n",
            c.ai_process
        ));
    }
    out.push_str(
        "There is no line in this report that says a requirement passed, because nothing here is \
         able to establish that. A requirement marked *checked* had at least one automated check look \
         at it and find nothing wrong, over the coverage named beside it — which is worth having and is not the same as the requirement \
         being met. One marked as answered in the security notes, checked by hand, or answered \
         yes rests on your word or your AI coding tool's, which is shown as exactly that and never \
         as checked. Everything else applicable is *not verified*: nothing has produced evidence \
         either way.\n\n",
    );
    if c.not_assessed > 0 {
        out.push_str(&format!(
            "A further **{} requirements could not even be placed**: nobody has answered the \
             question that decides whether they apply. They are listed at the end with the question \
             in each case. They are not exclusions and they are not passes.\n\n",
            c.not_assessed
        ));
    }

    out.push_str("| | count |\n|---|---:|\n");
    // Every status, so the rows add up to what applies: see `Counts::by_status`.
    for (status, n) in c.by_status() {
        out.push_str(&format!("| {} | {n} |\n", status.applies_row()));
    }
    out.push_str(&format!("| Does not apply | {} |\n", c.not_applicable));
    out.push_str(&format!(
        "| Not assessed — nobody has answered | {} |\n",
        c.not_assessed
    ));
    out.push_str(&format!(
        "| Above this app's target level (ASVS level {}) | {} |\n\n",
        report.target_level, c.out_of_level
    ));
    if let Some(line) = crate::resting_on_a_no(&report.excluded, &report.claims) {
        out.push_str(&format!("{line}\n\n"));
    }

    if !report.gaps.is_empty() {
        out.begin(Section::NotExamined, "What was not examined");
        out.push_str(
            "Each of these is a limit on what the rest of this report can mean.\n\n\
             | not examined | why |\n|---|---|\n",
        );
        for gap in &report.gaps {
            out.push_str(&format!(
                "| {} | {} |\n",
                cell(&gap.what),
                cell(&crate::fetched::gap_why(report, gap))
            ));
        }
        out.push('\n');
    }

    // What each outside tool did, after what was not examined (backlog 0379).
    let tools = crate::outside_tools(report);
    if !tools.is_empty() {
        out.begin(Section::OutsideTools, "Outside tools");
        if crate::no_outside_tool_ran(&tools) {
            out.push_str(&format!(
                "None ran this time: {}. They run with every `sv report` at a terminal unless `--no-tools` is given; the MCP server and the GitHub Action run them only when you set them up to.\n\n",
                tools.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", ")
            ));
        } else {
            out.push_str(&format!(
                "{}\n\n| tool | what happened | version | found | agreed with another check | took |\n|---|---|---|---:|---:|---:|\n",
                crate::OUTSIDE_TOOLS_SECTION
            ));
            for r in &tools {
                out.push_str(&format!(
                    "| {} | {} | {} | {} | {} | {} |\n",
                    cell(&r.name),
                    cell(&r.what),
                    cell(r.version.as_deref().unwrap_or("")),
                    r.found,
                    r.agreed,
                    r.took.as_deref().unwrap_or("")
                ));
            }
            out.push('\n');
        }
    }

    // The routes in the code no request reached (backlog 0887; ADR-173).
    if let Some(unasked) = &report.unasked_routes {
        crate::unasked_routes::markdown(&mut out, unasked);
    }

    // The comments that tell a scanner to look away (backlog 0400), after the tools they speak to.
    let look_away = &report.look_away;
    if !look_away.comments.is_empty() {
        out.begin(
            Section::LookAway,
            "Comments that tell a scanner to look away",
        );
        out.push_str(&format!(
            "{}\n\n| file | line | scanner | what it says |\n|---|---:|---|---|\n",
            crate::LOOK_AWAY_SECTION
        ));
        for c in &look_away.comments {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                cell(&code(&c.file)),
                c.line,
                cell(c.scanner),
                cell(&code(&c.says))
            ));
        }
        out.push('\n');
        if !look_away.not_read.is_empty() {
            out.push_str(&format!(
                "Not read for them: {}.\n\n",
                inert(&look_away.not_read.join("; "))
            ));
        }
    }

    // By chapter, with what does not apply counted beside what does, and the requirements' own
    // words in an appendix at the end. See `crate::chapters` for why.
    out.begin(Section::Requirements, "Requirements that apply");
    if let Some(note) = crate::plain_note(report) {
        out.push_str(&format!(
            "{note} The standard's words are in the appendix at the end.\n\n"
        ));
    }
    requirements_by_chapter(&mut out, report);

    ai_process(&mut out, report);

    threats(&mut out, report);

    only_you(&mut out, report);

    // What the hook record showed, read only with the person's consent for this run (backlog 0566, ADR-122).
    if let Some(seen) = &report.hook_record {
        out.begin(Section::HookRecord, crate::hook::HEADING);
        let (lines, command) = crate::hook::sentences(seen, &report.requirements);
        for line in lines {
            let line = inert(&line).replace(crate::hook::COMMAND, &code(command.unwrap_or("")));
            out.push_str(&format!("{line}\n\n"));
        }
    }

    // What the AI coding tool did that is worth a look (backlog 0630, ADR-131): decides nothing.
    if let Some(t) = &report.tool_behavior {
        out.begin(Section::ToolBehavior, crate::tool_behavior::HEADING);
        for line in crate::tool_behavior::sentences(t) {
            out.push_str(&format!("{}\n\n", inert(&line)));
        }
        if !t.seen.is_empty() {
            out.push_str("| Kind | What was seen | Where |\n|---|---|---|\n");
            for s in &t.seen {
                out.push_str(&format!(
                    "| {} | {} | {} |\n",
                    s.kind.label(),
                    cell(&s.what),
                    cell(&s.place)
                ));
            }
            out.push('\n');
        }
    }

    // The AI coding tool's own files (ADR-049): apart from the app's grade, and graded by nothing.
    if !report.ai_tool.notes.is_empty() || !report.ai_tool.not_read.is_empty() {
        out.begin(
            Section::AiToolFiles,
            "What your AI coding tool's files let it do",
        );
        out.push_str("These files in the project folder belong to the AI coding tool you build with, not to the app, so nothing here counts toward the app's grade or any requirement. Each line is something a file lets the tool do on the computer that opens this folder: run a command, send its work or its key somewhere, act without asking, or start a server. You may have set it up on purpose. If you did not, or do not know where it came from, look before you trust the folder. Claude Code asks before it uses a folder's own settings for the first time. The risk column names the OWASP Agentic Skills Top 10 risk it speaks to; that list is not one this report is graded against.\n\n");
        if !report.ai_tool.notes.is_empty() {
            out.push_str("| file | tool | what it lets the tool do | risk |\n|---|---|---|---|\n");
            for note in &report.ai_tool.notes {
                out.push_str(&format!(
                    "| {} | {} | {} | {} |\n",
                    cell(&format!("`{}`", note.file)),
                    cell(&note.tool),
                    cell(&note.what),
                    cell(note.risk)
                ));
            }
            out.push('\n');
        }
        if !report.ai_tool.not_read.is_empty() {
            out.push_str(&format!(
                "Not read: {}.\n\n",
                inert(&report.ai_tool.not_read.join("; "))
            ));
        }
    }

    tests_to_write(&mut out, report);

    outside_the_tables(&mut out, report);

    if pdf {
        let low: Vec<&sv_check::Finding> = report
            .findings
            .iter()
            .filter(|f| crate::is_grouped_low(f))
            .collect();
        if !low.is_empty() {
            out.begin(Section::EveryLow, "Every low-severity finding");
            out.push_str(&format!(
                "{} finding{}, grouped by rule above. Each counts as a finding.\n\n",
                low.len(),
                if low.len() == 1 { "" } else { "s" }
            ));
            for finding in low {
                finding_section(&mut out, report, finding);
            }
        }
    }
    appendix(&mut out, report);
    out
}

/// How the app is built with AI, when the report has lines on it. Part of `compliance_as`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn ai_process(out: &mut Written, report: &Report) {
    if !report.ai_process.lines.is_empty() {
        let p = &report.ai_process;
        out.begin(
            Section::AiProcess,
            "How the app is built with AI (OWASP AISVS Appendix C)",
        );
        out.push_str(&format!("{}\n\n", p.summary()));
        out.push_str("| requirement | what happens to it | what it asks for |\n|---|---|---|\n");
        for line in &p.lines {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                cell(&line.id),
                cell(crate::AiProcess::route_text(report, line.route)),
                cell(&line.description)
            ));
        }
        out.push('\n');
    }
}

/// The threats the app's own threat model names, when it has one. Part of `compliance_as`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn threats(out: &mut Written, report: &Report) {
    if !report.threats.is_empty() {
        out.begin(Section::Threats, "Threats");
        out.push_str(&format!("{}\n\n", crate::threats::INTRO));
        let parts: Vec<String> = report
            .threat_parts
            .iter()
            .map(|p| match p.present {
                Some(true) => p.name.clone(),
                _ => format!(
                    "{} (not known: stackvet.toml does not answer {})",
                    p.name,
                    p.unanswered
                        .iter()
                        .map(|c| format!("`{c}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            })
            .collect();
        out.push_str(&format!(
            "Parts of the app: {}.\n\n",
            inert(&parts.join("; "))
        ));
        out.push_str(&format!(
            "{}\n\n",
            crate::threats::count_line(&report.threats)
        ));
        out.push_str("| threat | status | part of the app | what could happen | the requirements that answer it |\n|---|---|---|---|---|\n");
        for line in &report.threats {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                cell(&format!(
                    "{} ({})",
                    line.id,
                    crate::threats::stride_words(&line.stride)
                )),
                cell(&line.shown()),
                cell(&line.element_name),
                cell(&line.description),
                cell(&crate::threats::evidence_words(line))
            ));
        }
        out.push('\n');
        if let Some(release) = &report.threat_atlas_release {
            let mapped: Vec<_> = report
                .threats
                .iter()
                .filter(|l| !l.atlas.is_empty())
                .collect();
            if !mapped.is_empty() {
                out.push_str("### For a security reviewer: these threats in MITRE ATLAS\n\n");
                out.push_str(&format!("{}\n\n", crate::threats::atlas_intro(release)));
                out.push_str(
                    "| threat | MITRE ATLAS technique | what the two share |\n|---|---|---|\n",
                );
                for line in mapped {
                    for r in &line.atlas {
                        out.push_str(&format!(
                            "| {} | {} | {} |\n",
                            cell(&line.id),
                            cell(&format!("{} {}", r.id, r.name)),
                            cell(&r.because)
                        ));
                    }
                }
                out.push('\n');
            }
        }
    }
}

/// What only the owner can check, high up, and what only the live site can answer. Part of `compliance_as`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn only_you(out: &mut Written, report: &Report) {
    // High up, and above "Tests worth writing first": these are the ones nothing will ever settle
    // on its own, so they are the part of the work that cannot be delegated to a tool.
    if !report.only_you_can_check.is_empty() {
        out.begin(Section::OnlyYou, "What only you can check");
        out.push_str(&format!(
            "{} of the requirements that apply cannot be settled by any tool: they ask what your \
             rules are, how the app is built, or what is true of it in production. Each one below \
             says what doing something about it involves. None of them is counted as met — doing \
             the thing is what would change that, not reading it here.\n\n",
            report.only_you_can_check.len()
        ));
        if report.no_instructions_yet > 0 {
            out.push_str(&format!(
                "A further {} are the Secure by Design and AISVS design-review controls, which \
                 are not listed one by one: those standards are checklists already, and repeating \
                 them here would be another wall of text. They are in the table above, and in the \
                 standards themselves.\n\n",
                report.no_instructions_yet
            ));
        }
        out.push_str("| requirement | what to do | how |\n|---|---|---|\n");
        for item in &report.only_you_can_check {
            out.push_str(&format!(
                "| {} — {} | {} | {} |\n",
                cell(&item.id),
                cell(&item.title),
                cell(crate::fetched::route_said(report, item.route)),
                cell(
                    &(match &item.where_to_look {
                        Some(where_to_look) =>
                            format!("{} **Where to look:** {where_to_look}", item.asked()),
                        None => item.asked(),
                    } + &rests_on(item)
                        + &in_the_packages(item))
                )
            ));
        }
        out.push('\n');
    }

    // What only the live site can answer, for an app that will be on the internet (`crate::live`).
    if !report.before_going_live.is_empty() {
        out.begin(Section::BeforeGoingLive, "Before going live");
        out.push_str("These can be answered only by the app's own live site, so nothing in this report has checked them, and none is counted as met. Once the app is on the internet at its own address, run `sv probe` against it: it makes a handful of read-only requests to that address and nothing else, sends no cookies or credentials, and cannot change anything. It prints its answers where it runs; they are not added to this report.\n\n");
        out.push_str("| requirement | what it asks | how |\n|---|---|---|\n");
        for item in &report.before_going_live {
            let how = match (&item.command, &item.by_hand) {
                (Some(command), _) => format!("`{command}` asks this."),
                (None, Some(by_hand)) => by_hand.clone(),
                (None, None) => String::new(),
            };
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                cell(&item.id),
                cell(&item.what),
                cell(&how)
            ));
        }
        out.push('\n');
    }
}

/// The tests worth writing first, level 1 only, with how many deeper ones `sv mcp` and report.json hold. Part of `compliance_as`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn tests_to_write(out: &mut Written, report: &Report) {
    // Level 1 only. The whole list is 87 rows of requirement ids for an owner who is not a
    // programmer, and it reads as a to-do list aimed at somebody else — which it is: its real
    // audience is the AI coding tool, and `sv mcp` gives that one the complete list. What is left
    // here is the short list a person could hand to whoever writes their tests.
    let level_one: Vec<&crate::TestToWrite> = report
        .tests_to_write
        .iter()
        .filter(|t| t.level == 1)
        .collect();
    let deeper = report.tests_to_write.len() - level_one.len();
    if !level_one.is_empty() || !report.named_not_credited.is_empty() {
        out.begin(Section::TestsToWrite, "Tests worth writing first");
        out.push_str(
            "Nothing produced evidence about these, and no test in the app names them. A test that \
             names a requirement's id and passes is the one way to give evidence about any \
             requirement, including the ones no check here can reach. These are the level 1 ones. \
             Name only what a test really checks: nothing here can tell whether it does.\n\n",
        );
        if deeper > 0 {
            out.push_str(&format!(
                "{deeper} more are at level 2 and above. They are not listed here, because a list \
                 that long is not something a person works through; `sv mcp` gives the whole list \
                 to your AI coding tool, and report.json carries it under `tests_to_write`.\n\n"
            ));
        }
        if report.not_for_tests > 0 {
            out.push_str(&format!("{} more have no evidence and are not listed at all, because an application's own tests cannot show them: they ask for documentation, a deployment setting, a development process, or a design decision, and a person answers them.\n\n", report.not_for_tests));
        }
        if !report.named_not_credited.is_empty() {
            out.push_str(&format!(
                "Named in a test and still without evidence, because the tests were not run here or \
                 did not pass: {}.\n\n",
                inert(&report.named_not_credited.join(", "))
            ));
        }
        if !level_one.is_empty() {
            out.push_str("| requirement | what it asks for |\n|---|---|\n");
            for t in &level_one {
                out.push_str(&format!("| {} | {} |\n", cell(&t.id), cell(&t.description)));
            }
            out.push('\n');
        }
    }
}

/// What sits outside the chapters: what is undecided, findings about requirements not assessed, checks that found nothing against nothing in the tables, the Secure by Design controls above the target level, what was excluded, and what the app says about itself. Part of `compliance_as`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn outside_the_tables(out: &mut Written, report: &Report) {
    if !report.undecided.is_empty() {
        out.push_str("<details>\n<summary><strong>Requirements nobody has placed</strong> — each names the question that would place it</summary>\n\n");
        out.push_str(
            "These are not exclusions. Answering the question in the second column moves each one \
             into *applies* or *does not apply*.\n\n\
             | requirement | what has to be answered |\n|---|---|\n",
        );
        for un in &report.undecided {
            out.push_str(&format!(
                "| {} | {} |\n",
                cell(&un.id),
                cell(&un.blocked_on.join(" — or — "))
            ));
        }
        out.push('\n');
    }

    out.push_str("\n</details>\n\n");

    if !report.out_of_scope.is_empty() {
        out.begin(
            Section::OutOfScope,
            "Findings about requirements this app is not being assessed against",
        );
        out.push_str(
            "Something was found, and it named a requirement that is not in the list above. That \
             is worth a look either way: either the requirement was excluded when it should not \
             have been, or the check is citing a requirement that has nothing to do with it.\n\n\
             | found by | about | where that requirement ended up |\n|---|---|---|\n",
        );
        for line in &report.out_of_scope {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                cell(&line.rule_id),
                cell(&line.requirement_id),
                cell(&line.landed_in)
            ));
        }
        out.push('\n');
    }

    if !report.satisfied_elsewhere.is_empty() {
        out.begin(
            Section::SatisfiedElsewhere,
            "Checks that ran and found nothing, against nothing in the tables above",
        );
        out.push_str(
            "These were satisfied. They appear here rather than beside a requirement because what \
             they look at is not something this app is being assessed on.\n\n\
             | check | what it covered | why it is here |\n|---|---|---|\n",
        );
        for line in &report.satisfied_elsewhere {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                cell(&line.check_id),
                cell(&line.scope),
                cell(&line.why)
            ));
        }
        out.push('\n');
    }

    if !report.checklist_above_level.is_empty() {
        out.begin(
            Section::AboveLevel,
            "Secure by Design controls above this app's target level",
        );
        out.push_str(
            "The checklist has no levels of its own. Each control takes the level of the ASVS \
             requirement that asks the same thing, or is shown at every level when none does; a few \
             keep the level `sv` derived from the checklist's severity, which is lower. These are \
             the ones that came out above this app's target.\n\n\
             | control | where its level came from | what it asks for |\n|---|---|---|\n",
        );
        for line in &report.checklist_above_level {
            out.push_str(&format!(
                "| {} | {} | {} |\n",
                cell(&line.id),
                cell(&line.basis),
                cell(&line.description)
            ));
        }
        out.push('\n');
    }

    if !report.excluded.is_empty() {
        out.push_str("<details>\n<summary><strong>Requirements that do not apply, and why</strong> — reference: why each was ruled out</summary>\n\n");
        out.push_str(
            "An exclusion resting on the manifest's word is weaker than one resting on what the \
             code actually contains. The last column says which this is.\n\n\
             | requirement | why not | rests on |\n|---|---|---|\n",
        );
        for ex in &report.excluded {
            out.push_str(&format!(
                "| {} | {} | {} ({}) |\n",
                cell(&ex.id),
                cell(&ex.reason),
                cell(ex.rests_on_words()),
                cell(&ex.condition)
            ));
        }
        out.push('\n');
    }

    out.push_str("\n</details>\n\n");

    if !report.claims.is_empty() {
        out.begin(Section::Claims, "What the app says about itself");
        out.push_str(
            "| about | stackvet.toml | who said it | the code | what that means |\n|---|---|---|---|---|\n",
        );
        for claim in &report.claims {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                cell(&claim.name),
                if claim.defaulted() {
                    match claim.claimed {
                        Some(true) => "nothing, taken as yes",
                        Some(false) => "nothing, taken as no",
                        None => "nothing",
                    }
                } else {
                    said(claim.claimed)
                },
                claim.who_said_in(report),
                said(claim.found_in_code),
                cell(&claim.note)
            ));
        }
        out.push('\n');
    }
}

/// The chapter table, then each chapter's requirements that apply, by id, level, and status.
fn requirements_by_chapter(out: &mut String, report: &Report) {
    let chapters = crate::chapters::by_chapter(report);
    let any = |f: &dyn Fn(&crate::chapters::Chapter) -> usize| chapters.iter().any(|c| f(c) > 0);
    let app_tested = any(&|c| c.app_tested);
    let in_part = any(&|c| c.checked_in_part);
    let your_word = any(&|c| c.your_word);
    let tool_word = any(&|c| c.tool_word);
    out.push_str(
        "Each chapter of the standards, with how many of its requirements apply to this app and \
         what is known about them, and how many do not apply. What each requirement asks for is in \
         the appendix at the end.\n\n",
    );
    let mut head = String::from("| chapter | apply | a problem found | checked");
    let mut rule = String::from("|---|---:|---:|---:");
    if in_part {
        head.push_str(" | checked in part");
        rule.push_str("|---:");
    }
    if app_tested {
        head.push_str(" | the app's own tests, not a check");
        rule.push_str("|---:");
    }
    if your_word {
        head.push_str(" | your word, not a check");
        rule.push_str("|---:");
    }
    if tool_word {
        head.push_str(" | your AI tool's word");
        rule.push_str("|---:");
    }
    head.push_str(" | not verified | does not apply | not placed yet |\n");
    rule.push_str("|---:|---:|---:|\n");
    out.push_str(&head);
    out.push_str(&rule);
    for c in &chapters {
        let mut row = format!(
            "| {} | **{}** | {} | {}",
            cell(&c.title()),
            c.applies(),
            c.needs_attention,
            c.checked
        );
        if in_part {
            row.push_str(&format!(" | {}", c.checked_in_part));
        }
        if app_tested {
            row.push_str(&format!(" | {}", c.app_tested));
        }
        if your_word {
            row.push_str(&format!(" | {}", c.your_word));
        }
        if tool_word {
            row.push_str(&format!(" | {}", c.tool_word));
        }
        row.push_str(&format!(
            " | {} | {} | {} |\n",
            c.not_verified, c.does_not_apply, c.not_placed
        ));
        out.push_str(&row);
    }
    out.push('\n');
    let apart = report.ai_process.lines.len();
    if apart > 0 {
        out.push_str(&format!(
            "Not in this table: the {apart} requirements about how the app is built with an AI coding \
             tool that nothing has reached, which are counted apart in \"How the app is built with \
             AI\", below. The Appendix C row counts only the ones that have evidence, do not apply, \
             or wait on a question.\n\n"
        ));
    }
    for c in chapters.iter().filter(|c| c.applies() > 0) {
        let mut heading = format!("### {} — **{} apply**", c.title(), c.applies());
        if c.does_not_apply > 0 {
            heading.push_str(&format!(", {} do not", c.does_not_apply));
        }
        out.push_str(&format!("{heading}\n\n"));
        out.push_str("| requirement | status | level | in plain words |\n|---|---|---:|---|\n");
        for line in &c.lines {
            let level = if line.level == 0 {
                "—".to_owned()
            } else {
                line.level.to_string()
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                cell(&line.id),
                cell(&format!(
                    "{}{}",
                    status_cell(line),
                    crate::could_settle_note(report, line)
                )),
                level,
                // The plain line beside the row; the standard's words are in the appendix (backlog 0372).
                cell(report.plain.get(&line.id).map_or("", String::as_str))
            ));
        }
        out.push('\n');
    }
}

/// What each requirement that applies asks for, once, in the chapters' order.
fn appendix(out: &mut Written, report: &Report) {
    let chapters = crate::chapters::by_chapter(report);
    if chapters.iter().all(|c| c.applies() == 0) {
        return;
    }
    out.begin(
        Section::Appendix,
        "Appendix: what each requirement asks for",
    );
    out.push_str(
        "The words of the standard, for every requirement that applies to this app, in the order \
         of the chapters above.\n\n\
         | requirement | what it asks for |\n|---|---|\n",
    );
    for c in &chapters {
        for line in &c.lines {
            out.push_str(&format!(
                "| {} | {} |\n",
                cell(&line.id),
                cell(&line.description)
            ));
        }
    }
    out.push('\n');
}

fn said(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "yes",
        Some(false) => "no",
        None => "nothing",
    }
}

pub fn security(report: &Report) -> String {
    security_sections(report).text()
}

/// "3 things to fix", the heading over the findings in the app itself.
fn to_fix(n: usize) -> String {
    format!("{n} thing{} to fix", if n == 1 { "" } else { "s" })
}

/// `security.md` as its sections, for the pages.
pub(crate) fn security_sections(report: &Report) -> Written {
    let mut out = Written::default();
    out.push_str(&format!(
        "# {} — what the checks found\n\n",
        inert(&report.app_name).replace(['\n', '\r'], " ")
    ));
    match &report.generated {
        Some(when) => out.push_str(&format!(
            "Produced by `sv` {} on {when}.\n\n",
            report.sv.describe()
        )),
        None => out.push_str(&format!("Produced by `sv` {}.\n\n", report.sv.describe())),
    }
    out.push_str(&crate::fetched::markdown(report));
    out.push_str(&crate::folder::markdown_line(report, "security.md"));
    if let Some(line) = crate::baseline_line(report) {
        out.push_str(&format!("{}\n\n", inert(&line)));
    }
    if let Some(line) = crate::build_loop_line(report) {
        out.push_str(&format!("{}\n\n", inert(&line)));
    }
    if let Some(line) = crate::went_same_line(report) {
        out.push_str(&format!("**{}**\n\n", inert(&line)));
    }
    // The same report as one file to read or print (ADR-116).
    out.push_str(&format!("{}\n\n", crate::pdf_line(report)));

    // The things to fix lead, then what was set aside, then what was not examined (ADR-110).
    security_findings(&mut out, report, false);
    set_aside(&mut out, report);

    if !report.gaps.is_empty() {
        // Directly after the findings and what was set aside (ADR-110): a list of findings read without
        // this reads as the whole truth about the app, and it is only the truth about the part examined.
        out.begin(Section::NotExamined, "What was not examined");
        for gap in &report.gaps {
            // App text reaches both: a file path, the decisions file's own words.
            out.push_str(&format!(
                "- **{}** — {}\n",
                inert(&gap.what),
                inert(&crate::fetched::gap_why(report, gap))
            ));
        }
        out.push('\n');
    }

    out
}

/// What was set aside in stackvet.toml, and the reviews there that do not count; nothing when there are neither.
fn set_aside(out: &mut Written, report: &Report) {
    let set_aside = crate::false_alarm_entries(report);
    if !set_aside.is_empty() || !report.reviews_not_counted.is_empty() {
        out.begin(Section::SetAside, "Set aside in stackvet.toml");
        if !set_aside.is_empty() {
            out.push_str(&format!(
                "Found by a check, and set aside as a false alarm in stackvet.toml through \
                 `sv review`. {} They are not counted below. A requirement one of them was about is not credited \
                 for it: it is shown by whatever else is known about it, never as checked.\n\n",
                crate::SEALED_WHY
            ));
            for (line, report_it) in &set_aside {
                out.push_str(&format!(
                    "- {} [Report it against the rule]({report_it})\n",
                    inert(line)
                ));
            }
            out.push_str(&format!("\n{}\n\n", crate::FALSE_ALARM_WHY));
        }
        if !report.reviews_not_counted.is_empty() {
            out.push_str(
                "These entries in `[[finding-review]]` do not count, so the findings they name \
                 still do. Each says why. One whose finding was not looked for this time, or whose \
                 rule this version of `sv` does not have, is not a sign the finding was fixed. To \
                 record one as your decision, run `sv review` in your own terminal.\n\n",
            );
            for line in &report.reviews_not_counted {
                out.push_str(&format!("- {}\n", inert(line)));
            }
            out.push('\n');
        }
    }
}

/// `security.md`'s findings: the app's own worst first, then those in test or sample code, then the test-code
/// information. Nothing found is said in words that point at what was not examined, which follows. In the PDF
/// (`in_pdf`), the low-severity findings are pointed to at its end rather than in `low-findings.md`.
fn security_findings(out: &mut Written, report: &Report, in_pdf: bool) {
    if report.findings.is_empty() {
        out.begin(Section::NothingFound, "Nothing was found");
        out.push_str(
            "No check found anything wrong. Read that together with \"What was not examined\", \
             below: it means the checks that ran found nothing, not that the app is \
             secure.\n\n",
        );
        test_information_section(out, report);
        return;
    }

    let (app, tests) = crate::app_then_tests(report);
    if app.is_empty() {
        out.begin(Section::NothingFound, "Nothing was found in the app itself");
        out.push_str(&format!(
            "What was found is in test or sample code, or is listed apart for another reason said beside it, {}. Read \
             that together with \"What was not examined\": it means the checks that ran found nothing to fix in the \
             app's own code, not that the app is secure.\n\n",
            if in_pdf {
                "below"
            } else {
                "in `security.md` and `information.md`"
            }
        ));
    } else {
        let (fix, notes) = crate::fix_then_notes(app);
        if !fix.is_empty() {
            out.begin(Section::ToFix, &to_fix(fix.len()));
            out.push_str("Worst first.\n\n");
            let (full, low) = crate::split_low(report, fix);
            for finding in full {
                finding_section(out, report, finding);
            }
            low_lines(out, &low, in_pdf);
        }
        // After the things to fix, and never counted with them (ADR-110, Later).
        if !notes.is_empty() {
            out.begin(
                Section::WorthKnowing,
                &format!(
                    "Worth knowing: {} note{}",
                    notes.len(),
                    if notes.len() == 1 { "" } else { "s" }
                ),
            );
            out.push_str(&format!("{}\n\n", crate::NOTES_SECTION));
            for finding in notes {
                finding_section(out, report, finding);
            }
        }
    }
    if !tests.is_empty() {
        out.begin(
            Section::ListedApart,
            &format!("{} {}", tests.len(), crate::apart_named(&tests)),
        );
        out.push_str(&format!("{}\n\n", crate::TEST_CODE_SECTION));
        for finding in tests {
            finding_section(out, report, finding);
        }
    }
    test_information_section(out, report);
}

/// The low-severity findings, one line per rule with its count and files (ADR-095). Every one is in full in
/// `LOW_FINDINGS_FILE`, beside this report.
fn low_lines(out: &mut String, low: &[crate::LowGroup], in_pdf: bool) {
    if low.is_empty() {
        return;
    }
    let total: usize = low.iter().map(|g| g.count).sum();
    out.push_str(&format!(
        "### {total} low-severity finding{}, by rule\n\nEach is in full, with where and how to fix it, {}.\n\n",
        if total == 1 { "" } else { "s" },
        if in_pdf {
            "under \"Every low-severity finding\", near the end".to_owned()
        } else {
            format!("in {}", code(crate::LOW_FINDINGS_FILE))
        }
    ));
    for g in low {
        out.push_str(&format!(
            "- {} — {} time{}, in {}{}\n",
            code(&g.rule),
            g.count,
            if g.count == 1 { "" } else { "s" },
            g.files
                .iter()
                .map(|f| code(f))
                .collect::<Vec<_>>()
                .join(", "),
            in_baseline_words(g)
        ));
    }
    out.push('\n');
}

/// How many of a group the baseline holds, said after its files; nothing when none or there is no baseline.
pub(crate) fn in_baseline_words(g: &crate::LowGroup) -> String {
    match g.in_baseline {
        0 => String::new(),
        n if n == g.count => " (all of them also in the baseline)".to_owned(),
        n => format!(" ({n} of them also in the baseline)"),
    }
}

/// Every low-severity finding in full, each as `security.md` would show it (ADR-095). The reports show them grouped
/// by rule and point here.
pub fn low_findings(report: &Report) -> String {
    let mut out = format!(
        "# {} — every low-severity finding\n\n",
        inert(&report.app_name).replace(['\n', '\r'], " ")
    );
    // Every form of the report names the `sv` that wrote it, as `security.md` does.
    match &report.generated {
        Some(when) => out.push_str(&format!(
            "Produced by `sv` {} on {when}.\n\n",
            report.sv.describe()
        )),
        None => out.push_str(&format!("Produced by `sv` {}.\n\n", report.sv.describe())),
    }
    out.push_str(&crate::fetched::markdown(report));
    out.push_str(&crate::folder::markdown_line(
        report,
        crate::LOW_FINDINGS_FILE,
    ));
    let low: Vec<&sv_check::Finding> = report
        .findings
        .iter()
        .filter(|f| crate::is_grouped_low(f))
        .collect();
    if low.is_empty() {
        out.push_str("There are none. The findings that were found are in `security.md`.\n");
        return out;
    }
    out.push_str(&format!(
        "{} finding{}, grouped by rule in `security.md` and the report page. Each counts as a finding.\n\n",
        low.len(),
        if low.len() == 1 { "" } else { "s" }
    ));
    for finding in low {
        finding_section(&mut out, report, finding);
    }
    out
}

/// Every test-file information finding (ADR-091), in full: not counted, listed so a person can read each
/// and, with `sv review`, record the ones that are real so they count (ADR-093). Left out when there are none.
fn test_information_section(out: &mut Written, report: &Report) {
    let info = &report.test_information;
    if info.is_empty() {
        return;
    }
    out.begin(
        Section::TestInformation,
        &format!(
            "{} thing{} in test code, information only",
            info.len(),
            if info.len() == 1 { "" } else { "s" }
        ),
    );
    out.push_str(
        "These rules fired in test code, where they \
         are usually not a problem, so they are information and not counted (ADR-091). Read each one: \
         if it is real, record it with a `counts` verdict in `[[finding-review]]`, naming its rule, file and \
         fingerprint, and confirm it with `sv review` in your own terminal; then it counts (ADR-093).\n\n",
    );
    for f in info {
        out.push_str(&format!(
            "- {} in {} line {}: {} (fingerprint {})\n",
            code(&f.rule_id),
            code(&crate::one_line(&f.location.file)),
            f.location.line,
            inert(&f.title).replace(['\n', '\r'], " "),
            code(&f.fingerprint)
        ));
    }
    out.push('\n');
}

/// Where in the app's code a question is about (backlog 0487), as file and line only: a table cell holds no lines of
/// code. report.html shows them.
fn rests_on(item: &sv_check::human::Item) -> String {
    let Some(rests_on) = &item.rests_on else {
        return String::new();
    };
    let mut places: Vec<String> = rests_on
        .places
        .iter()
        .map(|p| format!("{}, line {}", p.file, p.line))
        .collect();
    if rests_on.more > 0 {
        places.push(format!("and {} more", rests_on.more));
    }
    format!(
        " **In the code**, {}: {}. {}",
        rests_on.finds,
        places.join("; "),
        sv_check::human::POINTERS_SAY
    )
}

/// The packages of the app's a question is about (backlog 0490), and why nothing can check it where that is said.
fn in_the_packages(item: &sv_check::human::Item) -> String {
    let mut out = String::new();
    // None of them (backlog 0609): `says` is the locator's own sentence for that, and nothing was found by its name.
    if let Some(found) = item
        .in_the_packages
        .as_ref()
        .filter(|f| f.packages.is_empty())
    {
        out.push_str(&format!(
            " **In the packages**, {}: none. {}",
            found.finds, found.says
        ));
    } else if let Some(found) = &item.in_the_packages {
        out.push_str(&format!(
            " **In the packages**, {}: {}. {} {}",
            found.finds,
            found.packages.join(", "),
            found.says,
            sv_check::human::PACKAGES_SAY
        ));
    }
    if let Some(why) = &item.why_not_checked {
        out.push_str(&format!(" **Why StackVet cannot check it:** {why}"));
    }
    out
}

#[cfg(test)]
#[path = "markdown_test_information_tests.rs"]
mod test_information_tests;

#[cfg(test)]
#[path = "markdown_fix_list_path_tests.rs"]
mod fix_list_path_tests;

fn finding_section(out: &mut String, report: &Report, finding: &sv_check::Finding) {
    finding_block(out, Some(report), Some(&report.set_aside), finding);
}

/// One finding in full, for a report not `sv`'s own (backlog 0735: `cv`'s pages), in the same words as `sv`'s
/// `security.md`, without what only `sv`'s report holds. `set_aside` is what a person set aside in `[[finding-review]]`,
/// where that report reads it (`cv check`'s: backlog 0903), and `None` where a finding cannot be set aside (`cv live`'s).
pub fn finding_in_full(
    finding: &sv_check::Finding,
    set_aside: Option<&[sv_check::review::SetAside]>,
) -> String {
    let mut out = String::new();
    finding_block(&mut out, None, set_aside, finding);
    out
}

/// One finding in full. With no report (backlog 0735: `cv`'s pages), what only `sv`'s report holds is left out: the
/// next step, the baseline, the code lines, and what the running app showed; and with no `set_aside`, an accepted risk
/// and how to set the finding aside.
fn finding_block(
    out: &mut String,
    report: Option<&Report>,
    set_aside: Option<&[sv_check::review::SetAside]>,
    finding: &sv_check::Finding,
) {
    out.push_str(&format!(
        "### [{}] {}\n\n",
        finding.severity.name(),
        inert(&finding.title).replace(['\n', '\r'], " ")
    ));
    out.push_str(&format!(
        "**Where:** {} line {}\n\n",
        code(&crate::one_line(&finding.location.file)),
        finding.location.line
    ));
    if let Some(accepted) = set_aside.and_then(|s| crate::accepted_among(s, finding)) {
        out.push_str(&format!("**{}**\n\n", inert(&accepted)));
    }
    if let Some(held) = report.and_then(|r| crate::baseline_note(r, finding)) {
        out.push_str(&format!("*{}*\n\n", inert(&held)));
    }
    if let Some(by) = report.and_then(|r| crate::found_by(r, finding)) {
        out.push_str(&format!("*{}*\n\n", inert(&by)));
    }
    if let Some(uri) = finding.help_uri.as_deref() {
        // A plain address only (`kept_help_uri`): no space, bracket, or parenthesis to end the link early.
        out.push_str(&format!("[{}]({uri})\n\n", crate::RULE_PAGE));
    }
    for note in if set_aside.is_some() {
        crate::finding_notes(finding)
    } else {
        crate::finding_notes_outside_sv(finding)
    } {
        out.push_str(&format!("*{}*\n\n", inert(&note)));
    }
    if let Some(step) = report.and_then(|r| crate::next_step(r, finding)) {
        out.push_str(&format!("**Next step.** {}\n\n", inert(&step)));
    }
    out.push_str(&format!("{}\n\n", inert(&finding.description)));
    // The lines of code it is on, the finding's own marked (backlog 0378, part 2), in a fence longer than any run of
    // backticks in them, so nothing in the app's code ends it.
    if let Some(lines) = report.and_then(|r| crate::code_of(r, finding)) {
        let text: Vec<String> = lines
            .iter()
            .map(|(n, line)| {
                let mark = if *n == finding.location.line {
                    ">"
                } else {
                    " "
                };
                format!("{mark} {n:>4}  {line}")
            })
            .collect();
        let text = text.join("\n");
        let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(longest.max(2) + 1);
        out.push_str(&format!(
            "**The code.**\n\n{fence}text\n{text}\n{fence}\n\n"
        ));
    }
    // What the finding rests on, from what `sv` kept of the running app (backlog 0378). The app's own text, so inert.
    let saw = report
        .map(|r| crate::what_was_seen(r, finding))
        .unwrap_or_default();
    if let Some((last, shown)) = saw.split_last() {
        out.push_str("**What StackVet saw.**\n\n");
        for line in shown {
            out.push_str(&format!("- {}\n", code(line)));
        }
        out.push_str(&format!("\n{last}\n\n"));
    }
    out.push_str(&format!(
        "**Why it matters.** {}\n\n",
        inert(&finding.impact)
    ));
    out.push_str(&format!("**What to do.** {}\n\n", inert(&finding.fix)));
    if !finding.requirement_ids.is_empty() {
        out.push_str(&format!(
            "Evidence about: {}\n\n",
            finding.requirement_ids.join(", ")
        ));
    }
    if !finding.cwe.is_empty() {
        out.push_str(&format!("Known as: {}\n\n", finding.cwe.join(", ")));
    }
}

#[cfg(test)]
#[path = "markdown_headings_tests.rs"]
mod headings_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_text_is_inert_outside_code_and_left_as_it_is_inside() {
        assert_eq!(inert("[a](https://e)"), "\\[a\\](https://e)");
        assert_eq!(inert("![](https://t)"), "!\\[\\](https://t)");
        assert_eq!(inert("<img src=x>"), "&lt;img src=x>");
        // sv's own code spans read as code, with what is inside them untouched.
        assert_eq!(
            inert("set `[[finding-review]]` here"),
            "set `[[finding-review]]` here"
        );
        assert_eq!(inert("``a`b``"), "``a`b``");
        // A backtick with no partner is plain, and cannot open a span with a later one.
        assert_eq!(inert("a`[x](y)"), "a\\`\\[x\\](y)");
        // A value that closes the span it was put in: what follows is outside, and inert.
        assert_eq!(
            inert("`Origin: x`[y](https://e)`"),
            "`Origin: x`\\[y\\](https://e)\\`"
        );
        assert_eq!(inert("C:\\path"), "C:\\\\path");
        assert_eq!(inert("plain words"), "plain words");
        // A span never crosses a line end: a blank line or a list item ends the paragraph, and the
        // backticks on either side are plain (the review of 6 October, item 15).
        for between in ["\n\n", "\n- ", "\n# ", "\n"] {
            let text = format!("`a{between}<img src=https://t/p>`");
            assert!(
                inert(&text).contains("&lt;img"),
                "{text:?}: {}",
                inert(&text)
            );
        }
    }

    #[test]
    fn security_md_keeps_app_text_in_gaps_and_reviews_inert() {
        // The review of 6 October, item 4: both were written into security.md as they were.
        let live = "![x](https://t.example/p.png) <img src=x> [click](https://e.example)";
        let report = crate::Report {
            level_why: None,
            baseline: None,
            build_loop: None,
            seen: None,
            code_lines: Default::default(),
            sbom: None,
            timings: Vec::new(),
            app_name: "test".into(),
            target_level: 1,
            generated: None,
            sv: Default::default(),
            run_record: None,
            manifest_file: crate::default_manifest_file(),
            // Backlog 0312: the run note carries the health path stackvet.toml names.
            run_note: Some(format!("the run asked {live}")),
            run_steps: Vec::new(),
            test_output: None,
            run_status: None,
            ai_process: Default::default(),
            counts: crate::Counts::default(),
            requirements: vec![],
            excluded: vec![],
            undecided: vec![],
            claims: vec![],
            findings: vec![],
            set_aside: Vec::new(),
            lapses: Vec::new(),
            test_information: Vec::new(),
            reviews_not_counted: vec![format!("an entry: {live}")],
            out_of_scope: vec![],
            checklist_above_level: vec![],
            tests_to_write: vec![],
            only_you_can_check: Vec::new(),
            before_going_live: Vec::new(),
            on_the_internet: false,
            declared: None,
            hook_record: None,
            tool_behavior: None,
            unasked_routes: None,
            checklist_done: Default::default(),
            ai_tool: Default::default(),
            look_away: Default::default(),
            questions_for_you: Vec::new(),
            no_instructions_yet: 0,
            named_not_credited: vec![],
            not_for_tests: 0,
            threats: Vec::new(),
            threat_parts: Vec::new(),
            threat_atlas_release: None,
            satisfied_elsewhere: vec![],
            gaps: vec![crate::Gap {
                what: format!("a gap {live}"),
                why: format!("because {live}"),
                reason: crate::GapReason::NotAsked,
                requirements: Vec::new(),
                kind: None,
                paths: Vec::new(),
            }],
            examined: Vec::new(),
            could_not_run: Vec::new(),
            partly_read: Vec::new(),
            not_run_this_time: None,
            could_settle: Default::default(),
            plain: Default::default(),
            paper: Default::default(),
            fetched: None,
        };
        let md = security(&report);
        // The setup: all three reached the page.
        for reached in ["a gap", "because", "an entry:"] {
            assert!(md.contains(reached), "{reached} missing:\n{md}");
        }
        for live in ["![x](", "<img", "[click]("] {
            assert!(!md.contains(live), "{live} is live in:\n{md}");
        }
        // compliance.md's "How this report was made" carries the run note (backlog 0312).
        let md = compliance(&report);
        assert!(md.contains("the run asked"), "the note missing:\n{md}");
        for live in ["![x](", "<img", "[click]("] {
            assert!(!md.contains(live), "{live} is live in compliance.md:\n{md}");
        }
    }

    #[test]
    fn a_value_shown_as_code_cannot_close_its_span() {
        assert_eq!(code("app.py"), "`app.py`");
        assert_eq!(code("a`b.py"), "``a`b.py``");
        assert_eq!(code("a``b"), "```a``b```");
        assert_eq!(code("`x"), "`` `x ``");
        assert_eq!(code("a\nb"), "`a b`");
    }

    #[test]
    fn a_pipe_in_a_cell_does_not_break_the_table() {
        assert_eq!(cell("a | b"), "a \\| b");
    }

    #[test]
    fn a_backslash_is_escaped_before_the_pipe_and_not_after() {
        // The order is the bug. Escaping the pipe first gives `\\|`: an escaped backslash followed
        // by a live pipe, which ends the cell — the table breaks on exactly the input the escaping
        // was added for. This is the same fault that was fixed in v1's `reports/md.ts`.
        assert_eq!(cell("a\\|b"), "a\\\\\\|b");
        let rendered = cell("a\\|b");
        // Walk it the way a Markdown reader would: a pipe is a separator only when the number of
        // backslashes immediately before it is even.
        let mut backslashes = 0;
        let mut live_separators = 0;
        for ch in rendered.chars() {
            match ch {
                '\\' => backslashes += 1,
                '|' => {
                    if backslashes % 2 == 0 {
                        live_separators += 1;
                    }
                    backslashes = 0;
                }
                _ => backslashes = 0,
            }
        }
        assert_eq!(live_separators, 0, "`{rendered}` still ends the cell early");
    }

    #[test]
    fn a_newline_in_a_cell_does_not_end_the_row() {
        assert!(!cell("one\ntwo").contains('\n'));
    }
}
