//! What a person signs, said before they are asked (ADR-174, decision 4; backlog 0992).
//!
//! A seal shows who signed an entry, and cannot show that they knew what they signed. So before every question whose
//! answer is signed, `sv review` says the same four things: what they are saying, what they are not saying, what it
//! changes in the report and for a program that reads it, and how long it lasts. And not knowing is always an answer:
//! Enter, or `I do not know` in words, records nothing and says how to find out.

use super::*;

/// The four things said before a question whose answer is signed.
pub(super) struct Meaning {
    pub saying: String,
    pub not_saying: String,
    pub changes: String,
    pub lasts: String,
}

/// The labels, in order: what the tests hold every question to.
pub(super) const LABELS: [&str; 4] = [
    "You are saying:",
    "You are not saying:",
    "What it changes:",
    "How long it lasts:",
];

impl Meaning {
    pub(super) fn show(&self, out: &mut dyn Write) -> Result<()> {
        let said = [&self.saying, &self.not_saying, &self.changes, &self.lasts];
        writeln!(out)?;
        for (label, words) in LABELS.iter().zip(said) {
            writeln!(out, "  {label} {words}")?;
        }
        writeln!(
            out,
            "  Not sure? Press Enter, or type `I do not know`: nothing is recorded.\n"
        )?;
        Ok(())
    }
}

/// Whether what was typed says the person does not know. Asked for a name, `not sure` was once a name like any other.
pub(super) fn unsure(typed: &str) -> bool {
    let plain: String = typed
        .to_lowercase()
        .replace(['’', '\''], "")
        .trim_matches(|c: char| c.is_whitespace() || c == '.' || c == '`')
        .to_owned();
    [
        "?",
        "i do not know",
        "i dont know",
        "do not know",
        "dont know",
        "not sure",
        "im not sure",
        "i am not sure",
        "unsure",
        "idk",
    ]
    .contains(&plain.as_str())
}

/// Whether the person leaves this question: Enter, said back in `words`, or not knowing, which says how to `find_out`.
pub(super) fn left(typed: &str, out: &mut dyn Write, words: &str, find_out: &str) -> Result<bool> {
    if typed.is_empty() {
        writeln!(out, "  {words}")?;
        return Ok(true);
    }
    if unsure(typed) {
        writeln!(
            out,
            "  {words} Nothing was recorded. To find out: {find_out}"
        )?;
        return Ok(true);
    }
    Ok(false)
}

const LAPSE: u32 = sv_check::review::CURRENT_FOR_DAYS;

const TO_CHANGE: &str =
    "until the answer changes in the file; then it counts as your AI coding tool's word again.";

/// For a `[[finding-review]]` entry, by its verdict.
pub(super) fn finding(entry: &sv_manifest::FindingReview, today: Day) -> Meaning {
    let lapse = today.plus(LAPSE).show();
    let live = sv_check::review::is_live(entry);
    let line_or_days = if live {
        format!(
            "{LAPSE} days, to {lapse}, or until the setting changes, or what `cv live` says of it does."
        )
    } else if sv_check::lapses::is_configvets(&entry.rule) {
        format!(
            "{LAPSE} days, to {lapse}, or until the flagged line changes: what a deployment file sets, or leaves out, may \
             be on other lines than that one."
        )
    } else {
        format!(
            "until the flagged line changes. A finding that is not about a line of code, such as one about a package or \
             a setting, lapses after {LAPSE} days instead, on {lapse}."
        )
    };
    match entry.verdict.as_str() {
        sv_check::review::ACCEPTED_RISK => Meaning {
            saying: "the problem is real, you know what it could do, and you choose to live with it for now, for the \
                     reason above."
                .to_owned(),
            not_saying: "that it is fixed, or that it is safe. Nor that the risk is accepted for the system the app is part \
                         of: where an authorizing official approves that system, as in the U.S. government, only they \
                         can accept it."
                .to_owned(),
            changes: "it stays on the list of findings, labeled as a risk you accepted, with that reason under your \
                      name. It still fails a build set to stop on findings. An OSCAL export says it is your word, and \
                      not an approved exception."
                .to_owned(),
            lasts: format!("{LAPSE} days, to {lapse}; then it is an ordinary finding again."),
        },
        sv_check::review::COUNTS => Meaning {
            saying: "you read this test code, and the problem is real.".to_owned(),
            not_saying: "that it is fixed.".to_owned(),
            changes: "it moves from information to the list of findings, and fails a build set to stop on them.".to_owned(),
            lasts: line_or_days,
        },
        _ => Meaning {
            saying: if live {
                "you looked at the setting, it is no problem as it is, and the reason above is why."
            } else {
                "you read the code, there is no problem there, and the reason above is why."
            }
            .to_owned(),
            not_saying: "that the requirement is met. Nothing is shown as checked because of this.".to_owned(),
            changes: "it leaves the list of findings, so a build set to stop on findings no longer stops on it. The \
                      report lists it as set aside, with that reason under your name."
                .to_owned(),
            lasts: line_or_days,
        },
    }
}

/// For a person confirming what the AI coding tool said, in `[design]` or `[checked-by-hand]`.
pub(super) fn confirmation(id: &str, current: &Current, today: Day) -> Meaning {
    let (what, becomes, changed) = match current {
        Current::Design { .. } => (
            "this answer",
            "your word on it",
            "sooner if the answer, or the file it points at, changes",
        ),
        Current::Hand { .. } => (
            "this check",
            "a check made by hand and confirmed",
            "sooner if the result changes",
        ),
    };
    Meaning {
        saying: format!(
            "you looked for yourself, {what} is right, and the words beside \"What was looked at\" say what you saw."
        ),
        not_saying: "that you gave the answer first, or that sv checked it.".to_owned(),
        changes: format!(
            "{id} moves up from your AI coding tool's word to {becomes}, with your name and those words. A program that \
             reads the report may take it as evidence."
        ),
        lasts: format!("{LAPSE} days, to {}; {changed}.", today.plus(LAPSE).show()),
    }
}

/// For an answer given as the owner's, in `[design]` or in a notes file.
pub(super) fn own(item: &Waiting) -> Meaning {
    let shown_as = if matches!(item, Waiting::Notes(..)) {
        "documented by the owner"
    } else {
        "attested by the owner when it is `yes`, and as something to fix when it is `no`"
    };
    Meaning {
        saying: "this is your answer about your app, and you know it to be so.".to_owned(),
        not_saying: "that sv, or anybody, checked the code for it.".to_owned(),
        changes: format!(
            "the report shows it as {shown_as}, and gives today as the day you signed it. A program that reads the report may \
             take it as your signed statement."
        ),
        lasts: format!(
            "{TO_CHANGE} It does not lapse on its own, so look again when the app changes."
        ),
    }
}

/// For several answers given as the owner's, recorded at one `owner`.
pub(super) fn together(many: usize) -> Meaning {
    Meaning {
        saying: format!("each of the {many} answers below is yours, and you know it to be so. One word signs them all."),
        not_saying: "that sv, or anybody, checked the code for them.".to_owned(),
        changes: "the report shows each as your word instead of your AI coding tool's, and a `no` as something to fix. \
                  A program that reads the report may take each as your signed statement."
            .to_owned(),
        lasts: format!("each {TO_CHANGE}"),
    }
}

/// For a notes section the AI coding tool wrote.
pub(super) fn notes() -> Meaning {
    Meaning {
        saying: "with `mine`, this is your own decision, which the tool only wrote down; with your name, you checked \
                 the tool's words against the app and they are right."
            .to_owned(),
        not_saying: "that sv checked the app does what the words say.".to_owned(),
        changes: "the report shows it as documented by the owner, or as confirmed by the person named, in place of \
                  your AI coding tool's word. A name you type is written into the notes file, beside the signature."
            .to_owned(),
        lasts: "until the section's words change; then it counts as the tool's word again.".to_owned(),
    }
}

/// For the answers that set the level.
pub(super) fn scope() -> Meaning {
    Meaning {
        saying: "these answers are right about who uses the app and what it holds.".to_owned(),
        not_saying: "that the app meets that level, or any requirement.".to_owned(),
        changes: "the report stops saying nobody confirmed what its level rests on. The level stays as it is.".to_owned(),
        lasts: "until one of the answers changes in stackvet.toml.".to_owned(),
    }
}

/// For the account changes listed as not offered.
pub(super) fn not_offered() -> Meaning {
    Meaning {
        saying: "nobody can change any of these in your app, because it has no way to.".to_owned(),
        not_saying: "that changing them is safe where the app does allow it.".to_owned(),
        changes: "the report takes the list as yours, and does not ask for a test that changing them needs the password \
                  again."
            .to_owned(),
        lasts: "until the list changes in stackvet.toml. If the app gains one of these, take it off the list.".to_owned(),
    }
}

/// For the pages meant for everybody.
pub(super) fn public() -> Meaning {
    Meaning {
        saying: "anybody at all may see every one of these pages, and whatever they show.".to_owned(),
        not_saying: "that what a page shows is safe to show. sv does not judge that.".to_owned(),
        changes: "a page here that a stranger is shown when the app is next run no longer holds V8.2.1 at checked in \
                  part. The report says it rests on your word."
            .to_owned(),
        lasts: "until a page is taken off the list. A page added later is not covered, and is asked about again. If a \
                page starts to show somebody's data, take it off."
            .to_owned(),
    }
}

/// For the time frames for fixing a known vulnerability.
pub(super) fn policy() -> Meaning {
    Meaning {
        saying: "these are the time frames you hold the app to: a promise about what you will do."
            .to_owned(),
        not_saying: "that anything has been fixed that fast. sv cannot see whether it was."
            .to_owned(),
        changes:
            "V15.1.1 is shown as documented by the owner, and a reader may hold you to the dates."
                .to_owned(),
        lasts: "until the time frames change in stackvet.toml.".to_owned(),
    }
}

/// For the capability answers.
pub(super) fn capabilities() -> Meaning {
    Meaning {
        saying: "every one of these answers is right about your app.".to_owned(),
        not_saying: "that the app does any of it safely.".to_owned(),
        changes: "the report shows the answers as yours. No requirement is added or taken away."
            .to_owned(),
        lasts: "until one of the answers changes in stackvet.toml.".to_owned(),
    }
}

/// For a folder left out of the checks.
pub(super) fn left_out() -> Meaning {
    Meaning {
        saying: "nothing in the folder is part of your app as people use it, for the reason above.".to_owned(),
        not_saying: "that the code in it is safe. It is not looked at.".to_owned(),
        changes: "findings there stop counting, except a key or a password. The report names the folder and prints the \
                  reason."
            .to_owned(),
        lasts: "until the entry changes in stackvet.toml. If the app starts to use the folder, take the entry out."
            .to_owned(),
    }
}

/// Whether `entry` is about the finding `f` of a report.
pub(super) fn is_about(entry: &sv_manifest::FindingReview, f: &serde_json::Value) -> bool {
    let named = |k: &str| f.get(k).and_then(|v| v.as_str());
    named("rule_id") == Some(entry.rule.as_str())
        && f.pointer("/location/file").and_then(|v| v.as_str()) == Some(entry.file.as_str())
        && (named("fingerprint") == Some(entry.fingerprint.as_str())
            || f.get("earlier_fingerprints")
                .and_then(|e| e.as_array())
                .is_some_and(|e| e.iter().any(|p| p == entry.fingerprint.as_str())))
}

/// The finding `entry` is about, as `report` has it: counted, for information, or set aside already.
pub(super) fn found<'a>(
    report: &'a serde_json::Value,
    entry: &sv_manifest::FindingReview,
) -> Option<&'a serde_json::Value> {
    let listed = |k: &str| report.get(k)?.as_array();
    ["findings", "test_information"]
        .iter()
        .filter_map(|k| listed(k))
        .flatten()
        .chain(
            listed("set_aside")
                .into_iter()
                .flatten()
                .filter_map(|s| s.get("finding")),
        )
        .find(|f| is_about(entry, f))
}

/// What the last sealed report says a finding is and could do, for the person setting it aside: its entry names it only
/// by a rule, a file, and a fingerprint. Nothing when there is no such report, or it no longer holds the finding.
pub(super) fn what_was_found(app_dir: &Path, entry: &sv_manifest::FindingReview) -> Vec<String> {
    if sv_check::review::is_live(entry) {
        return what_cv_live_said(app_dir, entry);
    }
    // `sv` never holds one of ConfigVet's findings, so the person is sent to the report that does (backlog 0903).
    if sv_check::lapses::is_configvets(&entry.rule) {
        return vec![
            "Found by `cv check`, not by `sv`: read what it found in `security.md` in `cv`'s own report (`cv-report`) \
             before you decide."
                .to_owned(),
        ];
    }
    let Ok(report) = sealed_report(&app_dir.join(sv_frameworks::names::REPORT_DIR)) else {
        return Vec::new();
    };
    let Some(found) = found(&report, entry) else {
        return Vec::new();
    };
    let text = |k: &str| {
        found
            .get(k)
            .and_then(|v| v.as_str())
            .filter(|t| !t.trim().is_empty())
            .map(shown)
    };
    let mut out = Vec::new();
    if let Some(title) = text("title") {
        out.push(format!(
            "What was found: {title}{}",
            text("severity")
                .map(|s| format!(" ({s})"))
                .unwrap_or_default()
        ));
    }
    if let Some(impact) = text("impact") {
        out.push(format!("What could happen: {impact}"));
    }
    let about: Vec<&str> = found
        .get("requirement_ids")
        .and_then(|r| r.as_array())
        .map(|ids| ids.iter().filter_map(|i| i.as_str()).collect())
        .unwrap_or_default();
    if !about.is_empty() {
        out.push(format!(
            "Requirements it is about: {}",
            shown(&about.join(", "))
        ));
    }
    out
}

/// What one of `cv live`'s findings says, for the person setting it aside (backlog 1032). The report needs no seal to be
/// believed in this: the words are shown only when they make the entry's own fingerprint, so what the person reads is
/// what the entry covers. Changed words make another fingerprint, and one entered to match them covers no real finding.
fn what_cv_live_said(app_dir: &Path, entry: &sv_manifest::FindingReview) -> Vec<String> {
    const FOLDER: &str = sv_frameworks::names::LIVE_REPORT_DIR;
    let not_shown = |why: &str| {
        vec![format!(
            "Found by `cv live`, not by `sv`. What it says cannot be shown here: {why}. Read it in `security.md` in the \
             report `cv live` wrote, and check that the fingerprint beside it is {}, before you decide.",
            shown(&entry.fingerprint)
        )]
    };
    let Ok(report) = super::report_in(&app_dir.join(FOLDER)) else {
        return not_shown(&format!("this folder has no `{FOLDER}` that `sv` can read"));
    };
    let text = |of: &serde_json::Value, k: &str| {
        of.get(k)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let account = report
        .get("live")
        .map(|live| text(live, "account"))
        .unwrap_or_default();
    let counted = report.pointer("/live/evidence/findings");
    let aside = report.get("set_aside").and_then(|s| s.as_array());
    let says = (counted.and_then(|f| f.as_array()).into_iter().flatten())
        .chain(aside.into_iter().flatten().filter_map(|s| s.get("finding")))
        .map(|f| text(f, "description"))
        .find(|says| {
            sv_check::review::live_fingerprint(&account, &entry.rule, &entry.file, says)
                == entry.fingerprint
        });
    match says {
        Some(says) => vec![
            format!("Account: {}", shown(&account)),
            format!("What `cv live` found: {}", shown(&says)),
            format!(
                "What it could do, and how to put it right, is in `security.md` in `{FOLDER}`: read that before you decide."
            ),
        ],
        None => not_shown(&format!(
            "the report in `{FOLDER}` holds nothing with this entry's fingerprint"
        )),
    }
}

#[cfg(test)]
#[path = "meaning_tests.rs"]
mod tests;
