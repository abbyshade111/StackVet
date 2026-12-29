//! What changed since the last report in the same folder (backlog 0900; ADR-157, Later, 24 December 2026).
//!
//! A person who runs `cv live` each week read the whole report each time to find the one setting somebody changed.
//! Before `cv` writes over the report that was in its folder, it now reads that one and says what is new, what is
//! gone, and what is no longer credited or assessed.
//!
//! The earlier report is read only when `cv` can show it wrote it: its seal holds under this computer's report key, it
//! was sealed in this folder, it is the newest sealed there, it is of the same command, and it says it read the same
//! thing. Anything else is not compared, and the report says why. A report with no earlier one beside it says nothing.
//!
//! What is compared is `cv`'s own evidence: its findings, its credits, and what it could not assess. Findings from
//! outside tools are left out, and the report says so, because a tool that did not run this time would read as
//! everything it found being gone. A finding that is gone is never called fixed: the file or answer it was read from
//! may be gone too.

use crate::seal;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use sv_check::report_seal::Place;

/// What a comparison with the report that was in the folder found, as the report's data holds it (`since_last`).
#[derive(Debug, Default, Serialize, PartialEq, Eq)]
pub(crate) struct Since {
    /// Whether the earlier report was compared. When not, `why_not` says why and every list is empty.
    pub compared: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why_not: Option<String>,
    /// The `cv` that wrote the earlier report, when it is not this one: a difference may then be the rules'.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier_cv: Option<String>,
    /// When the earlier run started, where its report says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earlier_started: Option<String>,
    pub new_findings: Vec<String>,
    pub findings_gone: Vec<String>,
    pub new_credits: Vec<String>,
    pub credits_gone: Vec<String>,
    /// What a person set aside as a false alarm since, and what no longer is. Such a finding is still found, so it is
    /// never among the new ones or the ones gone (backlog 0903).
    pub newly_set_aside: Vec<String>,
    pub no_longer_set_aside: Vec<String>,
    pub newly_not_assessed: Vec<String>,
    pub no_longer_not_assessed: Vec<String>,
    /// Either report holds outside tools' findings, which are not compared.
    pub outside_tools_left_out: bool,
}

pub(crate) const HEADING: &str = "Since the last report in this folder";

const NOTHING: &str = "Nothing changed in what cv found, credited, or could not assess.";

const GONE: &str = "A finding that is no longer found was not shown to be fixed. The setting may have been put right, \
                    or the file or answer it was read from may be gone, or not read this time: look for it under what \
                    was checked in part and what was not examined.";

const TOOLS: &str = "Findings from outside tools are not compared.";

/// What stands in the folder `cv` is about to write its report into.
enum Earlier {
    /// Nothing of `cv`'s: a first run.
    None,
    /// A report that is not compared, and why.
    NotCompared(String),
    /// A report `cv` can show it wrote here, of the same command and the same subject.
    Report(Value),
}

/// Reads the report that is in `out`, compares `report` with it, and writes what `report` is of (`subject`) and the
/// comparison (`since_last`) into `report`. Call it before anything in `out` is written or removed.
pub(crate) fn compare(
    out: &Path,
    kind: seal::Report,
    subject: &str,
    report: &mut Value,
) -> Option<Since> {
    if let Some(map) = report.as_object_mut() {
        map.insert("subject".to_owned(), Value::String(subject.to_owned()));
    }
    let since = match earlier(out, kind, subject) {
        Earlier::None => None,
        Earlier::NotCompared(why) => Some(Since {
            why_not: Some(why),
            ..Since::default()
        }),
        Earlier::Report(before) => Some(between(&before, report)),
    };
    if let Some(map) = report.as_object_mut() {
        map.insert(
            "since_last".to_owned(),
            serde_json::to_value(&since).unwrap_or(Value::Null),
        );
    }
    since
}

fn command(kind: seal::Report) -> &'static str {
    match kind {
        seal::Report::Check => "`cv check`",
        seal::Report::Live => "`cv live`",
    }
}

fn earlier(out: &Path, kind: seal::Report, subject: &str) -> Earlier {
    let there = |name: &str| std::fs::symlink_metadata(out.join(name)).is_ok();
    if !there(seal::MARKER) && !there("report.json") {
        return Earlier::None;
    }
    let not = |why: String| Earlier::NotCompared(why);
    let (was, place, bytes) = match seal::proven(out) {
        Ok(proven) => proven,
        Err(why) => return not(format!("cv cannot show it wrote that report: {why}")),
    };
    if was != kind {
        return not(format!(
            "that report is of {}, and this one is of {}",
            command(was),
            command(kind)
        ));
    }
    match place {
        Place::Here => {}
        Place::Elsewhere => {
            return not(
                "that report was sealed in another folder, so it is another folder's report"
                    .to_owned(),
            );
        }
        Place::Earlier => {
            return not("that report is not the newest one cv sealed in this folder".to_owned());
        }
    }
    let Ok(before) = serde_json::from_slice::<Value>(&bytes) else {
        return not("that report's data could not be read".to_owned());
    };
    match before.get("subject").and_then(Value::as_str) {
        Some(was) if was == subject => {}
        Some(was) => {
            return not(format!(
                "that report is of {}, and this one is of {subject}",
                sv_core::finding::quoted(was)
            ));
        }
        None => {
            return not(
                "that report was written by a cv that did not yet record what a report is of"
                    .to_owned(),
            );
        }
    }
    if evidence(&before).is_none() {
        return not("that report's data holds no evidence in the form this cv reads".to_owned());
    }
    Earlier::Report(before)
}

/// A report's evidence, which holds its list of findings: `cv live` keeps it as `live.evidence`, and `cv check` keeps
/// its lists in `checked` itself.
fn evidence(report: &Value) -> Option<&Value> {
    report
        .pointer("/live/evidence")
        .or_else(|| report.get("checked"))
        .filter(|e| e.get("findings").is_some_and(Value::is_array))
}

/// `text` with each line number taken out, so a setting that moved down its file is the same setting.
fn without_lines(text: &str) -> String {
    const WORD: &str = "line ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(WORD) {
        let (head, tail) = rest.split_at(at + WORD.len());
        out.push_str(head);
        let after = tail.trim_start_matches(|c: char| c.is_ascii_digit());
        if after.len() < tail.len() {
            out.push('N');
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

fn text<'a>(of: &'a Value, name: &str) -> &'a str {
    of.get(name).and_then(Value::as_str).unwrap_or_default()
}

/// What names a finding from one run to the next, and how it is said: its rule, its file, and its words less their
/// line numbers.
fn finding(f: &Value) -> (String, String) {
    let (rule, said) = (text(f, "rule_id"), text(f, "description"));
    let file = f
        .pointer("/location/file")
        .and_then(Value::as_str)
        .unwrap_or_default();
    (
        format!("{rule}\n{file}\n{}", without_lines(said)),
        format!("{} (`{rule}`): {said}", text(f, "title")),
    )
}

/// The findings a report of `cv check` says a person set aside as false alarms, of `cv`'s own rules.
fn false_alarms(report: &Value) -> impl Iterator<Item = &Value> {
    (report
        .get("set_aside")
        .and_then(Value::as_array)
        .into_iter())
    .flatten()
    .filter(|s| text(s, "verdict") == sv_check::review::FALSE_ALARM)
    .filter_map(|s| s.get("finding"))
    .filter(|f| text(f, "rule_id").starts_with(crate::set_aside::OWN))
}

fn credit(v: &Value) -> (String, String) {
    let (check, scope) = (text(v, "check_id"), text(v, "scope"));
    (
        format!("{check}\n{}", without_lines(scope)),
        format!("`{check}`: {scope}"),
    )
}

fn not_assessed(n: &Value) -> (String, String) {
    let (rule, unit, why) = (text(n, "rule_id"), text(n, "unit"), text(n, "why"));
    (
        format!("{rule}\n{unit}\n{why}"),
        format!("`{rule}`, {unit}: {why}"),
    )
}

/// One list of a report's evidence: each thing's name, how many times it is there, and how it is said.
type Listed = BTreeMap<String, (usize, String)>;

fn listed(report: &Value, list: &str, one: fn(&Value) -> (String, String)) -> Listed {
    let mut out = Listed::new();
    let items = evidence(report)
        .and_then(|e| e.get(list))
        .and_then(Value::as_array);
    count(&mut out, items.into_iter().flatten(), one);
    out
}

fn count<'a>(
    out: &mut Listed,
    items: impl Iterator<Item = &'a Value>,
    one: fn(&Value) -> (String, String),
) {
    for item in items {
        let (name, said) = one(item);
        out.entry(name).or_insert((0, said)).0 += 1;
    }
}

/// What `a` lists that `b` does not, or lists more times than `b` does.
fn more_in(a: &Listed, b: &Listed) -> Vec<String> {
    a.iter()
        .filter_map(|(name, (count, said))| {
            let before = b.get(name).map_or(0, |(n, _)| *n);
            match count.saturating_sub(before) {
                0 => None,
                1 => Some(said.clone()),
                n => Some(format!("{said} ({n} of these)")),
            }
        })
        .collect()
}

fn between(before: &Value, now: &Value) -> Since {
    let both = |list: &str, one: fn(&Value) -> (String, String)| {
        let (was, is) = (listed(before, list, one), listed(now, list, one));
        (more_in(&is, &was), more_in(&was, &is))
    };
    // What was found: what still counts, and what a person set aside.
    let aside = |report: &Value| {
        let mut out = Listed::new();
        count(&mut out, false_alarms(report), finding);
        out
    };
    let found = |report: &Value| {
        let mut out = listed(report, "findings", finding);
        count(&mut out, false_alarms(report), finding);
        out
    };
    let (was_found, is_found) = (found(before), found(now));
    let (new_findings, findings_gone) = (
        more_in(&is_found, &was_found),
        more_in(&was_found, &is_found),
    );
    let (was_aside, is_aside) = (aside(before), aside(now));
    let (newly_set_aside, no_longer_set_aside) = (
        more_in(&is_aside, &was_aside),
        more_in(&was_aside, &is_aside),
    );
    let (new_credits, credits_gone) = both("verified", credit);
    let (newly_not_assessed, no_longer_not_assessed) = both("not_assessed", not_assessed);
    let wrote = |report: &Value| {
        (
            text(report, "version").to_owned(),
            text(report, "commit").to_owned(),
        )
    };
    let (was, is) = (wrote(before), wrote(now));
    let earlier_cv = (was != is).then(|| {
        if was.1.is_empty() {
            format!("cv {}", was.0)
        } else {
            format!("cv {}, commit {}", was.0, was.1)
        }
    });
    let tools = |report: &Value| report.get("outside_tools").is_some_and(|t| !t.is_null());
    Since {
        compared: true,
        why_not: None,
        earlier_cv,
        earlier_started: before
            .pointer("/run_record/started")
            .and_then(Value::as_str)
            .map(str::to_owned),
        new_findings,
        findings_gone,
        new_credits,
        credits_gone,
        newly_set_aside,
        no_longer_set_aside,
        newly_not_assessed,
        no_longer_not_assessed,
        outside_tools_left_out: tools(before) || tools(now),
    }
}

impl Since {
    /// Each list that holds something, with what it is called.
    fn lists(&self) -> Vec<(&'static str, &[String])> {
        [
            ("new to fix", self.new_findings.as_slice()),
            ("no longer found", self.findings_gone.as_slice()),
            ("newly checked, in part", self.new_credits.as_slice()),
            ("no longer credited", self.credits_gone.as_slice()),
            (
                "set aside since as a false alarm",
                self.newly_set_aside.as_slice(),
            ),
            (
                "no longer set aside as a false alarm",
                self.no_longer_set_aside.as_slice(),
            ),
            ("newly not assessed", self.newly_not_assessed.as_slice()),
            (
                "no longer listed as not assessed",
                self.no_longer_not_assessed.as_slice(),
            ),
        ]
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .collect()
    }

    /// The sentences around the lists, in order: why nothing was compared, or what the lists do not say.
    fn notes(&self) -> Vec<String> {
        if let Some(why) = &self.why_not {
            return vec![format!(
                "This report was not compared with the one that was in this folder: {why}."
            )];
        }
        let mut out = Vec::new();
        if self.lists().is_empty() {
            out.push(NOTHING.to_owned());
        }
        if !self.findings_gone.is_empty() {
            out.push(GONE.to_owned());
        }
        if let Some(cv) = &self.earlier_cv {
            out.push(format!(
                "The earlier report was written by {cv}, which is not this cv, so a difference may come from the \
                 rules and not from the settings."
            ));
        }
        if let Some(started) = &self.earlier_started {
            out.push(format!("The earlier run started {started}."));
        }
        if self.outside_tools_left_out {
            out.push(TOOLS.to_owned());
        }
        out
    }

    /// As the terminal says it, after the listing. Nothing an earlier report held starts a line of its own.
    pub(crate) fn terminal(&self) -> String {
        let one_line = |s: &str| -> String {
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .collect()
        };
        let mut out = format!("\n{HEADING}:\n");
        for (called, lines) in self.lists() {
            for line in lines {
                out.push_str(&format!("  {called}: {}\n", one_line(line)));
            }
        }
        for note in self.notes() {
            out.push_str(&format!("  {}\n", one_line(&note)));
        }
        out
    }

    /// As `security.md` says it, under the heading the page gives it.
    pub(crate) fn markdown(&self) -> String {
        use sv_report::markdown::inert;
        let mut out = String::new();
        for (called, lines) in self.lists() {
            let mut called = called.to_owned();
            if let Some(first) = called.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            out.push_str(&format!("**{called}:**\n\n"));
            for line in lines {
                out.push_str(&format!("- {}\n", inert(line)));
            }
            out.push('\n');
        }
        for note in self.notes() {
            out.push_str(&format!("{}\n\n", inert(&note)));
        }
        out
    }

    /// As `report.html` says it, under the heading the page gives it.
    pub(crate) fn html(&self) -> String {
        use sv_report::html::escape;
        let mut out = String::new();
        for (called, lines) in self.lists() {
            out.push_str(&format!(
                "<p class=\"note\">{}:</p>\n<ul>\n",
                escape(called)
            ));
            for line in lines {
                out.push_str(&format!("<li>{}</li>\n", escape(&line.replace('`', ""))));
            }
            out.push_str("</ul>\n");
        }
        for note in self.notes() {
            out.push_str(&format!("<p>{}</p>\n", escape(&note.replace('`', ""))));
        }
        out
    }
}

#[cfg(test)]
#[path = "since_tests.rs"]
mod tests;
