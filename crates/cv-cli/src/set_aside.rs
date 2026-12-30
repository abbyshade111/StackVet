//! What a person set aside in `stackvet.toml`'s `[[finding-review]]`, for `cv check` and `cv mcp` (backlog 0903; ADR-157,
//! Later, 29 December 2026). `live` is the same for `cv live`.
//!
//! The record and its rules are `sv`'s (`sv_check::review`; ADR-023): an entry counts only when a person recorded it
//! through `sv review`, which seals it; it gives a reason; and it ends. `cv` never writes one, and has no key to seal one
//! with. A false alarm leaves the list of things to fix and is listed as set aside, an accepted risk stays on it, and
//! neither credits anything. An entry that does not count is listed with why, and its finding stands.
//!
//! A verdict on one of `cv`'s own rules always ends after 90 days, a false alarm's too (`sv_check::lapses`): what such a
//! finding rests on is often on other lines than the one it names (a setting a whole service leaves out), so that line
//! staying as it was does not show that the reason still holds.

use crate::tools::{Status, Tools};
use cv_rules::Checked;
use std::path::Path;
use sv_check::advisories::Day;
use sv_check::review::{ACCEPTED_RISK, COUNTS, FALSE_ALARM, Looked, SetAside};
use sv_check::seal::Checker;
use sv_manifest::FindingReview;

#[path = "set_aside_live.rs"]
pub(crate) mod live;

/// What the entries came to in one run.
#[derive(Debug, Default)]
pub(crate) struct Reviewed {
    /// Every entry that counts: false alarms, which left the findings, and accepted risks, which did not.
    pub set_aside: Vec<SetAside>,
    /// Every entry about a finding `cv` looks for that does not count, with why.
    pub not_counted: Vec<String>,
    /// How many entries name findings only `sv` looks for. They are counted and not listed: `sv`'s report judges them.
    pub for_sv: usize,
    /// What else there is to say of entries this command does not judge, each a sentence: ones for `cv live` in a report
    /// of `cv check`, the reverse, and ones about another account.
    pub elsewhere: Vec<String>,
}

/// Whether `rule` is one of `cv live`'s, of whichever account.
fn is_a_live_rule(rule: &str) -> bool {
    cv_live::github_rules()
        .chain(cv_live::cloudflare_rules())
        .any(|r| r == rule)
}

const NO_CLOCK: &str =
    "every entry: this computer's clock is before 1970, so how old one is cannot be told.";

/// `cv`'s own rules' family.
pub(crate) const OWN: &str = "cv.";
/// The outside tools' families: `cv check` runs these, and `sv` runs them too.
const TOOLS: [&str; 4] = ["hadolint.", "checkov.", "trivy.", "kube-linter."];

/// Names every finding, and applies `entries` to them: a false alarm is taken out of the list it was in.
pub(crate) fn settle(
    folder: &Path,
    entries: &[FindingReview],
    checked: &mut Checked,
    tools: Option<&mut Tools>,
) -> Reviewed {
    let seals = Checker::for_app(folder);
    settle_by(folder, entries, checked, tools, &seals)
}

/// `settle`, with the seals checked by `seals`.
fn settle_by(
    folder: &Path,
    entries: &[FindingReview],
    checked: &mut Checked,
    mut tools: Option<&mut Tools>,
    seals: &Checker,
) -> Reviewed {
    // Each finding is named as `sv` names one for a review, so a pipeline can follow it across edits that move its line,
    // and an entry can name it (backlog 0755): one function makes both. The tools' findings are in the same files.
    let theirs = tools.as_deref_mut().map(|t| t.findings.iter_mut());
    sv_check::review::name_each(
        folder,
        checked
            .evidence
            .findings
            .iter_mut()
            .chain(theirs.into_iter().flatten()),
    );
    let mut out = Reviewed::default();
    let mut ours = Vec::new();
    let mut for_live = 0;
    for entry in entries {
        let own = entry.rule.starts_with(OWN);
        if !own && !TOOLS.iter().any(|t| entry.rule.starts_with(t)) {
            out.for_sv += 1;
        } else if is_a_live_rule(&entry.rule) {
            for_live += 1;
        } else if own && !checked.rules.iter().any(|r| r.id == entry.rule) {
            out.not_counted.push(format!(
                "`{}` in {}: `cv check` ({}) has no such rule, so nothing in it could find this. The name may be \
                 misspelled, or come from another version of `cv`. This is not a sign the finding was fixed.",
                entry.rule,
                entry.file,
                env!("CARGO_PKG_VERSION")
            ));
        } else if own && entry.verdict == COUNTS {
            out.not_counted.push(format!(
                "`{}` in {}: `counts` says a finding in test code is real, and every finding of `cv`'s counts already, \
                 so the entry changes nothing and can be removed.",
                entry.rule, entry.file
            ));
        } else {
            ours.push(entry.clone());
        }
    }
    match for_live {
        0 => {}
        1 => out.elsewhere.push(
            "One entry in `[[finding-review]]` names a finding of `cv live`, which reads an account when you ask it to; its \
             own report says whether it counts."
                .to_owned(),
        ),
        n => out.elsewhere.push(format!(
            "{n} entries in `[[finding-review]]` name findings of `cv live`, which reads an account when you ask it to; its \
             own report says whether each counts."
        )),
    }
    if ours.is_empty() {
        return out;
    }
    let Some(today) = Day::today() else {
        out.not_counted.push(NO_CLOCK.to_owned());
        return out;
    };
    let mut every = std::mem::take(&mut checked.evidence.findings);
    if let Some(tools) = tools.as_deref_mut() {
        every.append(&mut tools.findings);
    }
    let settled = {
        let tools = tools.as_deref();
        sv_check::review::apply(folder, &ours, every, today, seals, &|rule, file| {
            looked(folder, checked, tools, rule, file)
        })
    };
    // What is left goes back to the list it came from: every rule of `cv`'s own is named `cv.`, and no tool's is.
    let (own, theirs): (Vec<_>, Vec<_>) =
        (settled.findings.into_iter()).partition(|f| f.rule_id.starts_with(OWN));
    checked.evidence.findings = own;
    if let Some(tools) = tools {
        tools.findings = theirs;
    }
    out.set_aside = settled.set_aside;
    out.not_counted.extend(settled.not_counted);
    out
}

/// Whether this run looked for what `rule` reports in `file`: an entry whose finding is gone is one thing, and one whose
/// finding nobody looked for is another.
fn looked(
    folder: &Path,
    checked: &Checked,
    tools: Option<&Tools>,
    rule: &str,
    file: &str,
) -> Looked {
    let not = |why: String| Looked::NotThisTime(why);
    if let Some(u) = checked.unread.iter().find(|u| u.file == file) {
        return not(format!("{file} could not be read: {}", u.why));
    }
    if let Some(p) = checked.in_part.iter().find(|p| p.file == file) {
        return not(format!(
            "{file} was read in part: {} not read: {}",
            p.part, p.why
        ));
    }
    if let Some(l) = checked.left_out.iter().find(|l| l.file == file) {
        return not(format!("{file} was left out: {}", l.why));
    }
    let read = checked.read.iter().any(|(_, f)| f == file);
    let inside = Path::new(file)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    // A file that is not there at all was not skipped: the finding in it is gone with it.
    if !read && inside && std::fs::symlink_metadata(folder.join(file)).is_ok() {
        return not(format!("`cv` did not read {file}"));
    }
    if rule.starts_with(OWN) {
        return Looked::Ran;
    }
    let Some(tools) = tools else {
        return not("the outside tools were not run".to_owned());
    };
    let Some(line) = (tools.tools.iter()).find(|l| rule.starts_with(&format!("{}.", l.id))) else {
        return not("the outside tool that reports it was not run".to_owned());
    };
    match line.status {
        Status::Ran if line.handed.is_empty() || line.handed.iter().any(|f| f == file) => {
            Looked::Ran
        }
        // Handed its files by name, and this one was not among them. One that is gone could not be.
        Status::Ran if read => not(format!("{} was not given {file}", line.name)),
        Status::Ran => Looked::Ran,
        Status::InPart | Status::NotRun | Status::NothingToRead => not(format!(
            "{} {}{}",
            line.name,
            line.status,
            line.said
                .first()
                .map(|why| format!(": {why}"))
                .unwrap_or_default()
        )),
    }
}

impl Reviewed {
    /// The false alarms, whose findings are in no list of things to fix.
    pub(crate) fn false_alarms(&self) -> impl Iterator<Item = &SetAside> {
        self.set_aside.iter().filter(|s| s.verdict == FALSE_ALARM)
    }

    /// One line for each entry that counts, for the terminal and the AI coding tool: what it is about, what was decided,
    /// by whom, when, until when, and why.
    pub(crate) fn said(&self) -> Vec<String> {
        self.set_aside
            .iter()
            .map(|s| {
                let f = &s.finding;
                let (what, listed) = if s.verdict == ACCEPTED_RISK {
                    ("an accepted risk", "still counted above")
                } else {
                    ("a false alarm", "not counted above")
                };
                format!(
                    "{} in {} line {}: {what}, by {} on {}, {} ({listed}): {}",
                    f.rule_id,
                    f.location.file,
                    f.location.line,
                    s.by,
                    s.on,
                    ends(s),
                    s.why
                )
            })
            .collect()
    }

    /// What the terminal says of them: nothing when `stackvet.toml` has no entry.
    pub(crate) fn listing(&self) -> String {
        let mut out = String::new();
        if !self.set_aside.is_empty() {
            out.push_str("\nSet aside in stackvet.toml, through `sv review`:\n");
            for said in self.said() {
                crate::line(&mut out, &format!("  {said}"));
            }
        }
        if !self.not_counted.is_empty() {
            out.push_str("\nNot counted in `[[finding-review]]`, so each finding stands:\n");
            for why in &self.not_counted {
                crate::line(&mut out, &format!("  {why}"));
            }
        }
        for said in self.left_to_others() {
            out.push('\n');
            crate::line(&mut out, &said);
        }
        out
    }

    /// What there is to say of the entries this command does not judge.
    pub(crate) fn left_to_others(&self) -> Vec<String> {
        self.for_sv_said()
            .into_iter()
            .chain(self.elsewhere.iter().cloned())
            .collect()
    }

    /// The entries that are `sv`'s to judge, in a sentence, when there are any.
    fn for_sv_said(&self) -> Option<String> {
        match self.for_sv {
            0 => None,
            1 => Some(
                "One more entry in `[[finding-review]]` names a finding only `sv` looks for; its report says whether it \
                 counts."
                    .to_owned(),
            ),
            n => Some(format!(
                "{n} more entries in `[[finding-review]]` name findings only `sv` looks for; its report says whether \
                 each counts."
            )),
        }
    }
}

/// When an entry that counts stops counting.
pub(crate) fn ends(s: &SetAside) -> String {
    let f = &s.finding;
    Day::parse(&s.on)
        .and_then(|on| sv_check::lapses::of_a_verdict(&s.verdict, &f.rule_id, f.location.line, on))
        .map_or_else(
            || "until the flagged line changes".to_owned(),
            |last| format!("until {}", last.show()),
        )
}

#[cfg(test)]
#[path = "set_aside_tests.rs"]
mod tests;
