//! The report pages `cv check` and `cv live` write beside `report.json` (backlog 0735; ADR-157, Later, 10 December
//! 2026): four of `sv`'s, at the owner's choice, each finding in `sv`'s own words through `sv-report`'s writers.
//!
//! The pages' frames are `cv`'s own, since `sv`'s speak of an app and a level, neither of which a `cv` report has. What a
//! person set aside in `stackvet.toml` is said as `sv` says it (backlog 0903). Nothing not assessed is ever a pass: it is listed under what was not examined, and every
//! credit `cv` gives says it is in part.

use sv_core::{Finding, Verified};
use sv_report::html::escape;
use sv_report::markdown::{code, inert};

/// One report's pages: what was looked at, by which command, and what it found.
pub(crate) struct Pages<'a> {
    /// What the report is of, in a person's words: "the configuration files in shop".
    pub what: String,
    /// Which command wrote it: `cv check` or `cv live`.
    pub command: &'static str,
    pub findings: Vec<&'a Finding>,
    pub credits: Vec<&'a Verified>,
    /// Each thing not assessed, and why, once.
    pub not_examined: Vec<String>,
    /// What a person set aside, where the command reads it: `cv check` does (backlog 0903), `cv live` does not.
    pub reviewed: Option<&'a crate::set_aside::Reviewed>,
    /// Whether `report.sarif` is beside the pages: `cv check` writes it, `cv live` does not.
    pub sarif: bool,
    /// What changed since the report that was in the folder, where there was one (backlog 0900).
    pub since: Option<crate::since::Since>,
}

/// Each page's name, what it holds, and who it is for, in the order they are written.
pub(crate) const FILES: [(&str, &str, &str); 4] = [
    (
        "report.html",
        "The whole report on one page: what to fix, what was checked in part, and what was not examined",
        "You, in a browser: double-click it",
    ),
    (
        "security.md",
        "Each finding in full (where, how sure, why it matters, and what to do), what was checked in part, and what \
         was not examined",
        "Whoever fixes the files, you or your AI coding tool",
    ),
    (
        "fix-now.md",
        "What to fix, worst first, each with where it is and what to do",
        "You or your AI coding tool, first",
    ),
    (
        "not-examined.md",
        "What this report could not look at, and why",
        "You, before you read anything as safe",
    ),
];

/// The four pages, as file names and bytes for `write_sealed`.
pub(crate) fn write(mut p: Pages) -> Vec<(&'static str, Vec<u8>)> {
    // Each is one line of a list, whatever a file's name in it holds.
    for line in &mut p.not_examined {
        *line = sv_report::one_line(line);
    }
    p.findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.location.file.cmp(&b.location.file))
            .then_with(|| a.location.line.cmp(&b.location.line))
    });
    let p = &p;
    // Characters that move a terminal's cursor, or hide or reorder text, are written out, as on the screen: a page is
    // often read with `cat` (backlog 0879).
    [
        ("report.html", html(p)),
        ("security.md", security(p)),
        ("fix-now.md", fix_now(p)),
        ("not-examined.md", not_examined(p)),
    ]
    .into_iter()
    .map(|(name, text)| (name, sv_report::visible(&text).into_owned().into_bytes()))
    .collect()
}

/// What a person set aside, for the findings' own words: `None` where a finding cannot be set aside.
fn set_aside<'a>(p: &Pages<'a>) -> Option<&'a [sv_check::review::SetAside]> {
    p.reviewed.map(|r| r.set_aside.as_slice())
}

/// The heading and the lists of what `[[finding-review]]` came to, for both pages that give it: each list's words, and
/// its lines, each on one line whatever the app or an entry wrote. Nothing when there is nothing to say.
fn aside_lists(p: &Pages) -> Vec<(String, Vec<String>)> {
    let Some(r) = p.reviewed else {
        return Vec::new();
    };
    let one_line = |lines: Vec<String>| lines.iter().map(|l| sv_report::one_line(l)).collect();
    let mut out = Vec::new();
    let false_alarms: Vec<String> = sv_report::false_alarms_said(&r.set_aside)
        .into_iter()
        .zip(r.false_alarms())
        .map(|(said, s)| format!("{said}, and it holds {}.", crate::set_aside::ends(s)))
        .collect();
    if !false_alarms.is_empty() {
        out.push((
            format!("{ASIDE} {}", sv_report::SEALED_WHY),
            one_line(false_alarms),
        ));
    }
    if !r.not_counted.is_empty() {
        out.push((NOT_COUNTED.to_owned(), one_line(r.not_counted.clone())));
    }
    if let Some(for_sv) = r.for_sv_said() {
        out.push((for_sv, Vec::new()));
    }
    out
}

const ASIDE_HEADING: &str = "Set aside in stackvet.toml";

const ASIDE: &str = "Found by a check, and set aside as a false alarm in `stackvet.toml` through `sv review`. They are \
                     not among the things to fix, and nothing is shown as checked because of one.";

const NOT_COUNTED: &str = "These entries in `[[finding-review]]` do not count, so the findings they name still do. Each \
                           says why. To record one as your decision, run `sv review` in your own terminal.";

fn made_by(p: &Pages) -> String {
    format!(
        "Written by `{}` (ConfigVet) {}, commit {}.",
        p.command,
        env!("CARGO_PKG_VERSION"),
        env!("CV_GIT_COMMIT")
    )
}

fn this_file(name: &str) -> String {
    let (_, holds, whom) = FILES
        .iter()
        .find(|(n, _, _)| *n == name)
        .expect("a page of FILES");
    format!(
        "**This file:** {holds}. **For:** {whom}. The end of `report.html` lists every file in this folder and who \
         each is for.\n\n"
    )
}

const NOTHING_FOUND: &str = "The checks that ran found nothing to fix. That is not the same as these files being \
                             safe: read `not-examined.md` for what they could not look at.";

const NOTHING_UNEXAMINED: &str = "This report names nothing it could not examine.";

const IN_PART: &str = "Each is evidence about part of what its requirements ask, never all of it: one file or one \
                       reading says so, and what runs may be set somewhere this report did not look.";

const NOT_ASSESSED: &str = "Each of these was not assessed: it is neither a pass nor a failure.";

fn things(n: usize) -> String {
    if n == 1 {
        "1 thing".to_owned()
    } else {
        format!("{n} things")
    }
}

fn credit_line(v: &Verified) -> String {
    let about = if v.requirement_ids.is_empty() {
        String::new()
    } else {
        format!(", about {}", v.requirement_ids.join(", "))
    };
    let how = if v.in_part {
        "checked in part"
    } else {
        "checked"
    };
    format!("`{}`{about}, {how}: {}", v.check_id, v.scope)
}

fn security(p: &Pages) -> String {
    let mut out = format!(
        "# {}: what the checks found\n\n{}\n\n{}",
        inert(&p.what),
        made_by(p),
        this_file("security.md")
    );
    if let Some(since) = &p.since {
        out.push_str(&format!(
            "## {}\n\n{}",
            crate::since::HEADING,
            since.markdown()
        ));
    }
    if p.findings.is_empty() {
        out.push_str(&format!(
            "## Nothing was found to fix\n\n{NOTHING_FOUND}\n\n"
        ));
    } else {
        out.push_str(&format!(
            "## {} to fix\n\nWorst first.\n\n",
            things(p.findings.len())
        ));
        for f in &p.findings {
            out.push_str(&sv_report::markdown::finding_in_full(f, set_aside(p)));
        }
    }
    let aside = aside_lists(p);
    if !aside.is_empty() {
        out.push_str(&format!("## {ASIDE_HEADING}\n\n"));
    }
    for (said, lines) in aside {
        out.push_str(&format!("{said}\n\n"));
        for line in &lines {
            out.push_str(&format!("- {}\n", inert(line)));
        }
        if !lines.is_empty() {
            out.push('\n');
        }
    }
    if !p.credits.is_empty() {
        out.push_str(&format!("## What was checked, in part\n\n{IN_PART}\n\n"));
        for v in &p.credits {
            out.push_str(&format!("- {}\n", inert(&credit_line(v))));
        }
        out.push('\n');
    }
    out.push_str("## What was not examined\n\n");
    not_examined_list(&mut out, p);
    out
}

fn not_examined_list(out: &mut String, p: &Pages) {
    if p.not_examined.is_empty() {
        out.push_str(&format!("{NOTHING_UNEXAMINED}\n"));
        return;
    }
    out.push_str(&format!("{NOT_ASSESSED}\n\n"));
    for line in &p.not_examined {
        out.push_str(&format!("- {}\n", inert(line)));
    }
}

/// Whether a person accepted `f` as a risk for now.
fn is_accepted(p: &Pages, f: &Finding) -> bool {
    set_aside(p).unwrap_or_default().iter().any(|s| {
        s.verdict == sv_check::review::ACCEPTED_RISK
            && s.finding.fingerprint == f.fingerprint
            && s.finding.rule_id == f.rule_id
    })
}

fn fix_now(p: &Pages) -> String {
    let mut out = format!(
        "# Fix now: {}\n\n{}\n\n{}",
        inert(&p.what),
        made_by(p),
        this_file("fix-now.md")
    );
    if p.findings.is_empty() {
        out.push_str(&format!("{NOTHING_FOUND}\n"));
        return out;
    }
    out.push_str(&format!(
        "## {} to fix\n\nWorst first. Each is in full in `security.md`.\n\n",
        things(p.findings.len())
    ));
    for f in &p.findings {
        out.push_str(&format!(
            "### [{}] {}\n\n**Where:** {} line {}\n\n**What to do.** {}\n\n",
            f.severity.name(),
            inert(&f.title).replace(['\n', '\r'], " "),
            code(&sv_report::one_line(&f.location.file)),
            f.location.line,
            inert(&f.fix)
        ));
        if is_accepted(p, f) {
            out.push_str(
                "**Accepted as a risk for now** in `stackvet.toml`, with the reason in `security.md`. It still counts.\n\n",
            );
        }
    }
    out
}

fn not_examined(p: &Pages) -> String {
    let mut out = format!(
        "# What was not examined: {}\n\n{}\n\n{}",
        inert(&p.what),
        made_by(p),
        this_file("not-examined.md")
    );
    not_examined_list(&mut out, p);
    out
}

fn html(p: &Pages) -> String {
    let what = escape(&p.what);
    let mut b = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" \
         content=\"width=device-width, initial-scale=1\">\n<title>{what}: cv report</title>\n<style>{}</style>\n\
         </head>\n<body>\n<h1>{what}</h1>\n<p class=\"note\">{}</p>\n",
        sv_report::html::STYLE,
        escape(&made_by(p).replace('`', ""))
    );
    b.push_str(&format!(
        "<p class=\"lede\">{} to fix, {} checked in part, and {} not examined.</p>\n",
        things(p.findings.len()),
        things(p.credits.len()),
        things(p.not_examined.len())
    ));
    if let Some(since) = &p.since {
        b.push_str(&format!(
            "<h2>{}</h2>\n{}",
            crate::since::HEADING,
            since.html()
        ));
    }
    if p.findings.is_empty() {
        b.push_str(&format!(
            "<h2>Nothing was found to fix</h2>\n<p>{}</p>\n",
            escape(&NOTHING_FOUND.replace('`', ""))
        ));
    } else {
        b.push_str(&format!(
            "<h2>{} to fix</h2>\n<p class=\"note\">Worst first.</p>\n",
            things(p.findings.len())
        ));
        for f in &p.findings {
            b.push_str(&sv_report::html::finding_in_full(f, set_aside(p)));
        }
    }
    let aside = aside_lists(p);
    if !aside.is_empty() {
        b.push_str(&format!("<h2>{ASIDE_HEADING}</h2>\n"));
    }
    for (said, lines) in aside {
        b.push_str(&format!("<p>{}</p>\n", escape(&said.replace('`', ""))));
        if !lines.is_empty() {
            b.push_str("<ul>\n");
            for line in &lines {
                b.push_str(&format!("<li>{}</li>\n", escape(&line.replace('`', ""))));
            }
            b.push_str("</ul>\n");
        }
    }
    if !p.credits.is_empty() {
        b.push_str(&format!(
            "<h2>What was checked, in part</h2>\n<p class=\"note\">{}</p>\n<ul>\n",
            escape(IN_PART)
        ));
        for v in &p.credits {
            b.push_str(&format!(
                "<li>{}</li>\n",
                escape(&credit_line(v).replace('`', ""))
            ));
        }
        b.push_str("</ul>\n");
    }
    b.push_str("<h2>What was not examined</h2>\n");
    if p.not_examined.is_empty() {
        b.push_str(&format!("<p>{}</p>\n", escape(NOTHING_UNEXAMINED)));
    } else {
        b.push_str(&format!("<p>{}</p>\n<ul>\n", escape(NOT_ASSESSED)));
        for line in &p.not_examined {
            b.push_str(&format!("<li>{}</li>\n", escape(line)));
        }
        b.push_str("</ul>\n");
    }
    b.push_str(
        "<h2>The files in this folder</h2>\n<table>\n<tr><th>File</th><th>What it holds</th><th>For</th></tr>\n",
    );
    for (name, holds, whom) in FILES {
        b.push_str(&format!(
            "<tr><td><code>{name}</code></td><td>{}</td><td>{}</td></tr>\n",
            escape(holds),
            escape(whom)
        ));
    }
    if p.sarif {
        b.push_str(
            "<tr><td><code>report.sarif</code></td><td>The findings as SARIF</td><td>Editors, CI, and GitHub's \
             Security tab</td></tr>\n",
        );
    }
    b.push_str(
        "<tr><td><code>report.json</code></td><td>The report's data as JSON</td><td>Programs</td></tr>\n</table>\n\
         <p class=\"note\">The folder is sealed: <code>cv verify</code> on this folder checks that nothing has changed \
         it since.</p>\n</body>\n</html>\n",
    );
    b
}
