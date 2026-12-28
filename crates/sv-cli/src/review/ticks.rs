//! Ticking the checklist before going live (backlog 0604; ADR-121, decision 4, as ADR-174 changed it).
//!
//! The checklist is `before-going-live.md`, written again with each report, so a box ticked there would be lost and
//! would prove nothing. Here, after everything else `sv review` goes through, the lines of the last sealed report's
//! checklist that are things to do, and not yet ticked, are offered, and one is ticked only when the person types
//! `owner`. A tick is a sealed note in `[[checklist-done]]`, which the next checklist shows as done, with when, and
//! which credits nothing.
//!
//! Until 28 December 2026 a tick on a line naming a requirement `sv` accepts a check by hand for was recorded as that
//! check, in words `sv` wrote. One word then signed far more than the line said: "take the key out of the code" signed
//! a check of how every secret is kept, and `owner` at a question signed the requirement the question decides on
//! (backlog 0991). So a tick is a note and nothing else, a question is not offered, and neither is something the report
//! found, which the next report settles. A check by hand has a prompt of its own (`by_hand`).

use super::*;

/// One line of the last sealed report's checklist, as `report.json` keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Offered {
    pub key: String,
    pub what: String,
    pub requirements: Vec<String>,
    /// Whether it is offered to tick: a thing to do that only a person can say is done.
    pub tick: bool,
    /// Whether it is a question that decides if a requirement applies, answered in `stackvet.toml`.
    pub question: bool,
    /// Ticked already, as the report that wrote it says.
    pub done: bool,
}

/// The checklist lines of the sealed report in `folder`, or why none is read.
pub(super) fn checklist_lines(folder: &Path) -> Result<Vec<Offered>, String> {
    read_lines(&sealed_report(folder)?)
}

/// The checklist lines `report` holds, or why they cannot be offered.
fn read_lines(report: &serde_json::Value) -> Result<Vec<Offered>, String> {
    let lines = report
        .get("checklist")
        .and_then(|c| c.as_array())
        .ok_or_else(|| {
            "its report.json has no checklist, as a report written before 16 October 2026 has not"
                .to_owned()
        })?;
    // A report written before ADR-174 does not say which lines are things to do, and guessing from their words is how a
    // question came to be signed.
    if lines.iter().any(|l| l.get("tick").is_none()) {
        return Err(
            "it was written before 28 December 2026, and does not say which lines are things to do"
                .to_owned(),
        );
    }
    Ok(lines
        .iter()
        .filter_map(|line| {
            let text = |k: &str| line.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            Some(Offered {
                key: text("key")?,
                what: text("what")?,
                requirements: line
                    .get("requirements")
                    .and_then(|r| r.as_array())
                    .map(|ids| {
                        ids.iter()
                            .filter_map(|i| i.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
                tick: line.get("tick").and_then(|t| t.as_bool()) == Some(true),
                question: line.get("part").and_then(|p| p.as_str()) == Some("decide"),
                done: line.get("done_on").is_some(),
            })
        })
        .collect())
}

/// The lines that can be ticked and are not yet, in the report or since.
pub(super) fn to_tick<'a>(
    lines: &'a [Offered],
    manifest: &sv_manifest::Manifest,
) -> Vec<&'a Offered> {
    lines
        .iter()
        .filter(|line| line.tick && !line.done)
        .filter(|line| !manifest.checklist_done.iter().any(|e| e.key == line.key))
        .collect()
}

/// Goes through the checklist lines that can be ticked and are not, and records each one the owner ticks.
pub(super) fn tick_checklist(app_dir: &Path, asking: &mut super::Asking<'_>) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    let folder = app_dir.join(sv_frameworks::names::REPORT_DIR);
    // No report written yet is said as that, not as a folder without sv's marker (backlog 0636: the owner's build was
    // told its folder "holds no marker of sv's" three minutes before its first report made the folder).
    if std::fs::symlink_metadata(&folder).is_err() {
        writeln!(
            out,
            "\nNo report has been written for this app yet, so there is no checklist before going live to tick. \
             Write the report with `sv report`, then run `sv review` again to tick its lines."
        )?;
        return Ok(());
    }
    let lines = match checklist_lines(&folder) {
        Ok(lines) => lines,
        Err(why) => {
            writeln!(
                out,
                "\nThe checklist before going live was not offered: no report sv can show it wrote was read in {} \
                 ({why}). Write the report with `sv report`, then run `sv review` again to tick its lines.",
                folder.display()
            )?;
            return Ok(());
        }
    };
    let waiting = to_tick(&lines, manifest);
    not_offered(&lines, out)?;
    if waiting.is_empty() {
        return Ok(());
    }
    writeln!(
        out,
        "\nThe checklist before going live: {} not yet ticked.",
        match waiting.len() {
            1 => "1 thing to do is".to_owned(),
            n => format!("{n} things to do are"),
        }
    )?;
    Meaning {
        saying: "you have done what the line says, for the live app.".to_owned(),
        not_saying:
            "that a requirement is met. A tick is not a check, and counts toward no requirement."
                .to_owned(),
        changes: "the next checklist shows the line ticked, with today's date. Nothing else."
            .to_owned(),
        lasts: "until the line's words change. Nobody checks that it is still so.".to_owned(),
    }
    .show(out)?;
    let total = waiting.len();
    for (n, line) in waiting.into_iter().enumerate() {
        writeln!(
            out,
            "\n[{} of {total}] {}{}",
            n + 1,
            shown(&line.what),
            if line.requirements.is_empty() {
                String::new()
            } else {
                format!(" (about {})", line.requirements.join(", "))
            }
        )?;
        let ticked = loop {
            let Some(answer) = ask(
                input,
                out,
                "Type `owner` if you have done this and it is your app, to tick it; or press Enter to leave it.\n> ",
            )?
            else {
                return Ok(());
            };
            if meaning::left(
                &answer,
                out,
                "Left as it is.",
                "look at your host's settings, or at the live site, for what the line names; before-going-live.md has \
                 the command where there is one.",
            )? {
                break false;
            }
            if answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
                break true;
            }
            writeln!(
                out,
                "  Only the app's owner ticks the checklist. Type `owner` if that is you."
            )?;
        };
        if !ticked {
            continue;
        }
        let mut entry = sv_manifest::ChecklistDone {
            key: line.key.clone(),
            what: line.what.clone(),
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::checklist_done_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        push_checklist_done(doc, &entry);
        let wanted = entry.key.clone();
        save(manifest_path, doc, &|m| {
            m.checklist_done.iter().any(|e| {
                e.key == wanted
                    && sv_check::seal::owner_recorded(
                        checker,
                        e.seal.as_deref(),
                        &sv_check::seal::checklist_done_fields(e),
                    )
                    .is_ok()
            })
        })?;
        writeln!(
            out,
            "  Ticked. The next checklist shows it done; it credits nothing."
        )?;
    }
    Ok(())
}

/// The lines that are not offered to tick, counted, with where each kind is settled instead.
fn not_offered(lines: &[Offered], out: &mut dyn Write) -> Result<()> {
    let questions = lines.iter().filter(|l| l.question).count();
    let found = lines.iter().filter(|l| !l.tick && !l.question).count();
    if questions > 0 {
        writeln!(
            out,
            "\n{questions} {} in the checklist decide whether a requirement applies to your app. They are answered in \
             stackvet.toml, by you or with your AI coding tool, and are not asked here.",
            if questions == 1 {
                "question"
            } else {
                "questions"
            }
        )?;
    }
    if found > 0 {
        writeln!(
            out,
            "\n{found} {} in the checklist {} about something the last report found. Fix it, and the next report shows \
             whether it is gone; or accept it as a risk, with a `[[finding-review]]` entry you then confirm here.",
            if found == 1 { "line" } else { "lines" },
            if found == 1 { "is" } else { "are" }
        )?;
    }
    Ok(())
}

/// A `[[checklist-done]]` entry, added after any there.
fn push_checklist_done(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::ChecklistDone) {
    let mut table = toml_edit::Table::new();
    table.insert("key", toml_edit::value(&entry.key));
    table.insert("what", toml_edit::value(&entry.what));
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    match doc
        .get_mut("checklist-done")
        .and_then(|item| item.as_array_of_tables_mut())
    {
        Some(tables) => tables.push(table),
        None => {
            let mut tables = toml_edit::ArrayOfTables::new();
            tables.push(table);
            doc.insert("checklist-done", toml_edit::Item::ArrayOfTables(tables));
        }
    }
}

#[cfg(test)]
#[path = "ticks_tests.rs"]
pub(super) mod tests;
