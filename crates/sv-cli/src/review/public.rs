//! The pages `[stack.run.users] public` lists as meant for everybody, shown for the app's owner to confirm (ADR-176). The
//! AI coding tool writes the list and may have left the sign-in check off one of the pages, so each is shown with the
//! route in the code it stands for, and any check written on that route.

use super::*;
use sv_check::public_word;

/// Whether the list has a page the owner has not confirmed.
pub(super) fn waiting(manifest: &sv_manifest::Manifest, checker: &Checker) -> bool {
    !public_word::listed(manifest).is_empty() && !counts(manifest, &Waiting::Public, checker)
}

/// Asks about the list, and saves the confirmation when the owner gives it.
pub(super) fn confirm(app_dir: &Path, asking: &mut Asking<'_>, at: &str) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(out, "\n{at}: the pages meant for everybody.")?;
    if let Some(entry) = record(app_dir, manifest, today, key, input, out)? {
        set(doc, &entry);
        save(manifest_path, doc, &|m| {
            counts(m, &Waiting::Public, checker)
        })?;
    }
    Ok(())
}

/// What the code has at `page`, a line for each route it stands for.
fn in_the_code(routes: &[sv_check::route_guards::RouteLine], page: &str) -> Vec<String> {
    let serving = sv_check::unasked_routes::serving(routes, page);
    if serving.is_empty() {
        return vec![
            "no route sv read in the code serves it, so confirming it changes nothing".to_owned(),
        ];
    }
    serving
        .into_iter()
        .map(|route| {
            let place = format!(
                "{} {}, in {} line {}",
                shown(&route.method),
                shown(&sv_check::route_guards::shown_path(&route.path)),
                shown(&route.file),
                route.line
            );
            if route.guards.is_empty() {
                place
            } else {
                format!(
                    "{place}\n    LOOK FIRST: the code checks who may use this one: {}",
                    shown(&route.guards.join(", "))
                )
            }
        })
        .collect()
}

/// The entry to write, sealed, or `None` when the list is left unconfirmed.
fn record(
    app_dir: &Path,
    manifest: &sv_manifest::Manifest,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::PublicReview>> {
    let pages = public_word::listed(manifest);
    let routes = sv_check::route_guards::read_all(&sv_scan::files::Listing::of(app_dir));
    writeln!(
        out,
        "stackvet.toml says anybody may see these pages of your app, signed in or not. Your AI coding tool usually \
         writes this, and the same tool may have left the sign-in check off a page by mistake, so the list counts only \
         once you confirm it. Open each in a private browser window first. If one is not for everybody, press Enter, \
         take it off `public` in stackvet.toml, and run `sv review` again."
    )?;
    for page in &pages {
        writeln!(out, "  {}", shown(page))?;
        for line in in_the_code(&routes, page) {
            writeln!(out, "    {line}")?;
        }
    }
    meaning::public().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if this is your app and every page above is meant for everybody, to confirm; or press Enter \
             to leave the list unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "open each page in a private browser window, and ask whether you would show it to a stranger.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner knows who each page is for. Type `owner` if that is you."
            )?;
            continue;
        }
        let mut entry = sv_manifest::PublicReview {
            pages,
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::public_review_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed as your answer.")?;
        return Ok(Some(entry));
    }
}

/// `[public-review]`, written whole, in place of what was there.
fn set(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::PublicReview) {
    let mut table = toml_edit::Table::new();
    table.insert(
        "pages",
        toml_edit::value(entry.pages.iter().collect::<toml_edit::Array>()),
    );
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    doc.insert("public-review", toml_edit::Item::Table(table));
}

#[cfg(test)]
#[path = "public_tests.rs"]
mod tests;
