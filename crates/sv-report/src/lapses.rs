//! What a person signed that stops counting by the calendar, each with its last day, and those with 30 days or fewer left
//! said beforehand (ADR-180, backlog 0998).
//!
//! It is read from what the report already holds, the findings set aside and the credits resting on a person's word, so
//! only an entry that counts today is here. One that has lapsed is listed where the report says what does not count.

use crate::Report;
use crate::html::escape;
use crate::markdown::inert;
use crate::written::{Section, Written};
use serde::Serialize;
use sv_check::advisories::Day;
use sv_check::lapses;
use sv_check::review::{ACCEPTED_RISK, SetAside};

/// Which kind of statement it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum What {
    AcceptedRisk,
    FalseAlarm,
    CheckedByHand,
    /// A person's confirmation of what the AI coding tool answered, or checked.
    Confirmed,
}

/// One signed entry that counts today, and the last day it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lapse {
    pub what: What,
    /// The requirement a check or a confirmation is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    /// The finding a verdict is about: its rule, its file, and its fingerprint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    /// Who signed it, as the entry names them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The day it was signed, or the check was made, `YYYY-MM-DD`.
    pub on: String,
    /// The last day it counts, `YYYY-MM-DD`.
    pub until: String,
    /// Whether it had 30 days or fewer left on the day of the report.
    pub soon: bool,
}

/// Every signed entry that lapses, the first to lapse first.
pub(crate) fn of(
    set_aside: &[SetAside],
    verified: &[sv_check::Verified],
    today: Option<Day>,
) -> Vec<Lapse> {
    let is_soon = |last: Day| today.is_some_and(|t| lapses::soon(last, t));
    let findings = set_aside.iter().filter_map(|s| {
        let on = Day::parse(&s.on)?;
        let f = &s.finding;
        let last = lapses::of_a_verdict(&s.verdict, &f.rule_id, f.location.line, on)?;
        Some(Lapse {
            what: if s.verdict == ACCEPTED_RISK {
                What::AcceptedRisk
            } else {
                What::FalseAlarm
            },
            requirement: None,
            rule: Some(f.rule_id.clone()),
            file: Some(f.location.file.clone()),
            fingerprint: Some(f.fingerprint.clone()),
            by: Some(s.by.trim().to_owned()),
            on: on.show(),
            until: last.show(),
            soon: is_soon(last),
        })
    });
    let words = verified.iter().filter_map(|v| {
        // The AI coding tool's own word lapses as well, and nobody signed it, so nobody is asked to look at it again.
        let word = v.word.as_ref().filter(|w| w.sealed.is_some())?;
        let last = Day::parse(word.until.as_deref()?)?;
        Some(Lapse {
            what: if v.check_id == sv_check::confirm::DESIGN_CONFIRMED
                || v.check_id == sv_check::confirm::HAND_CONFIRMED
            {
                What::Confirmed
            } else {
                What::CheckedByHand
            },
            requirement: v.requirement_ids.first().cloned(),
            rule: None,
            file: None,
            fingerprint: None,
            by: word.by.clone(),
            on: word.on.clone()?,
            until: last.show(),
            soon: is_soon(last),
        })
    });
    let mut all: Vec<Lapse> = findings.chain(words).collect();
    all.sort_by(|a, b| {
        (&a.until, a.what, &a.requirement, &a.rule, &a.file).cmp(&(
            &b.until,
            b.what,
            &b.requirement,
            &b.rule,
            &b.file,
        ))
    });
    all
}

/// Those with 30 days or fewer left.
fn soon(report: &Report) -> Vec<&Lapse> {
    report.lapses.iter().filter(|l| l.soon).collect()
}

/// One entry, in a line for a person.
fn line(l: &Lapse) -> String {
    let named = |o: &Option<String>| o.clone().unwrap_or_default();
    let what = match l.what {
        What::AcceptedRisk => format!("the accepted risk {} in {}", named(&l.rule), named(&l.file)),
        What::FalseAlarm => format!("the false alarm {} in {}", named(&l.rule), named(&l.file)),
        What::CheckedByHand => format!("the check by hand of {}", named(&l.requirement)),
        What::Confirmed => format!(
            "the confirmation of your AI coding tool's word on {}",
            named(&l.requirement)
        ),
    };
    let who = match l.by.as_deref() {
        Some(by) if by.eq_ignore_ascii_case(sv_check::design::OWNER) => {
            "signed by the owner".to_owned()
        }
        Some(by) if !by.is_empty() => format!("signed by {by}"),
        _ => "signed with no name".to_owned(),
    };
    format!(
        "The last day is {}: {what}, {who}, dated {}.",
        l.until, l.on
    )
}

fn heading(n: usize) -> String {
    format!(
        "{n} signed {} counting within {} days",
        if n == 1 {
            "entry stops"
        } else {
            "entries stop"
        },
        lapses::SOON_DAYS
    )
}

const WHAT_THEN: &str = "`sv review`, in your own terminal, shows each again in full, to sign again or leave. After its last \
    day an accepted risk or a false alarm is an ordinary finding again, and a check by hand or a confirmation no longer \
    counts for its requirement. A check by hand is made again, not signed again. Being about to end changes no count here.";

/// The section in the Markdown report; nothing when no entry is about to lapse.
pub(crate) fn markdown(out: &mut Written, report: &Report) {
    let soon = soon(report);
    if soon.is_empty() {
        return;
    }
    out.begin(Section::AboutToLapse, &heading(soon.len()));
    out.push_str(&format!("{WHAT_THEN}\n\n"));
    for l in soon {
        out.push_str(&format!("- {}\n", inert(&line(l))));
    }
    out.push('\n');
}

/// The same in `report.html`.
pub(crate) fn html(report: &Report) -> String {
    let soon = soon(report);
    if soon.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "<h2>{}</h2>\n<p>{}</p>\n<ul>\n",
        heading(soon.len()),
        escape(WHAT_THEN).replacen("`sv review`", "<code>sv review</code>", 1)
    );
    for l in soon {
        out.push_str(&format!("<li>{}</li>\n", escape(&line(l))));
    }
    out.push_str("</ul>\n");
    out
}

/// The one line in the short version and at the end of `sv report`; `None` when no entry is about to lapse. The list comes
/// after the things to fix, so that it never stands between a reader and them (ADR-110).
pub fn one_line(report: &Report) -> Option<String> {
    let soon = soon(report);
    let first = soon.first()?;
    Some(format!(
        "{}, the first after {}. Run `sv review` in your own terminal to look at each again.",
        heading(soon.len()),
        first.until
    ))
}

#[cfg(test)]
#[path = "lapses_tests.rs"]
mod tests;
