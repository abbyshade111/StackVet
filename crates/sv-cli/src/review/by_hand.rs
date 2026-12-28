//! A check made by hand, recorded from a prompt of its own (ADR-174, decision 3).
//!
//! The requirement, how to make the check, and what counts as the wrong answer are shown first, from
//! `data/human-checks.json`; then the person says what the check showed and types what they did and saw. `sv` never
//! writes that sentence. A check stackvet.toml already gives as the owner's is shown the same way, alone, never in the
//! list recorded at one `owner`, since a tool may have written it.

use super::*;
use sv_check::hand::{CURRENT_FOR_DAYS, DONE, PROBLEM};
use sv_check::lapses;

/// The shortest account of a check typed here: enough to say what was done and what it showed.
const LEAST_HOW_CHARS: usize = sv_check::review::LEAST_WHY_CHARS;

/// How many answers that name no check on the list are taken before going on.
const MISSES: usize = 3;

/// What signing a check by hand means, for one that showed `result`, made on `on`.
fn meaning(id: &str, on: Day) -> Meaning {
    Meaning {
        saying: format!(
            "you made this check of {id} yourself, on the app, and saw what the words beside it say."
        ),
        not_saying: "that sv checked it, or that more holds than what you looked at.".to_owned(),
        changes: format!(
            "`done` shows {id} as checked by hand by the owner, in those words, and a program that reads the report may \
             take it as your evidence. `problem` makes it something to fix."
        ),
        lasts: format!(
            "{CURRENT_FOR_DAYS} days, to {}; then `done` counts for nothing until you check again.",
            lapses::of_a_check(on).show()
        ),
    }
}

/// The requirement's own words and how to make its check, from the list.
fn how_to(id: &str, asked: &Asked, out: &mut dyn Write) -> Result<()> {
    if let Some(r) = asked.frameworks.as_ref().and_then(|f| f.get(id)) {
        writeln!(out, "  The requirement: {}", shown(&r.description))?;
    }
    if let Some(c) = asked.check(id) {
        writeln!(out, "  How to make the check: {}", one_space(&c.how))?;
    }
    Ok(())
}

fn one_space(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

const FIND_OUT: &str = "make the check as it says above, then run `sv review` again.";

/// Asks about a check stackvet.toml gives as the owner's: the seal to write, and the person's own words when they
/// typed them in place of those there. `None` when it is left.
pub(super) fn record_given(
    id: &str,
    given: &sv_manifest::HandCheck,
    what: &str,
    again: bool,
    asked: &Asked,
    asking: &mut Asking<'_>,
) -> Result<Option<(Option<String>, String)>> {
    let (key, today) = (asking.key, asking.today);
    let (input, out) = (&mut *asking.input, &mut *asking.out);
    writeln!(out, "{what}")?;
    how_to(id, asked, out)?;
    writeln!(out, "  {}", given_as_yours(again))?;
    let on = given.on.as_deref().and_then(Day::parse).unwrap_or(today);
    meaning(id, on).show(out)?;
    let mut own: Option<String> = None;
    loop {
        let Some(answer) = super::ask(
            input,
            out,
            "Type `owner` if you made this check and those words are right, to record it as yours; `edit` to put \
             them in your own words, or fix a typo, first; or press Enter to leave it as it is.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(&answer, out, "Left as it is.", FIND_OUT)? {
            return Ok(None);
        }
        if answer.eq_ignore_ascii_case("edit") {
            match own_words(
                own.as_deref().or(given.how.as_deref()).unwrap_or(""),
                input,
                out,
            )? {
                Some(words) => {
                    writeln!(out, "  It now says: \"{}\"", shown(&words))?;
                    own = Some(words);
                }
                None => writeln!(out, "  The words are as they were.")?,
            }
            continue;
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner gives these answers. Type `owner` if that is you; someone else who has looked \
                 can confirm the AI coding tool's answer instead."
            )?;
            continue;
        }
        let mut entry = given.clone();
        if own.is_some() {
            entry.how.clone_from(&own);
        }
        let seal = key
            .seal(&sv_check::seal::as_strs(
                &sv_check::seal::hand_check_fields(id, &entry),
            ))
            .map_err(anyhow::Error::msg)?;
        writeln!(out, "  Recorded as your own check.")?;
        return Ok(Some((own, seal)));
    }
}

/// What the person did and saw, typed by them, with `start` there to change; `None` when they leave it.
pub(super) fn own_words(
    start: &str,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<String>> {
    let mut start = start.to_owned();
    loop {
        let Some(words) = editor::words(
            input,
            out,
            "What you did, and what you saw, in one line. To leave it, press Enter with nothing there.",
            &start,
        )?
        else {
            return Ok(None);
        };
        if words.is_empty() || meaning::unsure(&words) {
            return Ok(None);
        }
        if sv_check::hand::from_a_tick(Some(&words)) || words.chars().count() < LEAST_HOW_CHARS {
            writeln!(
                out,
                "  That is the whole of the evidence, so it has to say what you did and what you saw, in at least \
                 {LEAST_HOW_CHARS} characters."
            )?;
            // What was typed stays there to add to; a tick's words, which are not the person's, do not.
            start = if sv_check::hand::from_a_tick(Some(&words)) {
                String::new()
            } else {
                words
            };
            continue;
        }
        return Ok(Some(words));
    }
}

/// The checks only a person can make that have none recorded: those the last sealed report lists, and those a tick
/// recorded before ADR-174 or that are out of date.
pub(super) fn waiting(
    app_dir: &Path,
    manifest: &sv_manifest::Manifest,
    asked: &Asked,
    today: Day,
) -> Vec<String> {
    let stale = |h: &sv_manifest::HandCheck| {
        sv_check::hand::from_a_tick(h.how.as_deref())
            || (h.result == DONE
                && h.on
                    .as_deref()
                    .and_then(Day::parse)
                    .is_some_and(|on| lapses::lapsed(lapses::of_a_check(on), today)))
    };
    let report = sealed_report(&app_dir.join(sv_frameworks::names::REPORT_DIR)).ok();
    // An old tick could be on a requirement that does not apply (a question signed the one it decides on), and nobody is
    // to be asked to check a thing the app does not have. With no report to say, each is offered.
    let applies = |id: &str| renew::applies(report.as_ref(), id);
    let listed: Vec<String> = report
        .as_ref()
        .and_then(|r| {
            // The ids, or the entries themselves where one differs from its question (`sv_report::json`).
            let listed = r
                .get("only_you_can_check_ids")
                .or_else(|| r.get("only_you_can_check"))?
                .as_array()?;
            Some(
                listed
                    .iter()
                    .filter_map(|i| i.as_str().or_else(|| i.get("id")?.as_str()))
                    .map(str::to_owned)
                    .collect(),
            )
        })
        .unwrap_or_default();
    let mut ids: Vec<String> = manifest
        .checked_by_hand
        .iter()
        .filter(|(id, h)| stale(h) && applies(id))
        .map(|(id, _)| id.clone())
        .chain(
            listed
                .into_iter()
                .filter(|id| !manifest.checked_by_hand.contains_key(id)),
        )
        .filter(|id| asked.check(id).is_some())
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    ids
}

/// Lists the checks only the person can make, and records the ones they say they have made, each from its own prompt.
pub(super) fn offer(app_dir: &Path, asking: &mut Asking<'_>) -> Result<()> {
    let asked = Asked::load();
    let mut left = waiting(app_dir, asking.manifest, &asked, asking.today);
    // Those that count today and are about to stop, which are made again before they do (ADR-180).
    let ending: Vec<(String, Day)> =
        renew::due(app_dir, asking.manifest, asking.checker, asking.today)
            .into_iter()
            .filter_map(|d| match d.which {
                Waiting::HandAnswer(id) if !left.contains(&id) && asked.check(&id).is_some() => {
                    Some((id, d.last))
                }
                _ => None,
            })
            .collect();
    if !ending.is_empty() {
        writeln!(
            asking.out,
            "\nChecks by hand to make again: {} about to stop counting.",
            ending.len()
        )?;
        for (id, last) in &ending {
            let title = asked.check(id).map(|c| c.title.as_str()).unwrap_or("");
            writeln!(
                asking.out,
                "  {id} — {title} (counts until the end of {})",
                last.show()
            )?;
        }
    }
    if !left.is_empty() {
        writeln!(
            asking.out,
            "\nChecks only you can make: {} with none recorded that counts.",
            left.len()
        )?;
    }
    for id in &left {
        let title = asked.check(id).map(|c| c.title.as_str()).unwrap_or("");
        let ticked = asking
            .manifest
            .checked_by_hand
            .get(id)
            .is_some_and(|h| sv_check::hand::from_a_tick(h.how.as_deref()));
        writeln!(
            asking.out,
            "  {id} — {title}{}",
            if ticked {
                " (recorded from a tick before 28 December 2026, which no longer counts)"
            } else {
                ""
            }
        )?;
    }
    left.splice(0..0, ending.into_iter().map(|(id, _)| id));
    let mut misses = 0;
    while !left.is_empty() && misses < MISSES {
        let Some(typed) = super::ask(
            asking.input,
            asking.out,
            &format!(
                "\nType the id of a check you have made, or want to read about, such as `{}`; or press Enter to go \
                 on.\n> ",
                left[0]
            ),
        )?
        else {
            return Ok(());
        };
        if typed.is_empty() || meaning::unsure(&typed) {
            return Ok(());
        }
        let Some(at) = left.iter().position(|id| id.eq_ignore_ascii_case(&typed)) else {
            misses += 1;
            writeln!(asking.out, "  That is not the id of a check on the list.")?;
            continue;
        };
        misses = 0;
        if record_new(&left[at].clone(), &asked, asking)? {
            left.remove(at);
        }
    }
    Ok(())
}

/// Records one check the person has just made; whether it was.
fn record_new(id: &str, asked: &Asked, asking: &mut Asking<'_>) -> Result<bool> {
    let (today, key, checker) = (asking.today, asking.key, asking.checker);
    let (input, out) = (&mut *asking.input, &mut *asking.out);
    writeln!(out, "\n{}", asked.about(id, None))?;
    how_to(id, asked, out)?;
    meaning(id, today).show(out)?;
    let result = loop {
        let Some(typed) = super::ask(
            input,
            out,
            "What did your check show? Type `done` if it held, `problem` if it did not; or press Enter if you have not \
             made it.\n> ",
        )?
        else {
            return Ok(false);
        };
        if meaning::left(&typed, out, "Left as it is.", FIND_OUT)? {
            return Ok(false);
        }
        match [DONE, PROBLEM]
            .into_iter()
            .find(|r| typed.eq_ignore_ascii_case(r))
        {
            Some(result) => break result,
            None => writeln!(out, "  Type `done`, `problem`, or press Enter.")?,
        }
    };
    let Some(how) = own_words("", input, out)? else {
        writeln!(out, "  Left as it is.")?;
        return Ok(false);
    };
    let reviewer = if id == SEPARATE_REVIEW && result == DONE {
        match who_reviewed(input, out)? {
            Some(who) => Some(who.to_owned()),
            None => return Ok(false),
        }
    } else {
        None
    };
    let mut entry = sv_manifest::HandCheck {
        reviewer,
        result: result.to_owned(),
        on: Some(today.show()),
        by: Some(sv_check::design::OWNER.to_owned()),
        how: Some(how),
        confirmed: None,
        seal: None,
    };
    loop {
        writeln!(
            out,
            "  To be signed as yours, dated {}: {id}, {result}: \"{}\"",
            today.show(),
            shown(entry.how.as_deref().unwrap_or(""))
        )?;
        let Some(typed) = super::ask(
            input,
            out,
            "Type `owner` if this is your app and that is what you did and saw, to sign it; `edit` to fix it \
             first; or press Enter to leave it.\n> ",
        )?
        else {
            return Ok(false);
        };
        if meaning::left(&typed, out, "Left as it is.", FIND_OUT)? {
            return Ok(false);
        }
        if typed.eq_ignore_ascii_case("edit") {
            if let Some(words) = own_words(entry.how.as_deref().unwrap_or(""), input, out)? {
                entry.how = Some(words);
            }
            continue;
        }
        if typed.eq_ignore_ascii_case(sv_check::design::OWNER) {
            break;
        }
        writeln!(
            out,
            "  Only the app's owner signs a check here. Type `owner` if that is you."
        )?;
    }
    entry.seal = Some(
        key.seal(&sv_check::seal::as_strs(
            &sv_check::seal::hand_check_fields(id, &entry),
        ))
        .map_err(anyhow::Error::msg)?,
    );
    set_hand_check(asking.doc, id, &entry);
    save(asking.manifest_path, asking.doc, &|m| {
        counts(m, &Waiting::HandAnswer(id.to_owned()), checker)
    })?;
    writeln!(asking.out, "  Recorded as your own check of {id}, today.")?;
    Ok(true)
}

/// A `[checked-by-hand]` entry for `id`, written whole; the table is made when there is none.
fn set_hand_check(doc: &mut toml_edit::DocumentMut, id: &str, entry: &sv_manifest::HandCheck) {
    let mut table = toml_edit::Table::new();
    table.insert("result", toml_edit::value(&entry.result));
    for (name, value) in [
        ("on", &entry.on),
        ("by", &entry.by),
        ("how", &entry.how),
        ("reviewer", &entry.reviewer),
        ("seal", &entry.seal),
    ] {
        if let Some(value) = value {
            table.insert(name, toml_edit::value(value));
        }
    }
    if doc
        .get("checked-by-hand")
        .and_then(|i| i.as_table())
        .is_none()
    {
        let mut outer = toml_edit::Table::new();
        outer.set_implicit(true);
        doc.insert("checked-by-hand", toml_edit::Item::Table(outer));
    }
    if let Some(outer) = doc
        .get_mut("checked-by-hand")
        .and_then(|i| i.as_table_mut())
    {
        outer.insert(id, toml_edit::Item::Table(table));
    }
}

#[cfg(test)]
#[path = "by_hand_tests.rs"]
mod tests;
