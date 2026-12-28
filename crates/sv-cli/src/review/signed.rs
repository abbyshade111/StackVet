//! What was signed, said back, and the way to change it or take it back (ADR-175).
//!
//! What counts as signed is read from the files, never kept by the prompts: every statement with a seal that holds
//! here, and, for one sitting, every one whose seal was not there when it began. A prompt added later is in the list
//! without having to say so. Nothing here signs: a changed entry goes back through the prompt that made it.

use super::*;
use std::collections::BTreeSet;

type Files = [(sv_check::notes::Catalog, PathBuf)];

/// How many answers that name nothing on the list are taken before going on.
const MISSES: usize = 3;

/// Which entry a statement is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Held {
    Entry(Waiting),
    /// A line of the checklist ticked, by its key.
    Tick(String),
}

/// One statement with a seal that holds here, in a sentence.
struct Statement {
    held: Held,
    said: String,
    seal: String,
    /// Whether a tick recorded it, in words `sv` wrote: there is nothing of the person's in it to put right.
    from_a_tick: bool,
}

impl Statement {
    /// Whether it holds words the person can put right and sign again.
    fn has_words(&self) -> bool {
        !self.from_a_tick
            && matches!(
                self.held,
                Held::Entry(
                    Waiting::Finding(_)
                        | Waiting::HandAnswer(_)
                        | Waiting::Confirmation { .. }
                        | Waiting::Notes(..)
                )
            )
    }
}

/// The files as they were when the sitting began, and the seals in them that held.
pub(super) struct Start {
    manifest: String,
    files: Vec<Option<String>>,
    seals: BTreeSet<String>,
}

impl Start {
    pub(super) fn now(manifest_path: &Path, files: &Files, checker: &Checker) -> Result<Start> {
        Ok(Start {
            manifest: read(manifest_path)?,
            files: files
                .iter()
                .map(|(_, path)| notes_text(path))
                .collect::<Result<_>>()?,
            seals: statements(&sv_manifest::Manifest::load(manifest_path)?, files, checker)?
                .into_iter()
                .map(|s| s.seal)
                .collect(),
        })
    }
}

fn read(path: &Path) -> Result<String> {
    sv_frameworks::plain::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))
}

fn parsed(text: &str, path: &Path) -> Result<toml_edit::DocumentMut> {
    text.parse()
        .with_context(|| format!("reading {}", path.display()))
}

/// Whether anything here holds a seal that counts on this computer.
pub(super) fn any(
    manifest: &sv_manifest::Manifest,
    files: &Files,
    checker: &Checker,
) -> Result<bool> {
    Ok(!statements(manifest, files, checker)?.is_empty())
}

/// Every statement with a seal that holds here, in the order the files have them.
fn statements(
    manifest: &sv_manifest::Manifest,
    files: &Files,
    checker: &Checker,
) -> Result<Vec<Statement>> {
    let mut all = Vec::new();
    let mut add = |held: Held, seal: Option<&String>, said: String| {
        if let Some(seal) = seal {
            all.push(Statement {
                from_a_tick: matches!(
                    &held,
                    Held::Entry(Waiting::HandAnswer(id))
                        if sv_check::hand::from_a_tick(manifest.checked_by_hand[id].how.as_deref())
                ),
                held,
                said,
                seal: seal.clone(),
            });
        }
    };
    let holds = |which: &Waiting| counts(manifest, which, checker);
    let signed = |on: Option<&str>| shown(on.unwrap_or("a day that was not recorded"));
    let quoted = |words: Option<&str>| format!("\"{}\"", shown(words.unwrap_or("")));
    for (i, e) in manifest.finding_review.iter().enumerate() {
        let which = Waiting::Finding(i);
        if holds(&which) {
            let what = match e.verdict.as_str() {
                sv_check::review::FALSE_ALARM => "is a false alarm",
                sv_check::review::ACCEPTED_RISK => "is a risk accepted for now",
                _ => "is real, and counts",
            };
            let said = format!(
                "The finding {} in {} {what}: {} Signed as {}.",
                shown(&e.rule),
                shown(&e.file),
                quoted(Some(&e.why)),
                shown(e.by.as_deref().unwrap_or("nobody named"))
            );
            add(Held::Entry(which), e.seal.as_ref(), said);
        }
    }
    for (i, e) in manifest.left_out.iter().enumerate() {
        let which = Waiting::LeftOut(i);
        if holds(&which) {
            let said = format!(
                "The folder {} is left out of the checks: {}",
                shown(&e.folder),
                quoted(Some(&e.why))
            );
            add(Held::Entry(which), e.seal.as_ref(), said);
        }
    }
    for (id, a) in &manifest.design {
        let which = Waiting::DesignAnswer(id.clone());
        if a.by.as_deref() == Some(sv_check::design::OWNER) && holds(&which) {
            let said = format!(
                "Your answer to {id}, signed on {}, is: {}.",
                signed(a.on.as_deref()),
                shown(&a.answer)
            );
            add(Held::Entry(which), a.seal.as_ref(), said);
        }
    }
    for (id, h) in &manifest.checked_by_hand {
        let which = Waiting::HandAnswer(id.clone());
        if h.by.as_deref() == Some(sv_check::design::OWNER) && holds(&which) {
            let said = if sv_check::hand::from_a_tick(h.how.as_deref()) {
                format!(
                    "A check of {id} by hand, recorded from a tick before 28 December 2026, which counts for nothing \
                     now."
                )
            } else {
                format!(
                    "You checked {id} by hand on {}: {}, {}",
                    shown(h.on.as_deref().unwrap_or("a day not said")),
                    shown(&h.result),
                    quoted(h.how.as_deref())
                )
            };
            add(Held::Entry(which), h.seal.as_ref(), said);
        }
    }
    let confirmed = manifest
        .design
        .iter()
        .filter_map(|(id, a)| Some(("design", id, a.confirmed.as_ref()?)))
        .chain(
            manifest
                .checked_by_hand
                .iter()
                .filter_map(|(id, h)| Some(("checked-by-hand", id, h.confirmed.as_ref()?))),
        );
    for (section, id, c) in confirmed {
        let which = Waiting::Confirmation {
            section,
            id: id.clone(),
        };
        if holds(&which) {
            let said = format!(
                "{} looked, and your AI coding tool's {} for {id} is right: {}",
                shown(c.by.as_deref().unwrap_or("Nobody named")),
                if section == "design" {
                    "answer"
                } else {
                    "check"
                },
                quoted(c.how.as_deref())
            );
            add(Held::Entry(which), c.seal.as_ref(), said);
        }
    }
    for (which, (catalog, path)) in files.iter().enumerate() {
        let Some(text) = notes_text(path)? else {
            continue;
        };
        let answers = sv_check::notes::read_answers(catalog, &text);
        for (id, who) in answers.answered() {
            let begins = {
                let prose = answers.prose_of(&id).unwrap_or_default();
                let line = prose.split_whitespace().collect::<Vec<_>>().join(" ");
                let short: String = line.chars().take(100).collect();
                if short.len() < line.len() {
                    format!("{short}...")
                } else {
                    short
                }
            };
            let (seal, on) = (answers.seal_of(&id), answers.day_of(&id));
            let by = match answers.name_of(&id) {
                Some(by) if by == sv_check::design::OWNER => "You".to_owned(),
                Some(by) => shown(&by),
                None => "A person whose name was not recorded".to_owned(),
            };
            match who {
                sv_check::notes::Writer::Owner if answers.recorded(&id, checker).is_ok() => add(
                    Held::Entry(Waiting::Notes(which, id.clone())),
                    seal.as_ref(),
                    format!(
                        "The section on {id} in {}, signed on {}, is your own answer: {}",
                        catalog.file,
                        signed(on.as_deref()),
                        quoted(Some(&begins))
                    ),
                ),
                sv_check::notes::Writer::AiTool if answers.confirmed(&id, checker).is_ok() => add(
                    Held::Entry(Waiting::NotesConfirm(which, id.clone())),
                    seal.as_ref(),
                    format!(
                        "{} read your AI coding tool's section on {id} in {}, on {}, and it is right: {}",
                        by,
                        catalog.file,
                        signed(on.as_deref()),
                        quoted(Some(&begins))
                    ),
                ),
                _ => {}
            }
        }
    }
    let whole = [
        (
            Waiting::Scope,
            manifest.scope_review.as_ref().map(|r| {
                let held = match &r.categories {
                    Some(c) if !c.is_empty() => c.join(", "),
                    Some(_) => "nothing about people".to_owned(),
                    None => "not answered".to_owned(),
                };
                let said = format!(
                    "Who uses the app ({}) and what it holds ({}).",
                    shown(&r.audience),
                    shown(&held)
                );
                (r.seal.as_ref(), said)
            }),
        ),
        (
            Waiting::NotOffered,
            manifest.account_changes_review.as_ref().map(|r| {
                let said = format!(
                    "The app does not offer these account changes: {}.",
                    shown(&r.not_offered.join(", "))
                );
                (r.seal.as_ref(), said)
            }),
        ),
        (
            Waiting::Public,
            // Those of its pages still listed: one added to the list since is not among what was signed.
            manifest.public_review.as_ref().map(|r| {
                let pages = sv_check::public_word::confirmed(manifest, checker);
                let said = format!(
                    "These pages are meant for everybody, signed in or not: {}.",
                    shown(&pages.join(", "))
                );
                (r.seal.as_ref(), said)
            }),
        ),
        (
            Waiting::Policy,
            manifest.policy_review.as_ref().map(|r| {
                (
                    r.seal.as_ref(),
                    "How soon you fix a known vulnerability in the app's packages, as `[policy]` in stackvet.toml says."
                        .to_owned(),
                )
            }),
        ),
        (
            Waiting::Capabilities,
            manifest.capabilities_review.as_ref().map(|r| {
                let said = format!(
                    "What the app does and does not do: {} answers under `[capabilities]`.",
                    r.answers.len()
                );
                (r.seal.as_ref(), said)
            }),
        ),
    ];
    for (which, entry) in whole {
        // A page listed since leaves the list waiting, and what was signed for the others still counts.
        let holds = match which {
            Waiting::Public => !sv_check::public_word::confirmed(manifest, checker).is_empty(),
            _ => holds(&which),
        };
        if let Some((seal, said)) = entry
            && holds
        {
            add(Held::Entry(which), seal, said);
        }
    }
    for e in &manifest.checklist_done {
        let sealed = sv_check::seal::owner_recorded(
            checker,
            e.seal.as_deref(),
            &sv_check::seal::checklist_done_fields(e),
        );
        if sealed.is_ok() {
            let said = format!("Done before going live, a note only: {}", shown(&e.what));
            add(Held::Tick(e.key.clone()), e.seal.as_ref(), said);
        }
    }
    Ok(all)
}

/// Lists what was signed, in this sitting when `start` says how it began, or ever when it does not, and changes or takes
/// back what the person names, until they press Enter.
pub(super) fn go_through(
    app_dir: &Path,
    files: &Files,
    start: Option<&Start>,
    asking: &mut Asking<'_>,
) -> Result<()> {
    let listed = || -> Result<Vec<Statement>> {
        let manifest = sv_manifest::Manifest::load(asking.manifest_path)?;
        let mut all = statements(&manifest, files, asking.checker)?;
        all.retain(|s| start.is_none_or(|b| !b.seals.contains(&s.seal)));
        Ok(all)
    };
    let mut signed = listed()?;
    let mut again = true;
    let mut misses = 0;
    let (input, out) = (&mut *asking.input, &mut *asking.out);
    while !signed.is_empty() && misses < MISSES {
        if again {
            say_list(&signed, start.is_some(), out)?;
        }
        again = false;
        let Some(typed) = ask(
            input,
            out,
            "Type a number to change it or take it back, `all` to take every one of them back; or press Enter to keep \
             them.\n> ",
        )?
        else {
            return Ok(());
        };
        if typed.is_empty() || meaning::unsure(&typed) {
            writeln!(out, "  Kept as signed.")?;
            return Ok(());
        }
        let one = if typed.eq_ignore_ascii_case("all") {
            None
        } else if let Some(s) = typed
            .parse::<usize>()
            .ok()
            .and_then(|n| signed.get(n.checked_sub(1)?))
        {
            Some(s)
        } else {
            misses += 1;
            writeln!(
                out,
                "  That is not a number on the list. It has {}.",
                signed.len()
            )?;
            continue;
        };
        misses = 0;
        let backs: Vec<&Statement> = match one {
            None => signed.iter().collect(),
            Some(s) => {
                writeln!(out, "\n  {}", s.said)?;
                match what_to_do(s, input, out)? {
                    None => return Ok(()),
                    Some(Do::Keep) => {
                        writeln!(out, "  Kept as signed.")?;
                        continue;
                    }
                    Some(Do::Change) => {
                        again = change(
                            app_dir,
                            &s.held,
                            files,
                            &mut Asking {
                                manifest: asking.manifest,
                                manifest_path: asking.manifest_path,
                                doc: &mut *asking.doc,
                                today: asking.today,
                                key: asking.key,
                                checker: asking.checker,
                                input: &mut *input,
                                out: &mut *out,
                            },
                        )?;
                        if !again {
                            writeln!(
                                out,
                                "  Not signed again, so it stands as you signed it, in the words it had."
                            )?;
                        }
                        signed = listed()?;
                        continue;
                    }
                    Some(Do::Back) => vec![s],
                }
            }
        };
        if !sure(&backs, start.is_some(), input, out)? {
            writeln!(out, "  Kept as signed.")?;
            continue;
        }
        for s in &backs {
            take_back(s, files, start, asking.manifest_path, asking.checker)?;
        }
        writeln!(
            out,
            "  Taken back: {}. A report or an export already handed on still says it was signed, and git still holds \
             any version you committed.",
            if backs.len() == 1 {
                "1 statement".to_owned()
            } else {
                format!("{} statements", backs.len())
            }
        )?;
        signed = listed()?;
        again = true;
    }
    Ok(())
}

fn say_list(signed: &[Statement], sitting: bool, out: &mut dyn Write) -> Result<()> {
    writeln!(
        out,
        "\n{}",
        match (sitting, signed.len()) {
            (true, 1) => "You signed 1 statement just now:".to_owned(),
            (true, n) => format!("You signed {n} statements just now:"),
            (false, 1) => "1 statement is signed here, and counts on this computer:".to_owned(),
            (false, n) => format!("{n} statements are signed here, and count on this computer:"),
        }
    )?;
    for (i, s) in signed.iter().enumerate() {
        writeln!(out, "  {}. {}", i + 1, s.said)?;
    }
    writeln!(out)?;
    Ok(())
}

enum Do {
    Change,
    Back,
    Keep,
}

/// What the person wants done with one statement; `None` at the end of input.
fn what_to_do(
    statement: &Statement,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<Do>> {
    let words = statement.has_words();
    loop {
        let Some(typed) = ask(
            input,
            out,
            if words {
                "Type `edit` to change the words and sign it again, `back` to take it back; or press Enter to keep it.\n> "
            } else {
                "Type `back` to take it back; or press Enter to keep it.\n> "
            },
        )?
        else {
            return Ok(None);
        };
        return Ok(Some(match typed.to_ascii_lowercase().as_str() {
            "back" => Do::Back,
            "edit" if words => Do::Change,
            _ if typed.is_empty() || meaning::unsure(&typed) => Do::Keep,
            _ => continue,
        }));
    }
}

/// Says what taking these back leaves, and asks. One signed in this sitting goes back to what the file held, so only
/// `all` is asked about; for one signed before, what it was is not known, and something may be removed.
fn sure(
    backs: &[&Statement],
    sitting: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<bool> {
    if sitting && backs.len() == 1 {
        return Ok(true);
    }
    if !sitting {
        let gone = backs.iter().filter(|s| removed_whole(&s.held)).count();
        let kept = backs.len() - gone;
        if gone > 0 {
            writeln!(
                out,
                "  {} removed from stackvet.toml, words and all, holding nothing but your word.",
                match (gone, kept) {
                    (1, 0) => "This entry is".to_owned(),
                    (1, _) => "1 of these is".to_owned(),
                    (n, _) => format!("{n} of these are"),
                }
            )?;
        }
        if kept > 0 {
            writeln!(
                out,
                "  {} in the file without a signature, as a proposal `sv review` asks about again.",
                match (kept, gone) {
                    (1, 0) => "This entry stays".to_owned(),
                    (1, _) => "1 of these stays".to_owned(),
                    (n, _) => format!("{n} of these stay"),
                }
            )?;
        }
    }
    let Some(typed) = ask(
        input,
        out,
        &format!(
            "Take back {}? Type `yes`, or press Enter to keep {}.\n> ",
            if backs.len() == 1 {
                "this one".to_owned()
            } else {
                format!("all {}", backs.len())
            },
            if backs.len() == 1 { "it" } else { "them" }
        ),
    )?
    else {
        return Ok(false);
    };
    Ok(typed.eq_ignore_ascii_case("yes"))
}

/// Whether taking back an entry signed in an earlier sitting removes it: it exists only as the person's word.
fn removed_whole(held: &Held) -> bool {
    !matches!(
        held,
        Held::Entry(
            Waiting::Finding(_)
                | Waiting::LeftOut(_)
                | Waiting::DesignAnswer(_)
                | Waiting::Notes(..)
                | Waiting::NotesConfirm(..)
        )
    )
}

/// Takes one statement back: as the file held it when the sitting began, or, for one signed before, as what claims least.
/// Saved only if its seal is then nowhere among those that hold.
fn take_back(
    statement: &Statement,
    files: &Files,
    start: Option<&Start>,
    manifest_path: &Path,
    checker: &Checker,
) -> Result<()> {
    let gone = |manifest: &sv_manifest::Manifest| {
        statements(manifest, files, checker)
            .is_ok_and(|all| all.iter().all(|s| s.seal != statement.seal))
    };
    if let Held::Entry(Waiting::Notes(which, id) | Waiting::NotesConfirm(which, id)) =
        &statement.held
    {
        let (catalog, path) = &files[*which];
        let text = notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
        let back = match start {
            Some(start) => start.files[*which]
                .as_deref()
                .and_then(|was| sv_check::notes::with_section_from(catalog, &text, was, id)),
            None => sv_check::notes::without_seal_in(catalog, &text, id),
        }
        .context("the section is not where it was, so it was not taken back")?;
        return save_text(path, &back, &|| {
            sv_manifest::Manifest::load(manifest_path).is_ok_and(|m| gone(&m))
        });
    }
    let mut doc = parsed(&read(manifest_path)?, manifest_path)?;
    match start {
        Some(start) => restore(
            &mut doc,
            &parsed(&start.manifest, manifest_path)?,
            &statement.held,
        ),
        None => withdraw(&mut doc, &statement.held),
    }
    .context("it was not taken back")?;
    save(manifest_path, &doc, &gone)
}

/// The key of a review of the app as a whole, at the top of stackvet.toml.
fn whole_key(which: &Waiting) -> Option<&'static str> {
    Some(match which {
        Waiting::Scope => "scope-review",
        Waiting::NotOffered => "account-changes-review",
        Waiting::Public => "public-review",
        Waiting::Policy => "policy-review",
        Waiting::Capabilities => "capabilities-review",
        _ => return None,
    })
}

/// Puts the entry back as `was`, the file when the sitting began, has it.
fn restore(
    doc: &mut toml_edit::DocumentMut,
    was: &toml_edit::DocumentMut,
    held: &Held,
) -> Result<()> {
    match held {
        Held::Entry(Waiting::Finding(i)) => put_listed(doc, was, "finding-review", *i, "file"),
        Held::Entry(Waiting::LeftOut(i)) => put_listed(doc, was, "left-out", *i, "folder"),
        Held::Entry(Waiting::Confirmation { section, id }) => {
            put(doc, was, &[section, id, "confirmed"])
        }
        Held::Entry(Waiting::DesignAnswer(id)) => {
            put(doc, was, &["design", id, "seal"])?;
            put(doc, was, &["design", id, "on"])
        }
        Held::Entry(Waiting::HandAnswer(id)) => put(doc, was, &["checked-by-hand", id]),
        Held::Entry(which) => put(
            doc,
            was,
            &[whole_key(which).context("not in stackvet.toml")?],
        ),
        Held::Tick(key) => remove_tick(doc, key),
    }
}

/// Leaves the entry claiming least, for one whose state before it was signed is not known.
fn withdraw(doc: &mut toml_edit::DocumentMut, held: &Held) -> Result<()> {
    let nothing = toml_edit::DocumentMut::new();
    match held {
        Held::Entry(Waiting::Finding(i)) => {
            listed_table(doc, "finding-review", *i)?.remove("seal");
            Ok(())
        }
        Held::Entry(Waiting::LeftOut(i)) => {
            listed_table(doc, "left-out", *i)?.remove("seal");
            Ok(())
        }
        // Put back as a file that holds nothing has it: gone.
        other => restore(doc, &nothing, other),
    }
}

/// Puts what `was` has at `path` into `doc`, or takes it out where `was` has nothing there.
fn put(
    doc: &mut toml_edit::DocumentMut,
    was: &toml_edit::DocumentMut,
    path: &[&str],
) -> Result<()> {
    let before = path
        .iter()
        .try_fold(was.as_item(), |at, key| at.get(key))
        .cloned();
    let (last, parents) = path.split_last().context("no path")?;
    let mut at = doc.as_item_mut();
    for key in parents {
        at = at
            .get_mut(key)
            .with_context(|| format!("{} is not where it was", path.join(" ")))?;
    }
    let table = at
        .as_table_like_mut()
        .with_context(|| format!("{} is not where it was", path.join(" ")))?;
    match before {
        Some(item) => {
            table.insert(last, item);
        }
        None => {
            table.remove(last);
        }
    }
    Ok(())
}

/// Puts the `i`th entry of a list back as `was` has it, when both are about the same thing: the file may have been
/// changed by hand since, and another entry must never be written over.
fn put_listed(
    doc: &mut toml_edit::DocumentMut,
    was: &toml_edit::DocumentMut,
    list: &str,
    i: usize,
    named: &str,
) -> Result<()> {
    let mut was = was.clone();
    let before = listed_table(&mut was, list, i)?;
    let now = listed_table(doc, list, i)?;
    let name =
        |t: &dyn toml_edit::TableLike| t.get(named).and_then(|n| n.as_str()).map(str::to_owned);
    if name(before) != name(now) {
        bail!("the entry is not where it was");
    }
    let keys: Vec<String> = now.iter().map(|(k, _)| k.to_owned()).collect();
    for key in keys {
        if before.get(&key).is_none() {
            now.remove(&key);
        }
    }
    let fields: Vec<(String, toml_edit::Item)> = before
        .iter()
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect();
    for (key, value) in fields {
        now.insert(&key, value);
    }
    Ok(())
}

/// Takes the tick for the line `key` out, and the list with it when it was the only one.
fn remove_tick(doc: &mut toml_edit::DocumentMut, key: &str) -> Result<()> {
    let is_it = |k: Option<&str>| k == Some(key);
    let left = match doc.get_mut("checklist-done") {
        Some(toml_edit::Item::ArrayOfTables(tables)) => {
            tables.retain(|t| !is_it(t.get("key").and_then(|k| k.as_str())));
            tables.len()
        }
        Some(toml_edit::Item::Value(toml_edit::Value::Array(array))) => {
            array.retain(|v| {
                !is_it(
                    v.as_inline_table()
                        .and_then(|t| t.get("key"))
                        .and_then(|k| k.as_str()),
                )
            });
            array.len()
        }
        _ => bail!("the tick is not where it was"),
    };
    if left == 0 {
        doc.remove("checklist-done");
    }
    Ok(())
}

/// Puts the words of a signed entry on the line to be changed, then asks its own question about it again. Whether it was
/// signed again; if not, the entry stands as it was signed, since the file is written only then.
fn change(app_dir: &Path, held: &Held, files: &Files, asking: &mut Asking<'_>) -> Result<bool> {
    let manifest = sv_manifest::Manifest::load(asking.manifest_path)?;
    let mut doc = parsed(&read(asking.manifest_path)?, asking.manifest_path)?;
    let (path, today, key, checker) = (
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let Held::Entry(which) = held else {
        return Ok(false);
    };
    let changed = |before: &str, now: &Option<String>| {
        now.as_deref()
            .is_some_and(|n| !n.is_empty() && n != shown(before))
    };
    match which {
        Waiting::Finding(i) => {
            let entry = &manifest.finding_review[*i];
            let words = editor::words(
                asking.input,
                asking.out,
                "Your reason, in one line: what you looked at, and what it showed.",
                &entry.why,
            )?;
            if !changed(&entry.why, &words) {
                return Ok(false);
            }
            let entry = sv_manifest::FindingReview {
                why: words.unwrap_or_default(),
                seal: None,
                ..entry.clone()
            };
            let rules = sv_check::secrets::SecretRules::shared().map_err(anyhow::Error::msg)?;
            let Some(recorded) =
                record_finding(app_dir, &entry, rules, today, key, asking.input, asking.out)?
            else {
                return Ok(false);
            };
            set_finding(&mut doc, *i, &recorded)?;
        }
        Waiting::HandAnswer(id) => {
            let before = manifest.checked_by_hand[id].how.clone().unwrap_or_default();
            let words = by_hand::own_words(&before, asking.input, asking.out)?;
            if !changed(&before, &words) {
                return Ok(false);
            }
            let mut now = manifest.clone();
            if let Some(h) = now.checked_by_hand.get_mut(id) {
                h.how.clone_from(&words);
                h.seal = None;
            }
            let asked = Asked::load();
            let (what, _) = own_what(which, &now, files, today, &asked)?;
            let Some((own, seal)) =
                by_hand::record_given(id, &now.checked_by_hand[id], &what, true, &asked, asking)?
            else {
                return Ok(false);
            };
            let how = own.or(words).unwrap_or_default();
            set_field(&mut doc, "checked-by-hand", id, "how", &how)?;
            set_seal(&mut doc, "checked-by-hand", id, &seal)?;
        }
        Waiting::Confirmation { section, id } => {
            let (mut confirmed, current) = confirmation_of(&manifest, section, id);
            let before = confirmed.how.clone().unwrap_or_default();
            let words = editor::words(
                asking.input,
                asking.out,
                "What you looked at or tried, and what you saw, in one line.",
                &before,
            )?;
            if !changed(&before, &words) {
                return Ok(false);
            }
            confirmed.how = words;
            confirmed.seal = None;
            let Some(c) = record_confirmation(section, id, &confirmed, &current, asking)? else {
                return Ok(false);
            };
            set_confirmation(&mut doc, section, id, &c)?;
        }
        Waiting::Notes(file, id) => return change_notes((*file, id), &manifest, files, asking),
        _ => return Ok(false),
    }
    save(path, &doc, &|m| counts(m, which, checker))?;
    Ok(true)
}

/// The same for an answer in a notes file, whose lines are changed in the file and then asked about. The file is put
/// back as it was unless the new words are signed.
fn change_notes(
    (file, id): (usize, &String),
    manifest: &sv_manifest::Manifest,
    files: &Files,
    asking: &mut Asking<'_>,
) -> Result<bool> {
    let (catalog, path) = &files[file];
    let before = notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
    let which = Waiting::Notes(file, id.clone());
    let signed = (|| -> Result<bool> {
        let asked = Asked::load();
        loop {
            edit_notes(&files[file], id, asking.input, asking.out)?;
            if notes_text(path)?.as_deref() == Some(before.as_str()) {
                return Ok(false);
            }
            let (what, fields) = own_what(&which, manifest, files, asking.today, &asked)?;
            match record_own(
                &what,
                &fields,
                (&meaning::own(&which), &asked.find_out(&which)),
                (true, true),
                asking.key,
                asking.input,
                asking.out,
            )? {
                Own::Signed(seal) => {
                    apply_own(
                        &which,
                        (&seal, asking.today),
                        asking.manifest_path,
                        asking.doc,
                        files,
                        asking.checker,
                    )?;
                    return Ok(true);
                }
                Own::Edit => {}
                Own::Left => return Ok(false),
            }
        }
    })();
    if !matches!(signed, Ok(true)) && notes_text(path)?.as_deref() != Some(before.as_str()) {
        save_text(path, &before, &|| {
            notes_text(path).ok().flatten().as_deref() == Some(before.as_str())
        })?;
    }
    signed
}

#[cfg(test)]
#[path = "signed_tests.rs"]
pub(super) mod tests;
