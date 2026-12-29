//! The same report as one HTML file that opens in a browser by double-clicking it.
//!
//! One file, no links out, no scripts, no fonts fetched from anywhere: a report that needs the
//! internet to render is a report that stops working the day it matters, and a security report that
//! makes requests when opened is its own small joke.

use crate::{Report, Status};

/// Escapes text for HTML body and attribute contexts.
///
/// `&` first, for the same reason the Markdown escaper does backslashes first: replacing it later
/// would go back over the `&` in `&lt;` and produce `&amp;lt;`.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// The StackVet mark, the bracket mark of `docs/brand/stackvet-mark.svg`, drawn inside the page beside its
/// heading (backlog 0219 part 5, ADR-107). Inline, it fetches nothing, so the page's policy (`CSP_META`) is
/// unchanged; its colors are the page's style (`.mark-bracket`, `.mark-check`), so a dark page shows the
/// colors of `stackvet-mark-dark.svg`. Decorative: the heading's own words name the page. No `xmlns`: an SVG
/// inside an HTML page needs none, and the pages link to no web address (a fetched project's address is text).
pub const MARK: &str = "<svg class=\"mark\" viewBox=\"0 0 64 64\" \
                        width=\"28\" height=\"28\" aria-hidden=\"true\" focusable=\"false\">\
                        <path class=\"mark-bracket\" d=\"M20 10 H11 V54 H20\"/>\
                        <path class=\"mark-bracket\" d=\"M44 10 H53 V54 H44\"/>\
                        <path class=\"mark-check\" d=\"M22 33 L29 40 L43 24\"/></svg>";

pub const STYLE: &str = "\
:root { color-scheme: light dark; --edge: #d8d8d8; --dim: #666; --bad: #a11; --unknown: #8a6d00;
  --seg-checked: #127a74; --seg-part: #6fb3ac; --seg-tested: #4b4fb8; --seg-word: #d6b34a; --seg-none: #c9ced8;
  --seg-none-line: #aeb4c0; --seg-apply: #4a5262; --seg-out: #e4e7ec; --seg-ai: #a995cc; }
@media (prefers-color-scheme: dark) { :root { --edge: #333; --dim: #999; --bad: #f77; --unknown: #d9a900;
  --seg-checked: #3fb8ae; --seg-part: #2b7f78; --seg-tested: #9a9dff; --seg-word: #8a7124; --seg-none: #4a5260;
  --seg-none-line: #646c7a; --seg-apply: #b9c0cc; --seg-out: #2a2f38; --seg-ai: #6c5a8f; } }
body { font: 16px/1.6 system-ui, sans-serif; margin: 0 auto; max-width: 62rem; padding: 2rem 1rem; }
h1 { font-size: 1.7rem; margin-bottom: .2rem; }
.mark { vertical-align: -.25em; margin-right: .5rem; }
.mark path { fill: none; stroke-width: 6; stroke-linecap: round; stroke-linejoin: round; }
.mark-bracket { stroke: #14201C; stroke-linecap: butt; stroke-linejoin: miter; }
.mark-check { stroke: #C2410C; }
@media (prefers-color-scheme: dark) { .mark-bracket { stroke: #F3F4EF; } .mark-check { stroke: #FDBA74; } }
h2 { font-size: 1.25rem; margin-top: 2.4rem; border-bottom: 1px solid var(--edge); padding-bottom: .3rem; }
h3 { font-size: 1.05rem; margin-top: 1.8rem; }
p.lede { font-size: 1.05rem; }
table { border-collapse: collapse; width: 100%; margin: 1rem 0; }
th, td { border: 1px solid var(--edge); padding: .45rem .6rem; text-align: left; vertical-align: top; }
th { font-weight: 600; }
td.n { text-align: right; width: 6rem; }
.needs-attention { color: var(--bad); font-weight: 600; }
.not-verified { color: var(--unknown); }
.checked { color: var(--dim); }
.documented, .app-tested { color: var(--dim); font-style: italic; }
.attested, .stated, .by-hand { color: var(--unknown); font-style: italic; }
.note { color: var(--dim); }
.bluf { border: 1px solid var(--edge); border-left: 4px solid var(--bad); border-radius: 6px; padding: 1rem 1.2rem; margin: 1.5rem 0 2rem; }
.bluf p.headline { font-size: 1.15rem; font-weight: 600; margin-top: 0; }
.bluf ul, .bluf ol { margin: .4rem 0; padding-left: 1.3rem; }
.bluf ul.tally li { margin: .15rem 0; }
.bluf ol.next li { margin: .35rem 0; }
.bluf ol.next .note { display: block; font-size: .9em; }
.bluf h3 { font-size: 1rem; margin: 1.1rem 0 .3rem; }
.sev { font-size: .8em; text-transform: uppercase; letter-spacing: .04em; padding: .05rem .35rem; border: 1px solid currentColor; border-radius: 3px; }
.sev-critical, .sev-high { color: var(--bad); }
.sev-medium { color: var(--unknown); }
.sev-low, .sev-info { color: var(--dim); }
details > summary { cursor: pointer; color: var(--dim); }
details.bulk { margin-top: 2.4rem; border-top: 1px solid var(--edge); padding-top: .8rem; }
details.bulk > summary strong { color: inherit; }
code { font-family: ui-monospace, monospace; font-size: .9em; }
.glance { margin: .9rem 0; }
.glance p { margin: .2rem 0; }
.bar { display: flex; height: 1.4rem; border: 1px solid var(--edge); border-radius: 3px; overflow: hidden; }
.bar.thin { height: .8rem; }
.bar span { min-width: 2px; }
.key, .bluf ul.key { list-style: none; padding: 0; margin: .4rem 0 0; display: flex; flex-wrap: wrap; gap: .2rem 1.1rem; font-size: .9em; }
ul.checklist { list-style: none; padding-left: .4rem; }
.key i { display: inline-block; width: .8rem; height: .8rem; border: 1px solid var(--edge); border-radius: 2px; margin-right: .35rem; vertical-align: -.05rem; }
.seg-needs-attention { background: var(--bad); }
.seg-checked { background: var(--seg-checked); }
.seg-checked-in-part { background: var(--seg-part); }
.seg-app-tested { background: var(--seg-tested); }
.seg-documented, .seg-attested, .seg-stated, .seg-by-hand { background: var(--seg-word); }
.seg-not-verified { background: repeating-linear-gradient(135deg, var(--seg-none) 0 6px, var(--seg-none-line) 6px 8px); }
.seg-apply { background: var(--seg-apply); }
.seg-not-apply { background: var(--seg-none); }
.seg-unplaced { background: repeating-linear-gradient(135deg, var(--seg-word) 0 6px, var(--seg-out) 6px 8px); }
.seg-above { background: var(--seg-out); }
.seg-ai { background: var(--seg-ai); }
";

/// The class a status is shown with, in the tables and the requirement lists alike.
fn status_class(status: Status) -> &'static str {
    match status {
        Status::NeedsAttention => "needs-attention",
        Status::Checked => "checked",
        Status::CheckedInPart => "checked-in-part",
        Status::AppTested => "app-tested",
        Status::Documented => "documented",
        Status::Attested => "attested",
        Status::Stated => "stated",
        Status::ByHand => "by-hand",
        Status::NotVerified => "not-verified",
    }
}

/// A status as a few words beside its color, for the bar's key.
fn short_label(status: Status) -> &'static str {
    match status {
        Status::NeedsAttention => "need attention",
        Status::Checked => "checked by an automated check",
        Status::CheckedInPart => "checked in part",
        Status::AppTested => "tested only by the app's own tests",
        Status::Documented => "answered in your security notes",
        Status::ByHand => "checked by you by hand",
        Status::Attested => "rest on your answer",
        Status::Stated => "rest on your AI coding tool's answer",
        Status::NotVerified => "not verified by anything",
    }
}

/// One bar, drawn to scale: each part's share of the bar is its count's share of the total,
/// because each part grows by its count. Parts with nothing in them are left out of the bar and
/// the key alike. The key under it gives every count in words, so the picture is never the only
/// place a number is.
fn bar(class: &str, aria: &str, parts: &[(&str, usize, String)]) -> String {
    let mut s = format!(
        "<div class=\"bar{class}\" role=\"img\" aria-label=\"{}\">",
        escape(aria)
    );
    for (seg, n, label) in parts.iter().filter(|(_, n, _)| *n > 0) {
        s.push_str(&format!(
            "<span class=\"seg-{seg}\" style=\"flex-grow: {n}\" title=\"{n} {}\"></span>",
            escape(label)
        ));
    }
    s.push_str("</div>\n<ul class=\"key\">");
    for (seg, n, label) in parts.iter().filter(|(_, n, _)| *n > 0) {
        s.push_str(&format!(
            "<li><i class=\"seg-{seg}\"></i><strong>{n}</strong> {}</li>",
            escape(label)
        ));
    }
    s.push_str("</ul>\n");
    s
}

/// The report at a glance: the requirements that apply, by what stands behind each, and apart
/// from them, where every requirement `sv` knows went, the ones that do not apply among them
/// (`docs/DASHBOARD.md`; ADR-057). No score and no percentage: two bars, to scale, with every
/// count written beside them. The two are kept apart so the requirements that do not apply are
/// never drawn in among the evidence for the ones that do.
pub fn glance(report: &Report) -> String {
    glance_of(&report.counts, report.target_level)
}

/// The same bars from the counts alone, as `sv dashboard` has them from a `report.json`.
pub fn glance_of(c: &crate::Counts, target_level: u8) -> String {
    let mut s = String::from("<div class=\"glance\">\n");
    if c.applicable > 0 {
        let parts: Vec<(&str, usize, String)> = c
            .by_status()
            .iter()
            .map(|&(status, n)| (status_class(status), n, short_label(status).to_owned()))
            .collect();
        let aria = parts
            .iter()
            .filter(|(_, n, _)| *n > 0)
            .map(|(_, n, label)| format!("{n} {label}"))
            .collect::<Vec<_>>()
            .join(", ");
        s.push_str(&format!(
            "<p><strong>The {} {} that apply, by what stands behind each</strong></p>\n",
            c.applicable,
            if c.applicable == 1 {
                "requirement"
            } else {
                "requirements"
            }
        ));
        s.push_str(&bar("", &aria, &parts));
    }
    let parts: Vec<(&str, usize, String)> = vec![
        ("apply", c.applicable, "apply to this app".to_owned()),
        (
            "not-apply",
            c.not_applicable,
            "do not apply to it, from what stackvet.toml says about the app".to_owned(),
        ),
        (
            "unplaced",
            c.not_assessed,
            "could not be placed: nobody has answered the question that decides".to_owned(),
        ),
        (
            "above",
            c.out_of_level,
            format!("are above ASVS level {target_level}"),
        ),
        (
            "ai",
            c.ai_process,
            "are about how the app is built with an AI coding tool, counted apart".to_owned(),
        ),
    ];
    let total: usize = parts.iter().map(|(_, n, _)| n).sum();
    if total > 0 {
        let aria = parts
            .iter()
            .filter(|(_, n, _)| *n > 0)
            .map(|(_, n, label)| format!("{n} {label}"))
            .collect::<Vec<_>>()
            .join(", ");
        s.push_str(&format!(
            "<p><strong>All {total} requirements, and where each went</strong></p>\n"
        ));
        s.push_str(&bar(" thin", &aria, &parts));
    }
    s.push_str("</div>\n");
    s
}

/// The content security policy both pages carry, as a `meta` tag, since a file opened from disk
/// has no server to send a header: nothing may load from anywhere (the pages fetch nothing),
/// no script may run (they have none), the one style is the inline one, and the page can neither
/// be framed into another nor submit a form. A browser that honors it would refuse a script or
/// an image that somebody edited into the saved file, which is what a report somebody hands on
/// invites (the review of 8 October 2026, item 6).
pub const CSP_META: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
                            style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'\">\n";

pub fn page(report: &Report) -> String {
    let c = &report.counts;
    let mut b = String::new();
    b.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    b.push_str(CSP_META);
    b.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    b.push_str(&format!(
        "<title>{} — sv report</title>\n",
        escape(&report.app_name)
    ));
    b.push_str(&format!("<style>{STYLE}</style>\n</head>\n<body>\n"));

    b.push_str(&format!("<h1>{MARK}{}</h1>\n", escape(&report.app_name)));
    b.push_str(&format!(
        "<p class=\"note\">Produced by <code>sv</code> {}{}. ASVS level {}.</p>\n",
        escape(&report.sv.describe()),
        report
            .generated
            .as_ref()
            .map(|w| format!(" on {}", escape(w)))
            .unwrap_or_default(),
        report.target_level
    ));
    // Whose project this is, before anything else is read (backlog 0670, ADR-154).
    if let Some(lines) = crate::fetched::banner(report) {
        b.push_str("<section class=\"fetched\">\n");
        for line in lines {
            b.push_str(&format!("<p><strong>{}</strong></p>\n", escape(&line)));
        }
        b.push_str("</section>\n");
    }

    // The short version, before any of the explaining. See `crate::bluf`.
    b.push_str("<section class=\"bluf\">\n");
    b.push_str(&format!(
        "<p class=\"headline\">{}</p>\n",
        escape(&crate::bluf::headline(report))
    ));
    // The things the headline counts, named under it before anything else (backlog 0635).
    let (worst, rest) = crate::bluf::worst_findings(report);
    if !worst.is_empty() {
        b.push_str(&format!(
            "<p class=\"note\">{}</p>\n",
            crate::bluf::WORST_LEAD
        ));
        b.push_str("<ul class=\"worst\">\n");
        for f in worst {
            b.push_str(&format!(
                "<li><strong>{}</strong> <span class=\"sev sev-{}\">{}</span> \
                 <code>{}</code></li>\n",
                escape(&f.title),
                escape(f.severity.name()),
                escape(f.severity.name()),
                escape(&f.rule_id)
            ));
        }
        if rest > 0 {
            b.push_str(&format!(
                "<li class=\"note\">{}</li>\n",
                escape(&crate::bluf::more_line(rest, "in security.md"))
            ));
        }
        b.push_str("</ul>\n");
    }
    if let Some(line) = crate::baseline_line(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&line)));
    }
    // The build record in short: what a person needs first, and the rest folded away (backlog 0635).
    if let Some((lead, details)) = crate::build_loop_lines(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&lead)));
        if !details.is_empty() {
            b.push_str(&format!(
                "<details class=\"note\"><summary>How this record is kept, and what else it says</summary>\
                 <p>{}</p></details>\n",
                escape(&details)
            ));
        }
    }
    if let Some(line) = crate::went_same_line(report) {
        b.push_str(&format!(
            "<p class=\"note\"><strong>{}</strong></p>\n",
            escape(&line)
        ));
    }
    if let Some(line) = crate::slowest_line(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&line)));
    }
    // The bill of materials beside the report, linked (backlog 0382).
    let linked = escape(&crate::sbom_line(report)).replace(
        crate::SBOM_FILE,
        &format!("<a href=\"{0}\">{0}</a>", crate::SBOM_FILE),
    );
    b.push_str(&format!("<p class=\"note\">{linked}</p>\n"));
    // What the SARIF file beside it is, and what it holds (backlog 0408).
    let sarif = escape(&crate::sarif_line(report)).replacen(
        crate::SARIF_FILE,
        &format!("<a href=\"{0}\">{0}</a>", crate::SARIF_FILE),
        1,
    );
    b.push_str(&format!("<p class=\"note\">{sarif}</p>\n"));
    // The same report as one file to read or print (ADR-116).
    let pdf = escape(&crate::pdf_line(report)).replacen(
        crate::pdf::FILE,
        &format!("<a href=\"{0}\">{0}</a>", crate::pdf::FILE),
        1,
    );
    b.push_str(&format!("<p class=\"note\">{pdf}</p>\n"));
    if let Some(line) = crate::advisories_line(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&line)));
    }
    b.push_str(&glance(report));
    // The bars' legend carries every count of what applies, with its words, so the same counts are not listed again
    // under them (backlog 0635); with nothing that applies there is no bar, and the list says so.
    if report.counts.applicable == 0 {
        b.push_str("<p>Of the requirements that apply to this app:</p>\n<ul class=\"tally\">\n");
        for (label, n) in crate::bluf::counted(report) {
            b.push_str(&format!(
                "<li><strong>{n}</strong> — {}</li>\n",
                escape(&label)
            ));
        }
        b.push_str("</ul>\n");
    }
    b.push_str(&format!(
        "<p class=\"note\">{}</p>\n",
        escape(&crate::bluf::held_to(report))
    ));
    if let Some(line) = crate::bluf::not_run_line(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&line)));
    }
    let steps = crate::bluf::next_steps(report);
    if !steps.is_empty() {
        b.push_str("<h3>What to do next</h3>\n<ol class=\"next\">\n");
        for step in &steps {
            b.push_str(&format!(
                "<li>{} <span class=\"note\">{}</span></li>\n",
                escape(&step.what),
                escape(&step.where_to_look)
            ));
        }
        b.push_str("</ol>\n");
    }
    if let Some(line) = crate::lapses::one_line(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&line)));
    }
    b.push_str("</section>\n");

    // The report in short pages (backlog 0590): this page leads to each, and says in a line what each is for.
    b.push_str("<nav class=\"pages\" aria-label=\"The pages of this report\">\n<p><strong>The report in short pages</strong>, each in this folder:</p>\n<ul>\n");
    for page in crate::pages::PAGES
        .iter()
        .map(|p| (p.file, p.purpose))
        .chain(std::iter::once((
            crate::checklist::FILE,
            "What to do or confirm before the app is on the internet, in order",
        )))
        .chain(std::iter::once((
            "compliance.md",
            "The long reference: every requirement and what is known of each",
        )))
    {
        b.push_str(&format!(
            "<li><a href=\"{0}\">{0}</a>: {1}.</li>\n",
            escape(page.0),
            escape(page.1)
        ));
    }
    b.push_str("</ul>\n</nav>\n");

    // The order of the sections below the short version (ADR-110): the things to fix first, worst first, then
    // what was set aside, then how this report was made, then what was not examined, directly after.
    let (app, tests) = crate::app_then_tests(report);
    let (fix, notes) = crate::fix_then_notes(app);
    if !fix.is_empty() {
        b.push_str(&format!(
            "<h2>{} thing{} to fix</h2>\n",
            fix.len(),
            if fix.len() == 1 { "" } else { "s" }
        ));
        let (full, low) = crate::split_low(report, fix);
        for f in full {
            finding_section(&mut b, report, f);
        }
        low_lines(&mut b, &low);
    }
    // After the things to fix, and never counted with them (ADR-110, Later).
    if !notes.is_empty() {
        b.push_str(&format!(
            "<h2>Worth knowing: {} note{}</h2>\n<p>{}</p>\n",
            notes.len(),
            if notes.len() == 1 { "" } else { "s" },
            escape(crate::NOTES_SECTION)
        ));
        for f in notes {
            finding_section(&mut b, report, f);
        }
    }
    if !tests.is_empty() {
        b.push_str(&format!(
            "<h2>{} {}</h2>\n<p>{}</p>\n",
            tests.len(),
            crate::apart_named(&tests),
            escape(crate::TEST_CODE_SECTION)
        ));
        for f in tests {
            finding_section(&mut b, report, f);
        }
    }

    let set_aside = crate::false_alarm_entries(report);
    if !set_aside.is_empty() || !report.reviews_not_counted.is_empty() {
        b.push_str("<h2>Set aside in stackvet.toml</h2>\n");
        if !set_aside.is_empty() {
            b.push_str(&format!(
                "<p>Found by a check, and set aside as a false alarm in stackvet.toml through \
                 <code>sv review</code>. {} They are not counted below, and a requirement one of them was about is never \
                 shown as checked because of it.</p>\n<ul>\n",
                escape(crate::SEALED_WHY)
            ));
            for (line, report_it) in &set_aside {
                b.push_str(&format!(
                    "<li>{} <a href=\"{}\">Report it against the rule</a></li>\n",
                    escape(line),
                    escape(report_it)
                ));
            }
            b.push_str(&format!(
                "</ul>\n<p>{}</p>\n",
                escape(crate::FALSE_ALARM_WHY)
            ));
        }
        if !report.reviews_not_counted.is_empty() {
            b.push_str(
                "<p>These entries in <code>[[finding-review]]</code> do not count, so the findings \
                 they name still do. Each says why. One whose finding was not looked for this time, \
                 or whose rule this version of <code>sv</code> does not have, is not a sign the \
                 finding was fixed. To record one as your decision, run <code>sv review</code> in \
                 your own terminal.</p>\n<ul>\n",
            );
            for line in &report.reviews_not_counted {
                b.push_str(&format!("<li>{}</li>\n", escape(line)));
            }
            b.push_str("</ul>\n");
        }
    }

    b.push_str(&crate::lapses::html(report));

    b.push_str("<h2>How this report was made</h2>\n");
    if let Some(note) = &report.run_note {
        b.push_str(&format!("<p>{}</p>\n", escape(note)));
    }
    if !report.run_steps.is_empty() {
        b.push_str(&format!(
            "<details>\n<summary>The {} things it did while the app ran</summary>\n<ol>\n",
            report.run_steps.len()
        ));
        for step in &report.run_steps {
            b.push_str(&format!("<li>{}</li>\n", escape(step)));
        }
        b.push_str("</ol>\n</details>\n");
    }
    if let Some(t) = &report.test_output {
        b.push_str(&format!(
            "<p>{}</p>\n",
            escape(&crate::test_output_intro(t))
        ));
        if !t.text.is_empty() {
            b.push_str(&format!("<pre>{}</pre>\n", escape(&t.text)));
        }
    }
    b.push_str(&format!(
        "<p class=\"lede\">{}</p>\n",
        crate::lede(c, "<strong>", "</strong>")
    ));
    if c.ai_process > 0 {
        b.push_str(&format!(
            "<p>A further {} about how the app is built with an AI coding tool, from OWASP AISVS \
             Appendix C, are counted apart: see <em>How the app is built with AI</em>, below.</p>\n",
            c.ai_process
        ));
    }
    b.push_str(
        "<p>Nothing in this report says a requirement passed, because nothing here can establish \
         that. <em>Checked</em> means an automated check looked at it and found nothing wrong, \
         which is worth having and is not the same as the requirement being met. One marked as \
         answered in the security notes, checked by hand, or answered yes rests on your word or \
         your AI coding tool's, which is shown as exactly that and never as checked. Everything \
         else that applies is <em>not verified</em>: nothing has produced evidence either \
         way.</p>\n",
    );
    if c.not_assessed > 0 {
        b.push_str(&format!(
            "<p>A further <strong>{} requirements could not be placed at all</strong>, because \
             nobody has answered the question that decides whether they apply. They are neither \
             exclusions nor passes.</p>\n",
            c.not_assessed
        ));
    }

    b.push_str("<table>\n<tr><th>&nbsp;</th><th class=\"n\">count</th></tr>\n");
    // Every status, so the rows add up to what applies: see `Counts::by_status`.
    for (status, n) in c.by_status() {
        b.push_str(&format!(
            "<tr><td class=\"{}\">{}</td><td class=\"n\">{n}</td></tr>\n",
            status_class(status),
            escape(status.applies_row())
        ));
    }
    for (label, n, class) in [
        ("Does not apply", c.not_applicable, ""),
        (
            "Not assessed — nobody has answered",
            c.not_assessed,
            "not-verified",
        ),
    ] {
        b.push_str(&format!(
            "<tr><td class=\"{class}\">{label}</td><td class=\"n\">{n}</td></tr>\n"
        ));
    }
    b.push_str(&format!(
        "<tr><td>Above this app's target level (ASVS level {})</td><td class=\"n\">{}</td></tr>\n</table>\n",
        report.target_level, c.out_of_level
    ));
    if let Some(line) = crate::resting_on_a_no(&report.excluded, &report.claims) {
        b.push_str(&format!("<p>{}</p>\n", escape(&line)));
    }

    if !report.gaps.is_empty() {
        b.push_str("<h2>What was not examined</h2>\n");
        b.push_str("<p>Each of these is a limit on what the rest of this report can mean.</p>\n");
        b.push_str("<table>\n<tr><th>not examined</th><th>why</th></tr>\n");
        for gap in &report.gaps {
            b.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>\n",
                escape(&gap.what),
                escape(&crate::fetched::gap_why(report, gap))
            ));
        }
        b.push_str("</table>\n");
    }

    // Split by level, level 1 first. See `crate::groups`.
    // What each outside tool did, after what was not examined (backlog 0379).
    let tools = crate::outside_tools(report);
    if !tools.is_empty() {
        b.push_str("<h2>Outside tools</h2>\n");
        if crate::no_outside_tool_ran(&tools) {
            b.push_str(&format!(
                "<p>None ran this time: {}. They run with every <code>sv report</code> at a terminal unless <code>--no-tools</code> \
                 is given; the MCP server and the GitHub Action run them only when you set them up to.</p>\n",
                escape(&tools.iter().map(|r| r.name.as_str()).collect::<Vec<_>>().join(", "))
            ));
        } else {
            b.push_str(&format!(
                "<p>{}</p>\n<table>\n<tr><th>tool</th><th>what happened</th><th>version</th><th class=\"n\">found</th>\
                 <th class=\"n\">agreed with another check</th><th class=\"n\">took</th></tr>\n",
                escape(crate::OUTSIDE_TOOLS_SECTION)
            ));
            for r in &tools {
                b.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td><td class=\"n\">{}</td></tr>\n",
                    escape(&r.name),
                    escape(&r.what),
                    escape(r.version.as_deref().unwrap_or("")),
                    r.found,
                    r.agreed,
                    escape(r.took.as_deref().unwrap_or(""))
                ));
            }
            b.push_str("</table>\n");
        }
    }

    // The routes in the code no request reached (backlog 0887; ADR-173).
    if let Some(unasked) = &report.unasked_routes {
        b.push_str(&crate::unasked_routes::html(unasked));
    }

    // The comments that tell a scanner to look away (backlog 0400), after the tools they speak to.
    let look_away = &report.look_away;
    if !look_away.comments.is_empty() {
        b.push_str("<h2>Comments that tell a scanner to look away</h2>\n");
        b.push_str(&format!(
            "<p>{}</p>\n<table>\n<tr><th>file</th><th class=\"n\">line</th><th>scanner</th><th>what it says</th></tr>\n",
            escape(crate::LOOK_AWAY_SECTION)
        ));
        for c in &look_away.comments {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td class=\"n\">{}</td><td>{}</td><td><code>{}</code></td></tr>\n",
                escape(&c.file),
                c.line,
                escape(c.scanner),
                escape(&c.says)
            ));
        }
        b.push_str("</table>\n");
        if !look_away.not_read.is_empty() {
            b.push_str(&format!(
                "<p>Not read for them: {}.</p>\n",
                escape(&look_away.not_read.join("; "))
            ));
        }
    }

    b.push_str("<h2>Requirements that apply</h2>\n");
    if let Some(note) = crate::plain_note(report) {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&note)));
    }
    requirement_groups(report, &mut b);

    ai_process(report, &mut b);

    threats(report, &mut b);

    only_you(report, &mut b);

    // The same, with everything else to do before going live, in the order of a deployment (backlog 0589).
    b.push_str(&crate::checklist::html(report));

    // What the hook record showed, read only with the person's consent for this run (backlog 0566, ADR-122).
    if let Some(seen) = &report.hook_record {
        b.push_str(&format!("<h2>{}</h2>\n", escape(crate::hook::HEADING)));
        let (lines, command) = crate::hook::sentences(seen, &report.requirements);
        for line in lines {
            let line = crate::checklist::text(&line).replace(
                crate::hook::COMMAND,
                &format!("<code>{}</code>", escape(command.unwrap_or(""))),
            );
            b.push_str(&format!("<p>{line}</p>\n"));
        }
    }

    // What the AI coding tool did that is worth a look (backlog 0630, ADR-131): decides nothing.
    if let Some(t) = &report.tool_behavior {
        b.push_str(&format!(
            "<h2>{}</h2>\n",
            escape(crate::tool_behavior::HEADING)
        ));
        for line in crate::tool_behavior::sentences(t) {
            b.push_str(&format!("<p>{}</p>\n", escape(&line)));
        }
        if !t.seen.is_empty() {
            b.push_str("<table><thead><tr><th>Kind</th><th>What was seen</th><th>Where</th></tr></thead><tbody>\n");
            for s in &t.seen {
                b.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                    escape(s.kind.label()),
                    escape(&s.what),
                    escape(&s.place)
                ));
            }
            b.push_str("</tbody></table>\n");
        }
    }

    // The AI coding tool's own files (ADR-049): apart from the app's grade, and graded by nothing.
    if !report.ai_tool.notes.is_empty() || !report.ai_tool.not_read.is_empty() {
        b.push_str("<h2>What your AI coding tool's files let it do</h2>\n");
        b.push_str(&format!("<p>{}</p>\n", escape("These files in the project folder belong to the AI coding tool you build with, not to the app, so nothing here counts toward the app's grade or any requirement. Each line is something a file lets the tool do on the computer that opens this folder: run a command, send its work or its key somewhere, act without asking, or start a server. You may have set it up on purpose. If you did not, or do not know where it came from, look before you trust the folder. Claude Code asks before it uses a folder's own settings for the first time. The risk column names the OWASP Agentic Skills Top 10 risk it speaks to; that list is not one this report is graded against.")));
        if !report.ai_tool.notes.is_empty() {
            b.push_str(
                "<table>\n<tr><th>file</th><th>tool</th><th>what it lets the tool do</th><th>risk</th></tr>\n",
            );
            for note in &report.ai_tool.notes {
                b.push_str(&format!(
                    "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                    escape(&note.file),
                    escape(&note.tool),
                    escape(&note.what),
                    escape(note.risk)
                ));
            }
            b.push_str("</table>\n");
        }
        if !report.ai_tool.not_read.is_empty() {
            b.push_str(&format!(
                "<p>Not read: {}.</p>\n",
                escape(&report.ai_tool.not_read.join("; "))
            ));
        }
    }

    tests_to_write(report, &mut b);

    outside_the_tables(report, &mut b);

    // What each file in the folder is for, so the two Markdown reports are not taken for the same (backlog 0413).
    b.push_str("<h2>The files in this folder</h2>\n");
    b.push_str("<table>\n<tr><th>file</th><th>what it holds</th><th>who it is for</th></tr>\n");
    for file in &crate::folder::FILES {
        b.push_str(&format!(
            "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
            escape(file.name),
            escape(file.holds),
            escape(crate::folder::for_whom(report, file))
        ));
    }
    b.push_str("</table>\n");

    b.push_str("</body>\n</html>\n");
    b
}

/// The requirements, a table per level, level 1 first (`crate::groups`). Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn requirement_groups(report: &Report, b: &mut String) {
    for group in crate::groups::by_level(&report.requirements) {
        b.push_str(&format!(
            "<h3>{} <span class=\"note\">— {} of them</span></h3>\n",
            escape(&group.heading),
            group.lines.len()
        ));
        b.push_str(
            "<table>\n<tr><th>requirement</th><th>status</th><th>what it asks for</th></tr>\n",
        );
        for line in group.lines {
            let class = status_class(line.status);
            let detail = match line.status {
                Status::NeedsAttention => format!(" ({})", line.findings.join(", ")),
                Status::Checked | Status::CheckedInPart => format!(
                    " ({})",
                    line.checked_by
                        .iter()
                        .map(|c| format!("{} ({})", c.scope, c.check_id))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Status::AppTested => format!(
                    " \u{2014} written by your AI coding tool, not a check of sv's: {}",
                    line.tested_by
                        .iter()
                        .map(|c| c.scope.clone())
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Status::ByHand => format!(
                    " \u{2014} {}: {}",
                    line.whose_word(),
                    line.by_hand
                        .iter()
                        .map(|c| c.scope.clone())
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Status::Attested | Status::Stated => format!(
                    " \u{2014} {}, not a check: {}",
                    line.whose_word(),
                    line.attested_by
                        .iter()
                        .map(|c| c.scope.clone())
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Status::Documented => format!(
                    " \u{2014} {} {}",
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
                    " \u{2014} a person has to answer it; supporting: {}",
                    line.supported_by
                        .iter()
                        .map(|c| format!("{} ({})", c.scope, c.check_id))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
                Status::NotVerified => crate::could_settle_note(report, line),
            };
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td class=\"{class}\">{}{}</td><td>{}</td></tr>\n",
                escape(&line.id),
                escape(line.shown_label()),
                // Information-only findings sit beside the status, never in place of it.
                escape(&format!(
                    "{detail}{}{}",
                    line.counting_note(),
                    line.information_note()
                )),
                // The plain line first, and the framework's own words beside it: those are what the requirement
                // means (backlog 0372).
                match report.plain.get(&line.id) {
                    Some(plain) => format!(
                        "{}<br><span class=\"note\">In its own words: {}</span>",
                        escape(plain),
                        escape(&line.description)
                    ),
                    None => escape(&line.description),
                }
            ));
        }
        b.push_str("</table>\n");
    }
}

/// How the app is built with AI, when the report has lines on it. Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn ai_process(report: &Report, b: &mut String) {
    if !report.ai_process.lines.is_empty() {
        let p = &report.ai_process;
        b.push_str("<h2>How the app is built with AI (OWASP AISVS Appendix C)</h2>\n");
        b.push_str(&format!("<p>{}</p>\n", escape(&p.summary())));
        b.push_str(&format!(
            "<details>\n<summary>The {} requirements</summary>\n<table>\n\
             <tr><th>requirement</th><th>what happens to it</th><th>what it asks for</th></tr>\n",
            p.lines.len()
        ));
        for line in &p.lines {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
                escape(&line.id),
                escape(crate::AiProcess::route_text(report, line.route)),
                escape(&line.description)
            ));
        }
        b.push_str("</table>\n</details>\n");
    }
}

/// The threats the app's own threat model names, when it has one. Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn threats(report: &Report, b: &mut String) {
    if !report.threats.is_empty() {
        b.push_str("<h2>Threats</h2>\n");
        b.push_str(&format!("<p>{}</p>\n", escape(crate::threats::INTRO)));
        b.push_str("<p><strong>Parts of the app:</strong></p>\n<ul>\n");
        for p in &report.threat_parts {
            let known = match p.present {
                Some(true) => String::new(),
                _ => format!(
                    " <span class=\"note\">(not known: stackvet.toml does not answer {})</span>",
                    escape(&p.unanswered.join(", "))
                ),
            };
            b.push_str(&format!(
                "<li><strong>{}</strong>: {}{known}</li>\n",
                escape(&p.name),
                escape(&p.description)
            ));
        }
        b.push_str("</ul>\n");
        b.push_str(&format!(
            "<p>{}</p>\n",
            escape(&crate::threats::count_line(&report.threats))
        ));
        b.push_str("<table>\n<tr><th>threat</th><th>status</th><th>part of the app</th><th>what could happen</th><th>the requirements that answer it</th></tr>\n");
        for line in &report.threats {
            let class = match line.status {
                crate::threats::ThreatStatus::Found => "needs-attention",
                crate::threats::ThreatStatus::CheckedInPart => "checked",
                _ => "not-verified",
            };
            b.push_str(&format!(
                "<tr><td><code>{}</code> {}</td><td class=\"{class}\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
                escape(&line.id),
                escape(crate::threats::stride_words(&line.stride)),
                escape(&line.shown()),
                escape(&line.element_name),
                escape(&line.description),
                escape(&crate::threats::evidence_words(line))
            ));
        }
        b.push_str("</table>\n");
        if let Some(release) = &report.threat_atlas_release {
            let mapped: Vec<_> = report
                .threats
                .iter()
                .filter(|l| !l.atlas.is_empty())
                .collect();
            if !mapped.is_empty() {
                b.push_str("<h3>For a security reviewer: these threats in MITRE ATLAS</h3>\n");
                b.push_str(&format!(
                    "<p>{}</p>\n",
                    escape(&crate::threats::atlas_intro(release))
                ));
                b.push_str("<table>\n<tr><th>threat</th><th>MITRE ATLAS technique</th><th>what the two share</th></tr>\n");
                for line in mapped {
                    for r in &line.atlas {
                        b.push_str(&format!(
                            "<tr><td><code>{}</code></td><td><code>{}</code> {}</td><td>{}</td></tr>\n",
                            escape(&line.id),
                            escape(&r.id),
                            escape(&r.name),
                            escape(&r.because)
                        ));
                    }
                }
                b.push_str("</table>\n");
            }
        }
    }
}

/// What only the owner can check, high up, and what only the live site can answer. Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn only_you(report: &Report, b: &mut String) {
    // High up, above the tests: nothing will ever settle these on its own.
    if !report.only_you_can_check.is_empty() {
        b.push_str("<h2>What only you can check</h2>\n");
        b.push_str(&format!(
            "<p>{}</p>\n",
            escape(&format!(
                "{} of the requirements that apply cannot be settled by any tool: they ask what your rules are, how the app is built, or what is true of it in production. Each one below says what doing something about it involves. None of them is counted as met — doing the thing is what would change that, not reading it here.",
                report.only_you_can_check.len()
            ))
        ));
        if report.no_instructions_yet > 0 {
            b.push_str(&format!(
                "<p class=\"note\">{}</p>\n",
                escape(&format!(
                    "A further {} are the Secure by Design and AISVS design-review controls, which are not listed one by one: those standards are checklists already, and repeating them here would be another wall of text.",
                    report.no_instructions_yet
                ))
            ));
        }
        b.push_str("<table>\n<tr><th>requirement</th><th>what to do</th><th>how</th></tr>\n");
        for item in &report.only_you_can_check {
            b.push_str(&format!(
                "<tr><td><code>{}</code> {}</td><td>{}</td><td>{}</td></tr>\n",
                escape(&item.id),
                escape(&item.title),
                escape(crate::fetched::route_said(report, item.route)),
                {
                    // The plain question first, then the standard's words beside it (backlog 0427).
                    let asked = match &item.plain {
                        Some(plain) => format!(
                            "{}<br><span class=\"note\">{} {}</span>",
                            escape(plain),
                            escape(sv_check::human::STANDARDS_WORDS),
                            escape(&item.how)
                        ),
                        None => escape(&item.how),
                    };
                    match &item.where_to_look {
                        Some(w) => format!(
                            "{asked}<br><span class=\"note\"><strong>Where to look:</strong> {}</span>",
                            escape(w)
                        ),
                        None => asked,
                    }
                } + &rests_on(item)
                    + &in_the_packages(item)
                    + &routes(item)
                    + &outbound(item)
                    + &pathways(item)
                    + &personal_fields(item)
                    + &crypto(item)
                    + &measured(item)
            ));
        }
        b.push_str("</table>\n");
    }

    // What only the live site can answer, for an app that will be on the internet (`crate::live`).
    if !report.before_going_live.is_empty() {
        b.push_str("<h2>Before going live</h2>\n");
        b.push_str(&format!("<p>{}</p>\n", escape("These can be answered only by the app's own live site, so nothing in this report has checked them, and none is counted as met. Once the app is on the internet at its own address, run sv probe against it: it makes a handful of read-only requests to that address and nothing else, sends no cookies or credentials, and cannot change anything. It prints its answers where it runs; they are not added to this report.")));
        b.push_str("<table>\n<tr><th>requirement</th><th>what it asks</th><th>how</th></tr>\n");
        for item in &report.before_going_live {
            let how = match (&item.command, &item.by_hand) {
                (Some(command), _) => format!("<code>{}</code> asks this.", escape(command)),
                (None, Some(by_hand)) => escape(by_hand),
                (None, None) => String::new(),
            };
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
                escape(&item.id),
                escape(&item.what),
                how
            ));
        }
        b.push_str("</table>\n");
    }
}

/// The tests to write, level 1 only, with how many deeper ones `sv mcp` and report.json hold. Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn tests_to_write(report: &Report, b: &mut String) {
    // Level 1 only; see the note in the Markdown renderer. `sv mcp` gives the AI coding tool the
    // whole list, and report.json carries it.
    let level_one: Vec<&crate::TestToWrite> = report
        .tests_to_write
        .iter()
        .filter(|t| t.level == 1)
        .collect();
    let deeper = report.tests_to_write.len() - level_one.len();
    if !level_one.is_empty() || !report.named_not_credited.is_empty() {
        b.push_str("<h2>Tests worth writing first</h2>\n");
        b.push_str(&format!("<p>{}</p>\n", escape("Nothing produced evidence about these, and no test in the app names them. A test that names a requirement's id and passes is the one way to give evidence about any requirement, including the ones no check here can reach. These are the level 1 ones. Name only what a test really checks: nothing here can tell whether it does.")));
        if deeper > 0 {
            b.push_str(&format!(
                "<p class=\"note\">{}</p>\n",
                escape(&format!("{deeper} more are at level 2 and above. They are not listed here, because a list that long is not something a person works through; `sv mcp` gives the whole list to your AI coding tool, and report.json carries it under tests_to_write."))
            ));
        }
        if report.not_for_tests > 0 {
            b.push_str(&format!(
                "<p class=\"note\">{}</p>\n",
                escape(&format!("{} more have no evidence and are not listed at all, because an application's own tests cannot show them: they ask for documentation, a deployment setting, a development process, or a design decision, and a person answers them.", report.not_for_tests))
            ));
        }
        if !report.named_not_credited.is_empty() {
            b.push_str(&format!(
                "<p class=\"note\">{}</p>\n",
                escape(&format!(
                    "Named in a test and still without evidence, because the tests were not run here or did not pass: {}.",
                    report.named_not_credited.join(", ")
                ))
            ));
        }
        if !level_one.is_empty() {
            b.push_str("<table>\n<tr><th>requirement</th><th>what it asks for</th></tr>\n");
            for t in &level_one {
                b.push_str(&format!(
                    "<tr><td><code>{}</code></td><td>{}</td></tr>\n",
                    escape(&t.id),
                    escape(&t.description)
                ));
            }
            b.push_str("</table>\n");
        }
    }

    if !report.undecided.is_empty() {
        b.push_str("<details class=\"bulk\">\n<summary><strong>Requirements nobody has placed</strong> — each names the question that would place it</summary>\n");
        b.push_str(
            "<p>These are not exclusions. Answering the question moves each one into \
             <em>applies</em> or <em>does not apply</em>.</p>\n",
        );
        b.push_str("<table>\n<tr><th>requirement</th><th>what has to be answered</th></tr>\n");
        for un in &report.undecided {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td></tr>\n",
                escape(&un.id),
                escape(&un.blocked_on.join(" — or — "))
            ));
        }
        b.push_str("</table>\n");
        // Closed here, where it was opened: closed after the next section, the collapsed list held
        // that section too, and a report with nothing undecided had a `</details>` and no
        // `<details>` (the deep review's improvement 6).
        b.push_str("</details>\n");
    }
}

/// What sits outside the tables: checks that found nothing against nothing in them, findings about requirements not assessed, and the Secure by Design controls above the target level. Part of `page`, moved out of it on 21 October 2026 (backlog 0324), word for word.
fn outside_the_tables(report: &Report, b: &mut String) {
    if !report.satisfied_elsewhere.is_empty() {
        b.push_str(
            "<h2>Checks that ran and found nothing, against nothing in the tables above</h2>\n",
        );
        b.push_str(
            "<p>These were satisfied. They appear here rather than beside a requirement because \
             what they look at is not something this app is being assessed on.</p>\n",
        );
        b.push_str(
            "<table>\n<tr><th>check</th><th>what it covered</th><th>why it is here</th></tr>\n",
        );
        for line in &report.satisfied_elsewhere {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
                escape(&line.check_id),
                escape(&line.scope),
                escape(&line.why)
            ));
        }
        b.push_str("</table>\n");
    }

    if !report.out_of_scope.is_empty() {
        b.push_str("<h2>Findings about requirements this app is not being assessed against</h2>\n");
        b.push_str(
            "<p>Something was found and named a requirement that is not in the list above. Either \
             that requirement was excluded when it should not have been, or the check is citing a \
             requirement that has nothing to do with it.</p>\n",
        );
        b.push_str("<table>\n<tr><th>found by</th><th>about</th><th>where it ended up</th></tr>\n");
        for line in &report.out_of_scope {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>\n",
                escape(&line.rule_id),
                escape(&line.requirement_id),
                escape(&line.landed_in)
            ));
        }
        b.push_str("</table>\n");
    }

    if !report.checklist_above_level.is_empty() {
        b.push_str("<h2>Secure by Design controls above this app's target level</h2>\n");
        b.push_str(
            "<p>The checklist has no levels of its own. Each control takes the level of the ASVS \
             requirement that asks the same thing, or is shown at every level when none does; a few \
             keep the level <code>sv</code> derived from the checklist's severity, which is lower.</p>\n\
             <table>\n<tr><th>control</th><th>where its level came from</th><th>what it asks for</th></tr>\n",
        );
        for line in &report.checklist_above_level {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td></tr>\n",
                escape(&line.id),
                escape(&line.basis),
                escape(&line.description)
            ));
        }
        b.push_str("</table>\n");
    }

    if !report.excluded.is_empty() {
        b.push_str("<details class=\"bulk\">\n<summary><strong>Requirements that do not apply, and why</strong> — reference: why each was ruled out</summary>\n");
        b.push_str(
            "<p>An exclusion resting on the manifest's word is weaker than one resting on what the \
             code contains.</p>\n",
        );
        b.push_str("<table>\n<tr><th>requirement</th><th>why not</th><th>rests on</th></tr>\n");
        for ex in &report.excluded {
            b.push_str(&format!(
                "<tr><td><code>{}</code></td><td>{}</td><td>{} ({})</td></tr>\n",
                escape(&ex.id),
                escape(&ex.reason),
                escape(ex.rests_on_words()),
                escape(&ex.condition)
            ));
        }
        b.push_str("</table>\n");
        b.push_str("</details>\n");
    }
}

fn finding_section(b: &mut String, report: &Report, f: &sv_check::Finding) {
    finding_block(b, Some(report), Some(&report.set_aside), f);
}

/// One finding in full, for a report not `sv`'s own (backlog 0735: `cv`'s pages), as `markdown::finding_in_full`.
pub fn finding_in_full(
    f: &sv_check::Finding,
    set_aside: Option<&[sv_check::review::SetAside]>,
) -> String {
    let mut b = String::new();
    finding_block(&mut b, None, set_aside, f);
    b
}

/// One finding in full, as `markdown::finding_block` says.
fn finding_block(
    b: &mut String,
    report: Option<&Report>,
    set_aside: Option<&[sv_check::review::SetAside]>,
    f: &sv_check::Finding,
) {
    b.push_str(&format!(
        "<h3 class=\"needs-attention\">[{}] {}</h3>\n",
        escape(f.severity.name()),
        escape(&f.title)
    ));
    b.push_str(&format!(
        "<p class=\"note\"><code>{}</code> line {}</p>\n",
        escape(&crate::one_line(&f.location.file)),
        f.location.line
    ));
    if let Some(accepted) = set_aside.and_then(|s| crate::accepted_among(s, f)) {
        b.push_str(&format!("<p><strong>{}</strong></p>\n", escape(&accepted)));
    }
    if let Some(held) = report.and_then(|r| crate::baseline_note(r, f)) {
        b.push_str(&format!(
            "<p class=\"note\"><em>{}</em></p>\n",
            escape(&held)
        ));
    }
    let by = report
        .and_then(|r| crate::found_by(r, f))
        .map(|by| escape(&by));
    // The tool's own page about its rule, linked beside it (backlog 0378); `kept_help_uri` let only a plain address in.
    let page = f.help_uri.as_deref().map(|uri| {
        format!(
            "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>.",
            escape(uri),
            crate::RULE_PAGE
        )
    });
    let said: Vec<String> = by.into_iter().chain(page).collect();
    if !said.is_empty() {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", said.join(" ")));
    }
    for note in if set_aside.is_some() {
        crate::finding_notes(f)
    } else {
        crate::finding_notes_outside_sv(f)
    } {
        b.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&note)));
    }
    if let Some(step) = report.and_then(|r| crate::next_step(r, f)) {
        b.push_str(&format!(
            "<p><strong>Next step.</strong> {}</p>\n",
            escape(&step)
        ));
    }
    b.push_str(&format!("<p>{}</p>\n", escape(&f.description)));
    // The lines of code it is on, the finding's own marked (backlog 0378, part 2).
    if let Some(lines) = report.and_then(|r| crate::code_of(r, f)) {
        b.push_str("<p><strong>The code.</strong></p>\n<pre class=\"code\">");
        for (n, text) in lines {
            let mark = if *n == f.location.line { "&gt;" } else { " " };
            b.push_str(&format!("{mark} {n:>4}  {}\n", escape(text)));
        }
        b.push_str("</pre>\n");
    }
    // What the finding rests on, from what `sv` kept of the running app (backlog 0378).
    let saw = report
        .map(|r| crate::what_was_seen(r, f))
        .unwrap_or_default();
    if let Some((last, shown)) = saw.split_last() {
        b.push_str("<p><strong>What StackVet saw.</strong></p>\n<ul class=\"saw\">\n");
        for line in shown {
            b.push_str(&format!("<li><code>{}</code></li>\n", escape(line)));
        }
        b.push_str(&format!("</ul>\n<p class=\"note\">{}</p>\n", escape(last)));
    }
    b.push_str(&format!(
        "<p><strong>Why it matters.</strong> {}</p>\n",
        escape(&f.impact)
    ));
    b.push_str(&format!(
        "<p><strong>What to do.</strong> {}</p>\n",
        escape(&f.fix)
    ));
    if !f.requirement_ids.is_empty() {
        b.push_str(&format!(
            "<p class=\"note\">Evidence about: {}</p>\n",
            escape(&f.requirement_ids.join(", "))
        ));
    }
}

/// The low-severity findings, one line per rule with its count and files (ADR-095); each is in full in
/// `LOW_FINDINGS_FILE`, beside this page.
fn low_lines(b: &mut String, low: &[crate::LowGroup]) {
    if low.is_empty() {
        return;
    }
    let total: usize = low.iter().map(|g| g.count).sum();
    b.push_str(&format!(
        "<h3>{total} low-severity finding{}, by rule</h3>\n<p>Each is in full, with where and how to fix it, in <code>{}</code>.</p>\n<ul>\n",
        if total == 1 { "" } else { "s" },
        escape(crate::LOW_FINDINGS_FILE)
    ));
    for g in low {
        b.push_str(&format!(
            "<li><code>{}</code> — {} time{}, in {}{}</li>\n",
            escape(&g.rule),
            g.count,
            if g.count == 1 { "" } else { "s" },
            g.files
                .iter()
                .map(|f| format!("<code>{}</code>", escape(f)))
                .collect::<Vec<_>>()
                .join(", "),
            escape(&crate::markdown::in_baseline_words(g))
        ));
    }
    b.push_str("</ul>\n");
}

/// The draft cryptographic inventory, beside a key-management question (backlog 0494), with the sentence that says it
/// is where to look and not evidence; empty when nothing was found.
/// The checks that measure parts of a hand check's requirement, with this report's verdict on each (backlog 0610).
fn measured(item: &sv_check::human::Item) -> String {
    if item.measured_by.is_empty() {
        return String::new();
    }
    let mut b = format!(
        "<br><span class=\"note\">{}</span>\n<ul>\n",
        escape(sv_check::human::MEASURED_SAY)
    );
    for part in &item.measured_by {
        b.push_str(&format!(
            "<li>{}, {}: {}</li>\n",
            escape(&part.id),
            escape(&part.what),
            escape(&part.status)
        ));
    }
    b.push_str("</ul>\n");
    b
}

fn crypto(item: &sv_check::human::Item) -> String {
    let Some(found) = &item.crypto else {
        return String::new();
    };
    let mut b = format!(
        "<br><span class=\"note\">{}</span>\n<ul>\n",
        escape(sv_check::crypto_inventory::INVENTORY_SAYS)
    );
    for place in found.uses.iter().chain(&found.settings) {
        b.push_str(&format!(
            "<li>{} (<code>{}</code>, line {})</li>\n",
            escape(&place.what),
            escape(&place.file),
            place.line
        ));
    }
    for file in &found.key_files {
        b.push_str(&format!(
            "<li>a key or certificate file, <code>{}</code> (not opened)</li>\n",
            escape(file)
        ));
    }
    if !found.libraries.is_empty() {
        b.push_str(&format!(
            "<li>cryptography libraries among the packages: {}</li>\n",
            found
                .libraries
                .iter()
                .map(|l| format!("<code>{}</code>", escape(l)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    b.push_str("</ul>");
    if found.more > 0 {
        b.push_str(&format!(
            "<span class=\"note\">And {} more, not shown.</span>",
            found.more
        ));
    }
    b
}

/// The fields the app's schema shows that look like personal data, beside a data-classification question (backlog
/// 0497), with the sentence that says they are where to look and not evidence; empty when none was found.
fn personal_fields(item: &sv_check::human::Item) -> String {
    let Some(found) = &item.personal_fields else {
        return String::new();
    };
    let mut b = String::new();
    if !found.fields.is_empty() {
        b.push_str(&format!(
            "<br><span class=\"note\">{}</span>\n<ul>\n",
            escape(sv_check::personal_fields::FIELDS_SAY)
        ));
    }
    for field in &found.fields {
        b.push_str(&format!(
            "<li><code>{}</code> (<code>{}</code>, line {})</li>\n",
            escape(&field.name()),
            escape(&field.file),
            field.line
        ));
    }
    if !found.fields.is_empty() {
        b.push_str("</ul>");
    }
    if found.more > 0 {
        b.push_str(&format!(
            "<span class=\"note\">And {} more, not shown.</span>",
            found.more
        ));
    }
    if let Some(token) = &found.token {
        b.push_str(&format!(
            "<br><span class=\"note\">{}</span>",
            escape(&token.said())
        ));
    }
    b
}

/// The ways into the app the code shows, beside a sign-in pathway question (backlog 0491), with the sentence that says
/// they are where to look and not evidence; empty when none was found.
fn pathways(item: &sv_check::human::Item) -> String {
    let Some(found) = &item.pathways else {
        return String::new();
    };
    let mut b = format!(
        "<br><span class=\"note\">{}</span>\n<ul>\n",
        escape(sv_check::sign_in_paths::PATHWAYS_SAY)
    );
    for way in &found.ways {
        b.push_str(&format!(
            "<li>{} (<code>{}</code>, line {})</li>\n",
            escape(&way.what),
            escape(&way.file),
            way.line
        ));
    }
    b.push_str("</ul>");
    if found.more > 0 {
        b.push_str(&format!(
            "<span class=\"note\">And {} more, not shown.</span>",
            found.more
        ));
    }
    b
}

/// The outbound rules the folder's infrastructure files set, beside V13.2.5 (backlog 0496), with the sentence that says
/// they are where to look and not evidence; empty when none was found.
fn outbound(item: &sv_check::human::Item) -> String {
    use sv_check::outbound_rules::RULES_SAY;
    let Some(found) = &item.outbound else {
        return String::new();
    };
    let mut b = format!(
        "<br><span class=\"note\">{}</span>\n<table>\n<tr><th>rule</th><th>lets the app reach everywhere</th><th>where</th></tr>\n",
        escape(RULES_SAY)
    );
    for r in &found.rules {
        b.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><code>{}</code>, line {}</td></tr>\n",
            escape(&r.what),
            if r.open_to_all { "yes" } else { "no" },
            escape(&r.file),
            r.line
        ));
    }
    b.push_str("</table>");
    if found.more > 0 {
        b.push_str(&format!(
            "<br><span class=\"note\">And {} more, not shown.</span>",
            found.more
        ));
    }
    b
}

/// The app's routes and what is written on each, beside an authorization question (backlog 0493), with the sentence
/// that says they are where to look and not evidence; empty when none was read.
fn routes(item: &sv_check::human::Item) -> String {
    use sv_check::route_guards::{NONE_FOUND, ROUTES_SAY};
    let Some(table) = &item.routes else {
        return String::new();
    };
    let mut b = format!(
        "<br><span class=\"note\">{}</span>\n<table>\n<tr><th>route</th><th>who may use it, as the code says</th><th>where</th></tr>\n",
        escape(ROUTES_SAY)
    );
    for r in &table.routes {
        let guards = if r.guards.is_empty() {
            format!("<em>{NONE_FOUND}</em>")
        } else {
            r.guards
                .iter()
                .map(|g| format!("<code>{}</code>", escape(g)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        b.push_str(&format!(
            "<tr><td><code>{} {}</code></td><td>{guards}</td><td><code>{}</code>, line {}</td></tr>\n",
            escape(&r.method),
            escape(&r.path),
            escape(&r.file),
            r.line
        ));
    }
    b.push_str("</table>");
    if table.more > 0 {
        b.push_str(&format!(
            "<span class=\"note\">And {} more {}, not shown.</span>",
            table.more,
            if table.more == 1 { "route" } else { "routes" }
        ));
    }
    b
}

/// The lines of the app's code a question is about (backlog 0487), with the sentence that says they are where to look
/// and not evidence; empty when no locator found any.
fn rests_on(item: &sv_check::human::Item) -> String {
    let Some(rests_on) = &item.rests_on else {
        return String::new();
    };
    let mut b = format!(
        "<br><span class=\"note\"><strong>In the code</strong>, {}. {}</span>",
        escape(&rests_on.finds),
        escape(sv_check::human::POINTERS_SAY)
    );
    for place in &rests_on.places {
        b.push_str(&format!(
            "<pre class=\"code\">{}, line {}\n",
            escape(&place.file),
            place.line
        ));
        for (n, text) in &place.lines {
            let mark = if *n == place.line { "&gt;" } else { " " };
            b.push_str(&format!("{mark} {n:>4}  {}\n", escape(text)));
        }
        b.push_str("</pre>");
    }
    if rests_on.more > 0 {
        b.push_str(&format!(
            "<span class=\"note\">And {} more {} like these, not shown.</span>",
            rests_on.more,
            if rests_on.more == 1 {
                "place"
            } else {
                "places"
            }
        ));
    }
    b
}

/// The packages of the app's a question is about (backlog 0490), and why nothing can check it where that is said.
fn in_the_packages(item: &sv_check::human::Item) -> String {
    let mut b = String::new();
    // None of them (backlog 0609): `says` is the locator's own sentence for that, and nothing was found by its name.
    if let Some(found) = item
        .in_the_packages
        .as_ref()
        .filter(|f| f.packages.is_empty())
    {
        b.push_str(&format!(
            "<br><span class=\"note\"><strong>In the packages</strong>, {}: none. {}</span>",
            escape(&found.finds),
            escape(&found.says)
        ));
    } else if let Some(found) = &item.in_the_packages {
        b.push_str(&format!(
            "<br><span class=\"note\"><strong>In the packages</strong>, {}: <code>{}</code>. {} {}</span>",
            escape(&found.finds),
            found
                .packages
                .iter()
                .map(|p| escape(p))
                .collect::<Vec<_>>()
                .join("</code>, <code>"),
            escape(&found.says),
            escape(sv_check::human::PACKAGES_SAY)
        ));
    }
    if let Some(why) = &item.why_not_checked {
        b.push_str(&format!(
            "<br><span class=\"note\"><strong>Why StackVet cannot check it:</strong> {}</span>",
            escape(why)
        ));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_brackets_and_quotes_cannot_escape_a_cell() {
        assert_eq!(
            escape("<script>alert(\"x\")</script>"),
            "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;"
        );
    }

    #[test]
    fn the_ampersand_is_escaped_first() {
        // Doing `&` last would go back over the `&` it had just written and give `&amp;lt;`, which
        // renders as the literal text `&lt;` — the escaping visibly leaking into the page.
        assert_eq!(escape("<"), "&lt;");
        assert_eq!(escape("&lt;"), "&amp;lt;");
        assert!(!escape("&<").contains("&amp;amp;"));
    }

    /// Every `flex-grow` in the bars of `html`, in order: the first bar's, then the second's.
    fn grows(html: &str) -> Vec<Vec<usize>> {
        html.split("<div class=\"bar")
            .skip(1)
            .map(|bar| {
                bar.split("</div>")
                    .next()
                    .unwrap()
                    .split("flex-grow: ")
                    .skip(1)
                    .map(|n| n.split('"').next().unwrap().parse().unwrap())
                    .collect()
            })
            .collect()
    }

    fn counted(f: impl FnOnce(&mut crate::Counts)) -> Report {
        let mut r = report(false, false, false);
        f(&mut r.counts);
        r
    }

    #[test]
    fn each_bar_is_drawn_to_scale_from_the_counts_written_beside_it() {
        // Clinic booking's plain run of 8 October 2026, and a run with every status in it.
        let clinic = counted(|c| {
            c.applicable = 240;
            c.checked = 10;
            c.not_verified = 230;
            c.not_applicable = 179;
            c.not_assessed = 24;
            c.out_of_level = 153;
            c.ai_process = 44;
        });
        let all = counted(|c| {
            (
                c.needs_attention,
                c.checked,
                c.checked_in_part,
                c.app_tested,
            ) = (1, 2, 3, 4);
            (
                c.documented,
                c.by_hand,
                c.attested,
                c.stated,
                c.not_verified,
            ) = (5, 6, 7, 8, 9);
            c.applicable = 45;
            c.not_applicable = 2;
        });
        for (r, first, second) in [
            (&clinic, vec![10, 230], vec![240, 179, 24, 153, 44]),
            (&all, (1..=9).collect(), vec![45, 2]),
        ] {
            let html = glance(r);
            let bars = grows(&html);
            assert_eq!(bars, vec![first.clone(), second.clone()], "{html}");
            // Each bar's parts add up to what it says it shows, and every count is in words too.
            assert_eq!(first.iter().sum::<usize>(), r.counts.applicable);
            for n in first.iter().chain(&second) {
                assert!(
                    html.contains(&format!("<strong>{n}</strong>")),
                    "{n}: {html}"
                );
            }
            assert!(html.contains(&format!(
                "All {} requirements",
                second.iter().sum::<usize>()
            )));
        }
        let html = glance(&clinic);
        assert!(html.contains("The 240 requirements that apply"), "{html}");
        assert!(
            html.contains("<strong>179</strong> do not apply to it"),
            "the owner asked to see how many do not apply: {html}"
        );
    }

    #[test]
    fn what_is_not_verified_is_drawn_as_exactly_that() {
        let r = counted(|c| {
            c.applicable = 12;
            c.needs_attention = 1;
            c.checked = 3;
            c.not_verified = 8;
        });
        let html = glance(&r);
        let first = html.split("<div class=\"bar thin").next().unwrap();
        assert!(
            first.contains("<span class=\"seg-not-verified\" style=\"flex-grow: 8\" title=\"8 not verified by anything\">"),
            "{first}"
        );
        assert!(
            first.contains("class=\"seg-checked\" style=\"flex-grow: 3\""),
            "{first}"
        );
        // Its color is its own: not the color of anything that was checked or answered.
        let rule = STYLE
            .lines()
            .find(|l| l.starts_with(".seg-not-verified"))
            .unwrap();
        for other in [
            "--seg-checked",
            "--seg-part",
            "--seg-tested",
            "--seg-word",
            "--bad",
        ] {
            assert!(!rule.contains(other), "{rule}");
        }
    }

    #[test]
    fn the_bars_say_nothing_that_reads_as_a_verdict_or_a_score() {
        let r = counted(|c| {
            c.applicable = 3;
            c.checked = 3;
            c.not_applicable = 1;
        });
        let html = glance(&r).to_lowercase();
        // Whole words, as the short version's own test reads them: `stackvet.toml` is a name.
        let words: Vec<&str> = html.split(|ch: char| !ch.is_alphanumeric()).collect();
        for word in [
            "pass",
            "passed",
            "secure",
            "secured",
            "compliant",
            "safe",
            "score",
            "grade",
        ] {
            assert!(!words.contains(&word), "{word}: {html}");
        }
        for text in ["%", "<script", "http"] {
            assert!(!html.contains(text), "{text}: {html}");
        }
        // Nothing applies, nothing counted: no bar with nothing in it, and no part of size zero.
        let none = glance(&counted(|c| c.not_applicable = 5));
        assert!(!none.contains("that apply, by what stands"), "{none}");
        assert!(!none.contains("flex-grow: 0"), "{none}");
        assert!(
            glance(&report(false, false, false))
                .matches("class=\"bar")
                .count()
                == 0
        );
    }

    #[test]
    fn the_bars_open_the_short_version_and_their_counts_are_not_listed_again() {
        let r = counted(|c| {
            c.applicable = 2;
            c.not_verified = 2;
        });
        let page = page(&r);
        let bars = page.find("class=\"glance\"").expect("no bars on the page");
        let bluf = page.find("class=\"bluf\"").unwrap();
        assert!(bluf < bars);
        // The legend carries the count; the list under the bars is gone (backlog 0635).
        assert!(
            page.contains("<strong>2</strong> not verified by anything</li>"),
            "the count is in the bars' legend"
        );
        assert!(
            !page.contains("Of the requirements that apply"),
            "the same counts listed twice"
        );
    }

    fn report(undecided: bool, elsewhere: bool, excluded: bool) -> Report {
        Report {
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
            run_note: None,
            run_steps: Vec::new(),
            test_output: None,
            run_status: None,
            ai_process: Default::default(),
            counts: crate::Counts::default(),
            requirements: vec![],
            excluded: if excluded {
                vec![crate::ExcludedRequirement {
                    id: "V1.1.1".into(),
                    description: "d".into(),
                    chapter: "V1".into(),
                    reason: "r".into(),
                    condition: "c".into(),
                    rests_on: "claim",
                }]
            } else {
                vec![]
            },
            undecided: if undecided {
                vec![crate::UndecidedRequirement {
                    id: "V2.1.1".into(),
                    description: "d".into(),
                    chapter: "V2".into(),
                    blocked_on: vec!["q".into()],
                }]
            } else {
                vec![]
            },
            claims: vec![],
            findings: vec![],
            set_aside: Vec::new(),
            lapses: Vec::new(),
            test_information: Vec::new(),
            reviews_not_counted: Vec::new(),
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
            satisfied_elsewhere: if elsewhere {
                vec![crate::SatisfiedElsewhere {
                    check_id: "c".into(),
                    scope: "s".into(),
                    why: "w".into(),
                }]
            } else {
                vec![]
            },
            gaps: vec![],
            examined: Vec::new(),
            could_not_run: Vec::new(),
            partly_read: Vec::new(),
            not_run_this_time: None,
            could_settle: Default::default(),
            plain: Default::default(),
            paper: Default::default(),
            fetched: None,
        }
    }

    #[test]
    fn every_collapsed_list_is_closed_where_it_was_opened() {
        // The deep review's improvement 6: a report with nothing undecided, or nothing excluded,
        // had a `</details>` with no `<details>`, and the undecided list held the next section too.
        for undecided in [false, true] {
            for elsewhere in [false, true] {
                for excluded in [false, true] {
                    let page = page(&report(undecided, elsewhere, excluded));
                    let case = format!(
                        "undecided {undecided}, elsewhere {elsewhere}, excluded {excluded}"
                    );
                    // Every close follows an open, and the counts agree.
                    let mut open = 0i32;
                    for (i, _) in page.match_indices("details") {
                        if page[..i].ends_with("</") {
                            open -= 1;
                        } else if page[..i].ends_with('<') {
                            open += 1;
                        }
                        assert!((0..=1).contains(&open), "{case}: {page}");
                    }
                    assert_eq!(open, 0, "{case}");
                    // The section of checks found clean elsewhere is never inside a collapsed list.
                    if let Some(at) = page.find("Checks that ran and found nothing") {
                        let before = &page[..at];
                        assert_eq!(
                            before.matches("<details").count(),
                            before.matches("</details>").count(),
                            "{case}: the section is inside a collapsed list"
                        );
                    }
                }
            }
        }
    }
}
