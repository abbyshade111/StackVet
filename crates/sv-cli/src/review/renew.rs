//! What was signed before and stops counting by the calendar, offered again (ADR-180, backlog 0998).
//!
//! `sv review` asks about an entry whose seal does not hold. The seal of one that is only old does hold, so a lapsed
//! acceptance was never offered again, though the report said to look again. Here each is shown in full and asked about by
//! its own question, alone, as it was the first time. A check by hand is not signed again but made again, so it is only
//! named here and offered with the checks only the person can make (`by_hand`).

use super::*;
use sv_check::lapses;

/// A signed entry that has lapsed, or has 30 days or fewer left.
pub(super) struct Due {
    /// A finding's verdict, a confirmation, or a check by hand.
    pub(super) which: Waiting,
    pub(super) last: Day,
    said: String,
}

impl Due {
    /// Whether it is a check, which is made again rather than signed again.
    fn a_check(&self) -> bool {
        matches!(self.which, Waiting::HandAnswer(_))
    }

    /// When it ends, or ended, and what it is, in a line.
    fn line(&self, today: Day) -> String {
        format!(
            "{} {}: {}",
            if lapses::lapsed(self.last, today) {
                "stopped counting after"
            } else {
                "counts until the end of"
            },
            self.last.show(),
            self.said
        )
    }
}

/// Every signed entry that has lapsed or is about to, the first to end first.
pub(super) fn due(
    app_dir: &Path,
    manifest: &sv_manifest::Manifest,
    checker: &Checker,
    today: Day,
) -> Vec<Due> {
    let report = sealed_report(&app_dir.join(sv_frameworks::names::REPORT_DIR)).ok();
    let day = |on: &Option<String>| on.as_deref().and_then(Day::parse);
    let mut all = Vec::new();
    let mut add = |which: Waiting, last: Option<Day>, said: String| {
        if let Some(last) = last
            && (lapses::lapsed(last, today) || lapses::soon(last, today))
            && counts(manifest, &which, checker)
        {
            all.push(Due { which, last, said });
        }
    };
    for (i, entry) in manifest.finding_review.iter().enumerate() {
        // Whether a false alarm ends by the calendar depends on whether the finding is on a line, which only the report
        // says; with no finding to ask, its rule alone decides.
        let line = report
            .as_ref()
            .and_then(|r| meaning::found(r, entry))
            .and_then(|f| f.pointer("/location/line")?.as_u64())
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(1);
        let last = day(&entry.on)
            .and_then(|on| lapses::of_a_verdict(&entry.verdict, &entry.rule, line, on));
        let what = match entry.verdict.as_str() {
            sv_check::review::ACCEPTED_RISK => "the risk accepted",
            sv_check::review::FALSE_ALARM => "the false alarm",
            _ => "the finding said to be real",
        };
        let said = format!("{what}, {} in {}", shown(&entry.rule), shown(&entry.file));
        add(Waiting::Finding(i), last, said);
    }
    let owners = |by: &Option<String>| by.as_deref() == Some(sv_check::design::OWNER);
    for (id, a) in &manifest.design {
        // The owner's own answer is not the tool's word, so a confirmation beside it counts for nothing.
        if let Some(c) = a.confirmed.as_ref().filter(|_| !owners(&a.by))
            && applies(report.as_ref(), id)
        {
            add(
                Waiting::Confirmation {
                    section: "design",
                    id: id.clone(),
                },
                day(&c.on).map(|on| lapses::of_a_confirmation(on, None)),
                format!("your AI coding tool's answer on {id}, confirmed"),
            );
        }
    }
    for (id, h) in &manifest.checked_by_hand {
        if h.result != sv_check::hand::DONE
            || sv_check::hand::from_a_tick(h.how.as_deref())
            || !applies(report.as_ref(), id)
        {
            continue;
        }
        let made = day(&h.on);
        if owners(&h.by) {
            add(
                Waiting::HandAnswer(id.clone()),
                made.map(lapses::of_a_check),
                format!("your check by hand of {id}"),
            );
            continue;
        }
        // AC.4.1 asks for a review by a person, so a confirmation of the tool's own counts for nothing (ADR-133).
        let Some(c) = h.confirmed.as_ref().filter(|_| id != SEPARATE_REVIEW) else {
            continue;
        };
        add(
            Waiting::Confirmation {
                section: "checked-by-hand",
                id: id.clone(),
            },
            day(&c.on).map(|on| lapses::of_a_confirmation(on, made)),
            format!("your AI coding tool's check of {id}, confirmed"),
        );
    }
    // A confirmation that ends because the tool's own check does cannot be renewed by confirming that check again, so the
    // check itself is what the person is asked for.
    for d in &mut all {
        if let Waiting::Confirmation {
            section: "checked-by-hand",
            id,
        } = &d.which
            && day(&manifest.checked_by_hand[id].on)
                .is_some_and(|made| !counts_on(lapses::of_a_check(made), today))
        {
            d.which = Waiting::HandAnswer(id.clone());
        }
    }
    all.sort_by_key(|d| d.last);
    all
}

/// Whether something whose last day is `last` counts today and has more than 30 days left.
fn counts_on(last: Day, today: Day) -> bool {
    !lapses::lapsed(last, today) && !lapses::soon(last, today)
}

/// Whether the last report has `id` among what applies to the app; with no report to say, it is taken to.
pub(super) fn applies(report: Option<&serde_json::Value>, id: &str) -> bool {
    report
        .and_then(|r| r.get("requirements")?.as_array())
        .is_none_or(|rows| {
            rows.iter()
                .any(|row| row.get("id").and_then(|i| i.as_str()) == Some(id))
        })
}

/// Says at the start of a sitting which entries are due.
pub(super) fn say(due: &[Due], today: Day, out: &mut dyn Write) -> Result<()> {
    if due.is_empty() {
        return Ok(());
    }
    writeln!(
        out,
        "Signed before, and ended or ending within {} days:",
        lapses::SOON_DAYS
    )?;
    for d in due {
        writeln!(out, "  {}", d.line(today))?;
    }
    writeln!(
        out,
        "Each is shown to you again, in full and one at a time, after what is new. A check by hand is made again, not \
         signed again.\n"
    )?;
    Ok(())
}

/// Said of an entry whose finding the last report does not hold, which is not a sign that it was fixed.
const NOT_IN_REPORT: &str = "The last report does not hold this finding. It may be fixed, or that report may not have looked \
    for it. If you know it is fixed, leave this.";

/// Shows each entry that is due, and signs again the ones the person says still hold.
pub(super) fn offer(app_dir: &Path, asking: &mut Asking<'_>) -> Result<()> {
    let (today, checker) = (asking.today, asking.checker);
    let due: Vec<Due> = due(app_dir, asking.manifest, checker, today)
        .into_iter()
        .filter(|d| !d.a_check())
        .collect();
    let many = due.len();
    for (n, d) in due.into_iter().enumerate() {
        writeln!(
            asking.out,
            "\n[Signed before, {} of {many}] It {}.\n  Look again before you sign it again: signed today, it counts for \
             another {} days. If you leave it, it keeps the day it has.",
            n + 1,
            d.line(today),
            sv_check::review::CURRENT_FOR_DAYS
        )?;
        match &d.which {
            Waiting::Finding(i) => {
                let rules = sv_check::secrets::SecretRules::shared().map_err(anyhow::Error::msg)?;
                let entry = &asking.manifest.finding_review[*i];
                if sealed_report(&app_dir.join(sv_frameworks::names::REPORT_DIR))
                    .is_ok_and(|r| meaning::found(&r, entry).is_none())
                {
                    writeln!(asking.out, "  {NOT_IN_REPORT}")?;
                }
                let Some(recorded) = record_finding(app_dir, entry, rules, true, asking)? else {
                    continue;
                };
                set_finding(asking.doc, *i, &recorded).context("writing the entry")?;
            }
            Waiting::Confirmation { section, id } => {
                let (confirmed, current) = confirmation_of(asking.manifest, section, id);
                let Some(c) =
                    record_confirmation((section, id), &confirmed, &current, true, asking)?
                else {
                    continue;
                };
                set_confirmation(asking.doc, section, id, &c)
                    .with_context(|| format!("writing {section} {id}"))?;
            }
            _ => continue,
        }
        save(asking.manifest_path, asking.doc, &|m| {
            counts(m, &d.which, checker)
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "renew_tests.rs"]
mod tests;
