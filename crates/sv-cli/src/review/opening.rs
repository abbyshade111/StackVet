//! What `sv review` says before it asks anything (ADR-175, decision 1): what it will go through, by kind and count, and
//! what it will not ask about. A person once ran it to accept four findings, was offered none, since none had an entry,
//! and was told so by nothing (backlog 0993).

use super::*;

/// `n` of something, in the words for one or for more.
fn count(n: usize, one: &str, more: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {more}")
    }
}

/// Says what is waiting and what is not. `waiting` is the entries asked about one by one, `last` how many of the
/// closing questions wait.
pub(super) fn say(
    app_dir: &Path,
    manifest: &sv_manifest::Manifest,
    waiting: &[Waiting],
    last: usize,
    today: Day,
    out: &mut dyn Write,
) -> Result<()> {
    let of = |is: fn(&Waiting) -> bool| waiting.iter().filter(|w| is(w)).count();
    let folder = app_dir.join(sv_frameworks::names::REPORT_DIR);
    let report = sealed_report(&folder).ok();
    let to_tick = ticks::checklist_lines(&folder)
        .map(|lines| ticks::to_tick(&lines, manifest).len())
        .unwrap_or(0);
    let kinds = [
        (
            of(|w| matches!(w, Waiting::Finding(_))),
            "finding set aside in stackvet.toml",
            "findings set aside in stackvet.toml",
        ),
        (
            of(|w| matches!(w, Waiting::LeftOut(_))),
            "folder to leave out of the checks",
            "folders to leave out of the checks",
        ),
        (
            of(|w| matches!(w, Waiting::DesignAnswer(_) | Waiting::Notes(..))),
            "answer given as yours",
            "answers given as yours",
        ),
        (
            of(|w| matches!(w, Waiting::HandAnswer(_))),
            "check by hand given as yours",
            "checks by hand given as yours",
        ),
        (
            of(|w| matches!(w, Waiting::Confirmation { .. } | Waiting::NotesConfirm(..))),
            "answer of your AI coding tool's, to confirm if you have looked",
            "answers of your AI coding tool's, to confirm if you have looked",
        ),
        (
            last,
            "question about the app as a whole",
            "questions about the app as a whole",
        ),
        (
            by_hand::waiting(app_dir, manifest, &Asked::load(), today).len(),
            "check only you can make, to record if you have made it",
            "checks only you can make, to record the ones you have made",
        ),
        (
            to_tick,
            "thing to do before going live, to tick if it is done",
            "things to do before going live, to tick the ones that are done",
        ),
    ];
    if kinds.iter().any(|(n, ..)| *n > 0) {
        writeln!(out, "What there is to go through:")?;
        for (n, one, more) in kinds.iter().filter(|(n, ..)| *n > 0) {
            writeln!(out, "  {}", count(*n, one, more))?;
        }
        writeln!(
            out,
            "What you sign is listed at the end, where you can change it or take it back.\n"
        )?;
    }
    let Some(report) = report else {
        return Ok(());
    };
    // With no entry waiting, `findings_without_entries` says it instead, after this.
    let without = if waiting.is_empty() {
        0
    } else {
        without_entry(&report, manifest)
    };
    if without > 0 {
        writeln!(
            out,
            "Not asked about here: {} in the last report {} no `[[finding-review]]` entry in stackvet.toml. Fix {} in \
             the code; or, where one is a false alarm or a risk you accept, have an entry written for it, by you or \
             your AI coding tool, and run `sv review` again to sign it.",
            count(without, "finding that counts", "findings that count"),
            if without == 1 { "has" } else { "have" },
            if without == 1 { "it" } else { "each" },
        )?;
    }
    let missing = not_looked_for(&report);
    if !missing.is_empty() {
        writeln!(
            out,
            "The last report did not look for everything, so what these would find is in no count:"
        )?;
        for line in &missing {
            writeln!(out, "  {line}")?;
        }
    }
    if without > 0 || !missing.is_empty() {
        writeln!(out)?;
    }
    Ok(())
}

/// How many of the report's findings no entry is about, whether or not the entry counts yet.
fn without_entry(report: &serde_json::Value, manifest: &sv_manifest::Manifest) -> usize {
    report
        .get("findings")
        .and_then(|f| f.as_array())
        .into_iter()
        .flatten()
        .filter(|f| {
            !manifest
                .finding_review
                .iter()
                .any(|entry| meaning::is_about(entry, f))
        })
        .count()
}

/// What the report did not look for, or looked for only in part, each with why, those with one reason together. A
/// single check inside a family that ran is left to the report, which lists every one.
fn not_looked_for(report: &serde_json::Value) -> Vec<String> {
    let mut by_why: Vec<(String, Vec<String>)> = Vec::new();
    for e in report
        .get("examined")
        .and_then(|e| e.as_array())
        .into_iter()
        .flatten()
    {
        let text = |k: &str| e.get(k).and_then(|v| v.as_str());
        let part = match text("state") {
            Some("not-run") => "",
            Some("partly") => " (in part)",
            _ => continue,
        };
        let name = match (text("outside_tool"), text("rules")) {
            (Some(tool), _) => tool,
            (None, Some("advisory.")) => "known vulnerabilities in the app's packages",
            (None, Some("ast.")) => "faults in the app's code",
            (None, Some("secrets.")) => "keys and passwords in the code",
            (None, Some("config.")) => "faults in its configuration",
            (None, Some("probe.")) => "what the running app does",
            _ => continue,
        };
        let name = format!("{}{part}", shown(name));
        let why = shown(text("why").unwrap_or("the report does not say why"));
        match by_why.iter_mut().find(|(w, _)| *w == why) {
            Some((_, names)) => names.push(name),
            None => by_why.push((why, vec![name])),
        }
    }
    by_why
        .into_iter()
        .map(|(why, names)| format!("{}: {why}", names.join(", ")))
        .collect()
}

#[cfg(test)]
#[path = "opening_tests.rs"]
mod tests;
