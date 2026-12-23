//! `av checkpoint` (ADR-159, decision 12; backlog 0716, part 3): the owner, at their own terminal, signs where each
//! record of an app has got to, with the key `sv review` signs with. `av` never makes that key and never keeps its
//! passphrase: `sv review` makes the key, and the passphrase is typed here each time and used once.
//!
//! It signs the records as they stand: the build-loop record, the hook record, and the pass-through's record. A
//! record whose chain does not check out is not signed, since that would be signing for a record already changed.
//! Signing reads where each record's chain ends, never what the record holds.

use av_record::checkpoint::{self, Checkpoint, Kind, NoHead};
use av_record::plain::quiet;
use std::io::{BufRead, Write};
use std::path::Path;
use sv_check::signed::{SigningKey, Stored};
use zeroize::Zeroizing;

/// How many times a passphrase is asked for before `av checkpoint` gives up.
const TRIES: usize = 3;

const WHAT_IT_SHOWS: &str = "A checkpoint shows, in a later report, whether the lines you signed for are still as they \
                             were. It says nothing of lines written after it, and nothing of whether what a record \
                             holds was true when it was written.";

fn now() -> String {
    av_record::plain::utc_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )
}

/// Reads a passphrase from `input` without the terminal showing it, where the terminal can be told not to. It is held
/// in `Zeroizing` from the moment it is read, and its line ending cut off in place rather than copied, so no copy of it
/// is left in memory when it goes out of scope, as `sv review` holds it (ADR-043, 8 October 2026; backlog 0747).
pub(crate) fn passphrase(
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> std::io::Result<Option<Zeroizing<String>>> {
    let line = {
        let _shown = quiet::hide_typing();
        if !quiet::CAN_HIDE {
            writeln!(out, "{}", quiet::CANNOT_HIDE)?;
        }
        write!(out, "The passphrase of your signing key: ")?;
        out.flush()?;
        let mut line = Zeroizing::new(String::new());
        if input.read_line(&mut line)? == 0 {
            None
        } else {
            let kept = line.trim_end_matches(['\r', '\n']).len();
            line.truncate(kept);
            Some(line)
        }
    };
    writeln!(out)?;
    Ok(line)
}

/// The signing key in `keys`, unlocked by the person when it has a passphrase. `Ok(None)` when there is none to
/// sign with, having said why.
fn signing_key(
    keys: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<SigningKey>, String> {
    let said = |out: &mut dyn Write, text: &str| writeln!(out, "{text}").map_err(|e| e.to_string());
    match SigningKey::load_from(keys)? {
        None => {
            said(
                out,
                "This computer has no signing key yet, so nothing was signed. `sv review` makes one the first time \
                 you run it, and asks whether to protect it with a passphrase; av never makes a key.",
            )?;
            Ok(None)
        }
        Some(Stored::Ready(key)) => {
            said(
                out,
                "Your signing key has no passphrase, so anything that runs as you could have made this checkpoint, \
                 your AI coding tool included. A later report says so beside it.",
            )?;
            Ok(Some(key))
        }
        Some(Stored::Locked(locked)) => {
            for left in (0..TRIES).rev() {
                let Some(typed) = passphrase(input, out).map_err(|e| e.to_string())? else {
                    break;
                };
                match locked.unlock(&typed) {
                    Ok(key) => return Ok(Some(key)),
                    Err(_) if left > 0 => {
                        said(out, "That is not the key's passphrase. Try again.")?
                    }
                    Err(_) => {}
                }
            }
            said(
                out,
                "The signing key was not unlocked, so nothing was signed.",
            )?;
            Ok(None)
        }
    }
}

/// Signs where each record of the app at `app` (its full, real path) stands, with the signing key in `keys`,
/// asking for its passphrase on `input`. `Ok(true)` when at least one record was signed.
pub fn run(
    app: &Path,
    keys: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<bool, String> {
    let io = |e: std::io::Error| e.to_string();
    let mut to_sign = Vec::new();
    for kind in Kind::ALL {
        match checkpoint::head(app, kind) {
            Ok(head) => to_sign.push((kind, head)),
            Err(NoHead::Nothing) => {
                writeln!(
                    out,
                    "Nothing to sign for {}: there is no record, or it holds no line.",
                    kind.said()
                )
                .map_err(io)?;
            }
            Err(NoHead::Broken { at }) => {
                writeln!(
                    out,
                    "Not signed: the chain of {} does not check out at line {at}, so a line was changed, removed, \
                     or added after it was written. Signing it would be signing for that change. `av report` says \
                     more.",
                    kind.said()
                )
                .map_err(io)?;
            }
        }
    }
    if to_sign.is_empty() {
        writeln!(out, "No record of this app has anything to sign.").map_err(io)?;
        if let Some(note) = task_file_note(app, keys) {
            writeln!(out, "{note}").map_err(io)?;
        }
        return Ok(false);
    }
    let to_sign = over_a_change(app, keys, to_sign, input, out)?;
    if to_sign.is_empty() {
        writeln!(out, "Nothing was signed.").map_err(io)?;
        return Ok(false);
    }
    let Some(key) = signing_key(keys, input, out)? else {
        return Ok(false);
    };
    let app_id = sv_check::seal::App::of(app)?;
    // The key is named as trusted for this app on this computer, as `sv review` names it, so a report here can
    // check what it signs; and said when it is, as `sv review` says it, since the list decides whose signed answers a
    // later report counts (backlog 0743).
    if sv_check::signed::trust_here(keys, &key, &app_id)? {
        writeln!(
            out,
            "Your key is now on this computer's list of keys trusted for this app, {}, as `sv review` puts it \
             there, so a report here can check what you sign. Nothing else on the list was changed.",
            keys.join(sv_check::signed::TRUSTED_FILE).display()
        )
        .map_err(io)?;
    }
    let signer = key.for_app(&app_id);
    let at = now();
    for (kind, head, over_change) in &to_sign {
        let fields = checkpoint::fields(*kind, head, *over_change);
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let seal = signer.seal(&fields)?;
        checkpoint::write(
            app,
            &Checkpoint {
                at: at.clone(),
                kind: *kind,
                head: head.clone(),
                seal,
                key: key.fingerprint(),
                over_change: *over_change,
            },
        )
        .map_err(|e| e.to_string())?;
        writeln!(
            out,
            "Signed: {}, as it stands at {}{}.",
            kind.said(),
            match head.lines {
                1 => "1 line".to_owned(),
                n => format!("{n} lines"),
            },
            if *over_change {
                ", changed since an earlier checkpoint as it is; a report says so beside it"
            } else {
                ""
            }
        )
        .map_err(io)?;
    }
    writeln!(out, "Signed with key {}.", key.fingerprint()).map_err(io)?;
    writeln!(out, "{WHAT_IT_SHOWS}").map_err(io)?;
    if let Some(note) = task_file_note(app, keys) {
        writeln!(out, "{note}").map_err(io)?;
    }
    Ok(true)
}

/// What the person types to sign a record that no longer passes through a checkpoint they signed before.
pub const SIGN_ANYWAY: &str = "sign anyway";

/// Each record to sign, with whether it is signed over a change: a record that no longer passes through a
/// checkpoint the owner signed before is signed only when they type `sign anyway` (23 December 2026).
///
/// A record's chain has no key, so a tool that runs as the owner can rewrite the record and make its chain again;
/// the checkpoint is what shows that. Until this, the next `av checkpoint` signed the rewritten record without a
/// word, and every report after it read the new checkpoint alone and said the record stood as signed.
fn over_a_change(
    app: &Path,
    keys: &Path,
    to_sign: Vec<(Kind, checkpoint::Head)>,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Vec<(Kind, checkpoint::Head, bool)>, String> {
    use checkpoint::Standing;
    let io = |e: std::io::Error| e.to_string();
    let checker = sv_check::seal::Checker::in_folder(Some(keys), app);
    let mut kept = Vec::new();
    for (kind, head) in to_sign {
        let (at, lines) = match checkpoint::standing(app, kind, &checker) {
            Standing::NotKept { at, lines }
            | Standing::EarlierNotKept {
                earlier_at: at,
                earlier_lines: lines,
                ..
            } => (at, lines),
            Standing::None => {
                // Said so that a checkpoint taken away shows: the file they are kept in is not signed as a whole.
                writeln!(
                    out,
                    "No checkpoint of {} is on this computer yet. If you have signed one before, it is gone, and \
                     nothing here can show what the record held then.",
                    kind.said()
                )
                .map_err(io)?;
                kept.push((kind, head, false));
                continue;
            }
            Standing::Kept { .. } | Standing::Unchecked { .. } => {
                kept.push((kind, head, false));
                continue;
            }
        };
        writeln!(
            out,
            "{}: CHANGED since your checkpoint of {}. Of the {} you signed for then, some were changed or cut. Its \
             chain checks out by itself, which a tool that runs as you can arrange by making the chain again. \
             Signing now is signing for the record as changed. If the change was yours (you removed the record, or \
             started it again), type `{SIGN_ANYWAY}` and press Enter. Anything else leaves it unsigned.",
            kind.said(),
            sv_report::one_line(&at),
            match lines {
                1 => "1 line".to_owned(),
                n => format!("{n} lines"),
            }
        )
        .map_err(io)?;
        out.flush().map_err(io)?;
        let mut typed = String::new();
        input.read_line(&mut typed).map_err(io)?;
        if typed.trim() == SIGN_ANYWAY {
            kept.push((kind, head, true));
        } else {
            writeln!(out, "Not signed: {}.", kind.said()).map_err(io)?;
        }
    }
    Ok(kept)
}

/// What a plain `av checkpoint` says of the task file, when the folder has one (backlog 0832): it signs the records
/// alone, and an owner who edited the task file mid-run was not told that their edit stayed unsigned, so a report could
/// not tell their edit from the tool's. Whether the file is signed as it stands now, checked as a report on this
/// computer checks it, and how to sign it when it is not. `None` when there is no task file.
pub fn task_file_note(app: &Path, keys: &Path) -> Option<String> {
    use av_record::{envelope, task_word};
    let text = match envelope::text(app) {
        Ok(Some(text)) => text,
        Ok(None) => return None,
        Err(_) => {
            return Some(format!(
                "The task file, {}, could not be read, so whether your word for it stands was not checked. This \
                 command signs the records alone.",
                envelope::FILE
            ));
        }
    };
    let now = task_word::print_of(&text);
    let checker = sv_check::seal::Checker::in_folder(Some(keys), app);
    let why = match task_word::standing(app, Some(&now), &checker) {
        task_word::Standing::Kept { at, .. } => {
            return Some(format!(
                "The task file, {}, is signed as it stands now, by your word of {at}. This command signs the records \
                 alone, never the task file.",
                envelope::FILE
            ));
        }
        task_word::Standing::None => "no word of yours was ever recorded for it".to_owned(),
        task_word::Standing::Changed { at } => format!("it has changed since your word of {at}"),
        task_word::Standing::Older { at, newest } => format!(
            "it is as it was for your word of {at}, not as it was for your newest, of {newest}"
        ),
        task_word::Standing::Unchecked { at, why } => {
            format!(
                "your word of {at} could not be checked: {}",
                sv_report::one_line(&why)
            )
        }
    };
    Some(format!(
        "The task file, {file}, is not signed as it stands now: {why}. This command signs the records alone, so a \
         report cannot tell an edit of yours to it from the tool's. `av checkpoint <folder> --task-file` shows it and \
         signs your word for it.",
        file = envelope::FILE
    ))
}

const WHAT_A_WORD_SHOWS: &str = "A later report says your word for this file was recorded today, and whether the \
                                 file has changed since. It shows that whoever holds your key signed this version, \
                                 never that the task was a wise one. To take your word back, change the file and \
                                 sign it again, or do not: a changed file is said to be changed.";

/// `av checkpoint <folder> --task-file` (backlog 0791; ADR-159, Later, 11 December 2026): the owner's word for the
/// task file of the app at `app` (its full, real path), signed with the key in `keys`. It shows the file as a
/// report would, asks whether this is the task the person gave, and signs the fingerprint of the text it showed
/// only on a typed yes. `Ok(true)` when the word was recorded. It signs nothing else: where the records end is
/// `run`'s.
pub fn run_task_file(
    app: &Path,
    keys: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<bool, String> {
    use av_record::{envelope, task_word};
    let io = |e: std::io::Error| e.to_string();
    // Read once: what is shown, what is asked about, and what is signed are the same text.
    let text = match envelope::text(app) {
        Ok(Some(text)) => text,
        Ok(None) => {
            writeln!(
                out,
                "There is no {} in this folder, so there is nothing to sign.",
                envelope::FILE
            )
            .map_err(io)?;
            return Ok(false);
        }
        Err(why) => {
            writeln!(
                out,
                "Not signed: {}. A file av cannot read as a task file is not signed.",
                sv_report::one_line(&why)
            )
            .map_err(io)?;
            return Ok(false);
        }
    };
    let held = match envelope::parse(&text) {
        Ok(held) => held,
        Err(why) => {
            writeln!(
                out,
                "Not signed: {}. A file av cannot read as a task file is not signed.",
                sv_report::one_line(&why)
            )
            .map_err(io)?;
            return Ok(false);
        }
    };
    let print = task_word::print_of(&text);
    writeln!(
        out,
        "The task file, {}, as a report reads it:",
        envelope::FILE
    )
    .map_err(io)?;
    for line in crate::envelope_says(&held) {
        writeln!(out, "  {line}").map_err(io)?;
    }
    writeln!(out).map_err(io)?;
    write!(out, "Is this the task you gave? Type yes to sign it: ").map_err(io)?;
    out.flush().map_err(io)?;
    let mut answer = String::new();
    input.read_line(&mut answer).map_err(io)?;
    if !answer.trim().eq_ignore_ascii_case("yes") {
        writeln!(out, "Nothing was signed.").map_err(io)?;
        return Ok(false);
    }
    let Some(key) = signing_key(keys, input, out)? else {
        return Ok(false);
    };
    let app_id = sv_check::seal::App::of(app)?;
    if sv_check::signed::trust_here(keys, &key, &app_id)? {
        writeln!(
            out,
            "Your key is now on this computer's list of keys trusted for this app, {}, as `sv review` puts it \
             there, so a report here can check what you sign. Nothing else on the list was changed.",
            keys.join(sv_check::signed::TRUSTED_FILE).display()
        )
        .map_err(io)?;
    }
    let fields = task_word::fields(&print);
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    let seal = key.for_app(&app_id).seal(&fields)?;
    task_word::write(
        app,
        &task_word::Word {
            at: now(),
            print: print.clone(),
            seal,
            key: key.fingerprint(),
        },
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        out,
        "Signed: your word for {} as it stands ({} bytes, fingerprint {}).",
        envelope::FILE,
        print.bytes,
        &print.sha256[..12]
    )
    .map_err(io)?;
    writeln!(out, "Signed with key {}.", key.fingerprint()).map_err(io)?;
    writeln!(out, "{WHAT_A_WORD_SHOWS}").map_err(io)?;
    Ok(true)
}

#[cfg(test)]
#[path = "checkpoint_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "checkpoint_earlier_tests.rs"]
mod earlier_tests;

#[cfg(test)]
#[path = "checkpoint_task_file_tests.rs"]
mod task_file_tests;

#[cfg(test)]
#[path = "checkpoint_task_file_note_tests.rs"]
mod task_file_note_tests;

#[cfg(test)]
#[path = "checkpoint_trust_tests.rs"]
mod trust_tests;

#[cfg(test)]
#[path = "checkpoint_passphrase_tests.rs"]
mod passphrase_tests;
