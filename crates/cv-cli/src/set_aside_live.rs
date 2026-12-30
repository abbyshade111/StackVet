//! What a person set aside in `stackvet.toml`'s `[[finding-review]]`, for `cv live` (backlog 1032; ADR-157, Later,
//! 30 December 2026): the same entries and the same rules as `cv check`'s, for findings about an account's settings.
//!
//! Such a finding is named by the account, the rule, the place, and what it says (`sv_check::review::live_fingerprint`),
//! so an entry ends when the setting's value changes and never covers another account. The file is read only in the
//! folder `--app` names: without one nothing is set aside, and the report says so.

use super::{OWN, Reviewed};
use cv_rules::outcome::Evidence;
use std::path::Path;
use sv_check::advisories::Day;
use sv_check::review::{Looked, is_live, live_fingerprint};
use sv_check::seal::Checker;
use sv_manifest::FindingReview;

/// What was read, as far as an entry is judged by it.
pub(crate) struct Reading<'a> {
    /// The one account, as its findings' places name it.
    pub account: String,
    /// The rules a reading of this kind of account can report.
    pub rules: Vec<&'static str>,
    /// Why the reading stopped before its end, when it did.
    pub stopped: Option<&'a str>,
}

/// Names every finding of `evidence`, and applies the entries of the `stackvet.toml` in `app` to them.
pub(crate) fn settle(app: Option<&Path>, evidence: &mut Evidence, reading: &Reading) -> Reviewed {
    let Some(app) = app else {
        name_each(evidence, &reading.account);
        return only(
            "No `stackvet.toml` was read, so nothing in one is set aside here: `cv live` reads the one in the folder you \
             name with `--app`.",
        );
    };
    let (read, _, entries) = crate::NotTheApp::with_declared(app);
    if let Some(why) = &read.unread {
        name_each(evidence, &reading.account);
        return only(&format!(
            "`stackvet.toml` could not be read ({why}), so nothing in it is set aside here."
        ));
    }
    settle_by(app, &entries, evidence, reading, &Checker::for_app(app))
}

fn only(said: &str) -> Reviewed {
    Reviewed {
        elsewhere: vec![said.to_owned()],
        ..Reviewed::default()
    }
}

fn name_each(evidence: &mut Evidence, account: &str) {
    for f in &mut evidence.findings {
        f.fingerprint = live_fingerprint(account, &f.rule_id, &f.location.file, &f.description);
    }
}

/// `settle`, with the entries given and the seals checked by `seals`.
fn settle_by(
    app: &Path,
    entries: &[FindingReview],
    evidence: &mut Evidence,
    reading: &Reading,
    seals: &Checker,
) -> Reviewed {
    name_each(evidence, &reading.account);
    let mut out = Reviewed::default();
    let mut ours = Vec::new();
    let mut for_others = 0;
    for entry in entries {
        let another = cv_live::account_of(&entry.file).filter(|a| *a != reading.account);
        if !entry.rule.starts_with(OWN) || !crate::set_aside::is_a_live_rule(&entry.rule) {
            for_others += 1;
        } else if another.is_some() || !reading.rules.contains(&entry.rule.as_str()) {
            out.elsewhere.push(format!(
                "`{}` in {} is about {}, and this reading is of {}, so it was not judged.",
                entry.rule,
                entry.file,
                another.unwrap_or("another account"),
                reading.account
            ));
        } else if !is_live(entry) {
            out.not_counted.push(format!(
                "`{}` in {} ({}): that is not a fingerprint `cv live` gives a finding. Write the entry again with the one \
                 the report prints beside the finding, and record it through `sv review`.",
                entry.rule, entry.file, entry.fingerprint
            ));
        } else {
            ours.push(entry.clone());
        }
    }
    match for_others {
        0 => {}
        1 => out.elsewhere.push(
            "One entry in `[[finding-review]]` names a finding `cv live` does not look for; the report of `cv check` or of \
             `sv` says whether it counts."
                .to_owned(),
        ),
        n => out.elsewhere.push(format!(
            "{n} entries in `[[finding-review]]` name findings `cv live` does not look for; the report of `cv check` or \
             of `sv` says whether each counts."
        )),
    }
    if ours.is_empty() {
        return out;
    }
    let Some(today) = Day::today() else {
        out.not_counted.push(super::NO_CLOCK.to_owned());
        return out;
    };
    let not_assessed = std::mem::take(&mut evidence.not_assessed);
    let settled = sv_check::review::apply(
        app,
        &ours,
        std::mem::take(&mut evidence.findings),
        today,
        seals,
        &|rule, _| match reading.stopped {
            Some(why) => Looked::NotThisTime(format!("the reading stopped: {why}")),
            None => (not_assessed.iter().find(|n| n.rule_id == rule))
                .map_or(Looked::Ran, |n| Looked::NotThisTime(n.why.clone())),
        },
    );
    evidence.not_assessed = not_assessed;
    evidence.findings = settled.findings;
    out.set_aside = settled.set_aside;
    out.not_counted.extend(settled.not_counted);
    out
}

#[cfg(test)]
#[path = "set_aside_live_tests.rs"]
mod tests;
