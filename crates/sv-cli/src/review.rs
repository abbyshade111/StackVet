//! `sv review`: a person records, in their own terminal, the findings they set aside and the answers
//! they confirm, and `sv` seals each so the AI coding tool's own entries can be told apart (deep
//! review R1; the owner's decision of 4 October 2026, in `sv_check::seal`).
//!
//! It goes through every entry in stackvet.toml that does not yet count on this computer: a
//! `[[finding-review]]` entry and a `confirmed` under `[design]` or `[checked-by-hand]`, whether the
//! AI coding tool proposed it or someone wrote it by hand. For each it shows what is being decided
//! and asks for the person's name. What they record is written back into stackvet.toml, with `by`,
//! today's date and the seal, and nothing else in the file is changed, except one thing: a finding's
//! fingerprint in the form used before 5 October 2026 that names one line is written in today's
//! form, which also watches the lines that set the values that line uses (deep review A2).
//!
//! It refuses to run unless both what it reads and what it writes are a terminal, since an AI coding
//! tool runs commands without one. That stops the easy path, not a tool set on faking a terminal;
//! the seal module says so too.

use anyhow::{Context, Result, bail};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use sv_check::advisories::Day;
use sv_check::seal::{App, Checker, Key, Sealed};
use sv_check::signed::{Signer, SigningKey, Stored};
use zeroize::Zeroizing;

/// What `sv review` adds when nothing is waiting (ADR-098): it goes through entries only, so a finding that has none is
/// never offered, and a person may read "nothing waiting" beside a report that still lists findings. Says what to do
/// with such a finding, and how many the last report in the default report folder lists, when one can be read. It
/// offers no way to set one aside: only an entry a person confirms here does that.
///
/// The count is `sv`'s word only when `sv` can show it wrote the report: the AI coding tool can write `report.json`,
/// so an unsealed one is not counted from, as `sv explain` does not repeat one (backlog 0451). Even then only an
/// ordinary file is read, and no more of it than the MCP server reads of any file: a pipe there would be waited on
/// for ever.
pub(crate) fn findings_without_entries(app_dir: &Path) -> String {
    let folder = app_dir.join(sv_frameworks::names::REPORT_DIR);
    let last = match counted_findings(&folder) {
        Ok(0) => format!(
            "The last report in {} lists no finding that counts.",
            folder.display()
        ),
        Ok(1) => format!(
            "The last report in {} lists 1 finding that counts.",
            folder.display()
        ),
        Ok(n) => format!(
            "The last report in {} lists {n} findings that count.",
            folder.display()
        ),
        // No folder is no report yet, said as that, not as a folder without sv's marker (backlog 0636).
        Err(_) if std::fs::symlink_metadata(&folder).is_err() => {
            "No report has been written for this app yet, so there are no findings to count."
                .to_owned()
        }
        Err(why) => format!(
            "No report sv can show it wrote was read in {} to count from: {why}.",
            folder.display()
        ),
    };
    format!(
        "That is about entries only. A finding with no entry is never offered here: a real one is fixed in the code and \
         checked again, and one that is a false alarm needs a `[[finding-review]]` entry first, written by you or \
         proposed by your AI coding tool, which you then confirm here. {last}"
    )
}

/// How many findings the sealed report in `folder` lists, or why none is counted.
fn counted_findings(folder: &Path) -> Result<usize, String> {
    sealed_report(folder)?
        .get("findings")
        .and_then(|f| f.as_array().map(Vec::len))
        .ok_or_else(|| "its report.json lists no findings sv can read".to_owned())
}

/// The `report.json` of the sealed report in `folder`, or why none is read: only a report `sv` can show it wrote, and
/// only an ordinary file, no larger than the MCP server reads of any file.
fn sealed_report(folder: &Path) -> Result<serde_json::Value, String> {
    sv_cli::report_seal::proven(folder)?;
    report_in(folder)
}

/// The data of the report in `folder`, whoever wrote it: only for what the reader proves some other way.
fn report_in(folder: &Path) -> Result<serde_json::Value, String> {
    let path = folder.join("report.json");
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return Err("its report.json is not an ordinary file".to_owned());
    }
    let mut text = String::new();
    std::fs::File::open(&path)
        .and_then(|file| {
            std::io::Read::read_to_string(
                &mut std::io::Read::take(file, sv_cli::mcp::MAX_RESOURCE_BYTES + 1),
                &mut text,
            )
        })
        .map_err(|e| format!("its report.json could not be read ({e})"))?;
    if text.len() as u64 > sv_cli::mcp::MAX_RESOURCE_BYTES {
        return Err("its report.json is larger than sv reads of a report".to_owned());
    }
    serde_json::from_str(&text).map_err(|_| "its report.json is not JSON sv can read".to_owned())
}

#[cfg(test)]
#[path = "review/answer_day_tests.rs"]
mod answer_day_tests;
#[cfg(test)]
#[path = "review/configvet_entry_tests.rs"]
mod configvet_entry_tests;
#[cfg(test)]
#[path = "review/confirmed_name_tests.rs"]
mod confirmed_name_tests;
#[cfg(test)]
#[path = "review/exported_tests.rs"]
mod exported_tests;
#[cfg(test)]
#[path = "review_gap_tests.rs"]
mod gap_tests;
#[cfg(test)]
#[path = "review/live_entry_tests.rs"]
mod live_entry_tests;

#[cfg(test)]
#[path = "review_left_out_tests.rs"]
mod left_out_tests;
#[cfg(test)]
#[path = "review_not_offered_tests.rs"]
mod not_offered_tests;
// What was typed before a question is dropped, on a real terminal (backlog 0675).
#[cfg(all(test, unix))]
mod typed_ahead_tests;
// The line before the wait for an entry's line, and every question asked through the guard (backlog 0675).
#[cfg(test)]
mod wait_note_tests;

mod by_hand;

mod editor;

mod meaning;
use meaning::Meaning;

mod opening;

mod public;

mod renew;

mod signed;

mod ticks;

mod together;

/// One entry waiting for a person.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Waiting {
    Finding(usize),
    Confirmation {
        section: &'static str,
        id: String,
    },
    /// An answer under `[design]` given as the owner's.
    DesignAnswer(String),
    /// A result under `[checked-by-hand]` given as the owner's.
    HandAnswer(String),
    /// A section marked `Written by: owner`, in the security notes (0) or design-decisions.md (1):
    /// the index into the files `review` reads sections from.
    Notes(usize, String),
    /// A section marked `Written by: AI coding tool`, offered for a person to confirm (ADR-022,
    /// Later): the same index, and the requirement.
    NotesConfirm(usize, String),
    /// The two answers that set the level, the audience and the data list, offered for the owner
    /// to confirm (ADR-024, Later, 9 October 2026).
    Scope,
    /// A `[[left-out]]` entry, offered for the owner to confirm (ADR-099): its place in the list.
    LeftOut(usize),
    /// The account changes `[stack.run.users] not-offered` lists, offered for the owner to confirm
    /// (ADR-105).
    NotOffered,
    /// The pages `[stack.run.users] public` lists as meant for everybody, offered for the owner to confirm (ADR-176).
    Public,
    /// `[policy] fix-within-days`, offered for the owner to confirm as V15.1.1's documented time
    /// frames (backlog 0498).
    Policy,
    /// The capability answers, offered for the owner to confirm as theirs rather than the AI tool's
    /// (backlog 0606).
    Capabilities,
}

pub fn cmd_review(path: Option<PathBuf>, no_report: bool, signed: bool) -> Result<()> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        bail!(
            "`sv review` records your own decisions, so it runs only in a terminal you are typing \
             in, and this is not one. If your AI coding tool ran it, that is why it stopped: open a \
             terminal yourself and run `sv review` there."
        );
    }
    // The key folder under its old name is still read (ADR-062), and no longer said on every review:
    // the owner, the only person who ran `sv` under the old name, read it as an error (backlog
    // 0256). The README says it once, and a report says it once for the settings file.
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut out = Visible(std::io::stdout());
    // In the terminal, what was typed before a question was shown is not its answer (backlog 0675).
    typed_ahead::ON.store(true, std::sync::atomic::Ordering::Relaxed);
    review_then_report(
        &path.unwrap_or_else(|| PathBuf::from(".")),
        Key::folder(),
        &mut input,
        &mut out,
        &mut hidden,
        signed,
        no_report,
        &|| match sv_run::detect() {
            Ok(_) => Ok(()),
            Err(sv_run::CannotRun::NoBackend { checked, .. }) => Err(checked),
            Err(other) => Err(format!("{other:?}")),
        },
        &mut |args| {
            let status = std::process::Command::new(
                std::env::current_exe().context("finding this sv to run `sv report`")?,
            )
            .arg("report")
            .args(args)
            .status()
            .context("starting `sv report`")?;
            Ok(status.code().unwrap_or(sv_cli::exit::FAILED))
        },
    )
}

/// `review`, then, when it changed a file the report reads, the report written again with the options of the last one
/// by `run` (`sv report` with these arguments), unless `no_report` (backlog 0578): what is recorded counts only in a
/// report written after it, and written again by hand without `--run` it lost the running-app checks.
#[allow(clippy::too_many_arguments)]
fn review_then_report(
    app_dir: &Path,
    key_folder: Option<PathBuf>,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    secret: Secret<'_>,
    signed: bool,
    no_report: bool,
    starts_containers: &dyn Fn() -> Result<(), String>,
    run: &mut dyn FnMut(&[String]) -> Result<i32>,
) -> Result<()> {
    let before = what_the_report_reads(app_dir);
    sitting(app_dir, key_folder, input, out, secret, signed)?;
    if what_the_report_reads(app_dir) == before {
        return Ok(());
    }
    sv_cli::report_again::write_again(app_dir, no_report, out, starts_containers, run)
}

/// The files `sv review` writes, as they are now: the manifest and the two files whose sections say who wrote them.
/// A file that cannot be read is `None`, as one not there.
fn what_the_report_reads(app_dir: &Path) -> Vec<Option<Vec<u8>>> {
    let manifest = sv_manifest::locate(app_dir)
        .ok()
        .flatten()
        .map(|l| l.path)
        .unwrap_or_else(|| app_dir.join(sv_frameworks::names::MANIFEST));
    let mut paths = vec![manifest];
    for catalog in [super::notes_path(), super::decisions_path()] {
        if let Ok(catalog) = sv_check::notes::Catalog::load(&catalog) {
            paths.push(app_dir.join(&catalog.file));
        }
    }
    paths
        .iter()
        .map(|p| sv_frameworks::plain::read(p).ok())
        .collect()
}

/// Reads one line from the terminal without showing what is typed: a passphrase. Where the terminal cannot
/// be told to stop showing it (Windows, until StackVet can ask its console), the person is told before typing.
fn hidden(input: &mut dyn BufRead, out: &mut dyn Write, prompt: &str) -> Result<Option<String>> {
    // The typing is hidden for this block alone, and shown again before the line below; on Windows there is
    // nothing to hide, and nothing to drop (backlog 0628).
    let line = {
        let _shown = quiet::hide_typing();
        if !quiet::CAN_HIDE {
            writeln!(out, "{}", quiet::CANNOT_HIDE)?;
        }
        ask(input, out, prompt)?
    };
    writeln!(out)?;
    Ok(line)
}

// Turning off what the terminal shows while a passphrase is typed is in the shared record crate now, word for word,
// since `av checkpoint` asks for the same passphrase the same way (backlog 0716, ADR-159).
use av_record::plain::quiet;

/// What was typed before a question was shown (backlog 0675). While `sv review` worked out which line an entry is
/// about, the owner typed `owner` ahead of the question, twice on 26 October 2026; the terminal kept it, and it was read
/// as the answer once the question came. It was the answer meant, but anything typed ahead would have been read the same
/// way, and an answer here records a decision signed with the owner's key. So before each question is read, what is
/// waiting unread in the terminal is dropped. Only `cmd_review` turns it on: a test's answers come through a pipe.
mod typed_ahead {
    pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// How many times a question dropped what was typed ahead, for the tests of the wiring.
    #[cfg(test)]
    pub static DROPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    pub fn drop_if_on() {
        if ON.load(std::sync::atomic::Ordering::Relaxed) {
            #[cfg(test)]
            DROPS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            drop_pending(libc_stdin());
        }
    }

    #[cfg(unix)]
    fn libc_stdin() -> i32 {
        libc::STDIN_FILENO
    }

    /// Drops what is waiting unread on the terminal `fd`; nothing when `fd` is not a terminal.
    #[cfg(unix)]
    pub(super) fn drop_pending(fd: i32) {
        // SAFETY: `tcflush` takes a descriptor and a constant, and only discards queued input; on a descriptor that is
        // not a terminal it fails, and nothing is changed.
        unsafe { libc::tcflush(fd, libc::TCIFLUSH) };
    }

    /// On Windows the console's queue is not dropped yet: what is typed ahead is read as before.
    #[cfg(not(unix))]
    fn libc_stdin() -> i32 {
        0
    }

    #[cfg(not(unix))]
    pub(super) fn drop_pending(_fd: i32) {}
}

/// `yes`, `y`, `no`, `n`, or `none`, in any case, as a yes or a no; an empty answer is `empty`. `None` for anything else.
fn yes_or_no(answer: &str, empty: bool) -> Option<bool> {
    match answer.trim().to_ascii_lowercase().as_str() {
        "" => Some(empty),
        "yes" | "y" => Some(true),
        "no" | "n" | "none" => Some(false),
        _ => None,
    }
}

/// What a passphrase can never be (backlog 0591): nothing, or a word that means none.
fn refusal_word(typed: &str) -> bool {
    ["", "none", "no", "n"]
        .iter()
        .any(|word| typed.trim().eq_ignore_ascii_case(word))
}

/// How `review` reads a passphrase: hidden in a terminal, as typed in a test.
type Secret<'a> =
    &'a mut dyn FnMut(&mut dyn BufRead, &mut dyn Write, &str) -> Result<Option<String>>;

/// This computer's signing key (ADR-043): made now if there is none, with a passphrase if the
/// person wants one, or unlocked with its passphrase. `None` when the person stopped.
fn signing_key(
    folder: &Path,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    secret: Secret<'_>,
) -> Result<Option<SigningKey>> {
    match SigningKey::load_from(folder).map_err(anyhow::Error::msg)? {
        Some(Stored::Ready(key)) => Ok(Some(key)),
        Some(Stored::Locked(locked)) => {
            for attempt in 0..3 {
                // After one refusal, what to try, and what to do when it is lost (backlog 0591): the owner's key was
                // made with the word `none`, typed where the passphrase was asked, and nothing said so.
                if attempt == 1 {
                    let path = folder.join(sv_check::signed::SIGNING_KEY_FILE);
                    writeln!(
                        out,
                        "  If you typed `none` or `no` when the key was made, that word is the passphrase. If the \
                         passphrase is lost, move the key aside (`mv {} {}.lost`) and run `sv review` again: a new key \
                         is made, and what you recorded with the old one keeps counting as long as its line stays in \
                         {}.",
                        path.display(),
                        path.display(),
                        folder.join(sv_check::signed::TRUSTED_FILE).display()
                    )?;
                }
                // Zeroed when it goes out of scope, however this returns, so the passphrase does
                // not stay in freed memory (the review of 8 October 2026, item 6).
                let Some(typed) = secret(
                    input,
                    out,
                    &format!(
                        "The passphrase of this computer's signing key ({}): ",
                        locked.fingerprint()
                    ),
                )?
                .map(Zeroizing::new) else {
                    return Ok(None);
                };
                match locked.unlock(&typed) {
                    Ok(key) => return Ok(Some(key)),
                    Err(why) => writeln!(out, "  {why}.")?,
                }
            }
            bail!("Three passphrases did not unlock the signing key, so nothing was recorded.")
        }
        None => {
            writeln!(
                out,
                "`sv review` signs what you record with a key of its own, which it makes now, in \
                 {}. A passphrase on it means nothing can sign as you without it, your AI coding \
                 tool included, since the passphrase is only in your head; you then type it each \
                 time you run `sv review`. Without one, every entry signed with it says so in the \
                 report.",
                folder.display()
            )?;
            // A plain yes or no, Enter for yes (ADR-043, Later, 9 October 2026, and backlog 0591): the question
            // once offered a word to type for no, `none`, which a person then typed as the passphrase.
            let wanted = loop {
                let Some(answer) = ask(
                    input,
                    out,
                    "Protect the key with a passphrase? (yes/no, Enter for yes)\n> ",
                )?
                else {
                    return Ok(None);
                };
                match yes_or_no(&answer, true) {
                    Some(wanted) => break wanted,
                    None => writeln!(out, "  Answer yes or no.")?,
                }
            };
            // Each typed passphrase is zeroed when it goes out of scope, the one kept included.
            let passphrase: Option<Zeroizing<String>> = if wanted {
                loop {
                    let Some(first) =
                        secret(input, out, "Passphrase (anything but `none` or `no`): ")?
                            .map(Zeroizing::new)
                    else {
                        return Ok(None);
                    };
                    // A refusal word or nothing at all, typed where the passphrase goes, is asked about, never kept
                    // as the passphrase (backlog 0591).
                    if refusal_word(&first) {
                        let Some(answer) =
                            ask(input, out, "Did you mean no passphrase? (yes/no)\n> ")?
                        else {
                            return Ok(None);
                        };
                        match yes_or_no(&answer, false) {
                            Some(true) => break None,
                            _ => {
                                writeln!(
                                    out,
                                    "  Then choose a passphrase: anything but `none`, `no`, or nothing."
                                )?;
                                continue;
                            }
                        }
                    }
                    let Some(again) =
                        secret(input, out, "The same passphrase again: ")?.map(Zeroizing::new)
                    else {
                        return Ok(None);
                    };
                    if *first == *again {
                        break Some(first);
                    }
                    writeln!(out, "  The two were not the same. Try again.")?;
                }
            } else {
                None
            };
            let key = SigningKey::make_in(folder, passphrase.as_deref().map(String::as_str))
                .map_err(anyhow::Error::msg)?;
            writeln!(
                out,
                "Made this computer's signing key, in {}, with its public half beside it. Its \
                 fingerprint is {}: the report names the key it trusted by it, so you can tell it \
                 is this one. Keep the key file private: anyone who can read it{} can sign \
                 entries as you.\n",
                folder.join(sv_check::signed::SIGNING_KEY_FILE).display(),
                key.fingerprint(),
                if passphrase.is_some() {
                    " and knows the passphrase"
                } else {
                    ""
                }
            )?;
            Ok(Some(key))
        }
    }
}

/// A terminal written through `sv_report::visible`, as everything `sv` prints is: `sv review` shows
/// findings in the app's own words, and an escape character in one could rewrite what the owner is
/// asked to agree to (the deep review's improvement 5).
struct Visible<W: Write>(W);

impl<W: Write> Write for Visible<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        // `write!` hands over whole pieces of text, so no character is split across two writes.
        let text = String::from_utf8_lossy(buf);
        self.0.write_all(sv_report::visible(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// The review itself, reading the person's answers from `input`.
#[cfg(test)]
fn review(
    app_dir: &Path,
    key_folder: Option<PathBuf>,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    secret: Secret<'_>,
) -> Result<()> {
    sitting(app_dir, key_folder, input, out, secret, false)
}

/// One sitting: every question that waits, then what was signed; or, with `signed`, only what was signed before, to
/// change or take back (ADR-175).
fn sitting(
    app_dir: &Path,
    key_folder: Option<PathBuf>,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    secret: Secret<'_>,
    signed: bool,
) -> Result<()> {
    // The manifest by the name it has (ADR-062): the new one when neither exists yet.
    let manifest_path = sv_manifest::locate(app_dir)?
        .map(|l| l.path)
        .unwrap_or_else(|| app_dir.join(sv_frameworks::names::MANIFEST));
    // The files this writes are looked at before anything is asked: a link planted at one of their
    // names would otherwise be found only after the person had typed their answers (and perhaps
    // made a key), and a file outside the app must never be written over through it.
    crate::refuse_link(&manifest_path, crate::FILE_LINK)?;
    // The files whose sections say who wrote them: the security notes, and the decisions the
    // design-time prompts write, read the same way (`sv_check::decisions`).
    let notes_catalog = sv_check::notes::Catalog::load(&super::notes_path())?;
    let files: Vec<(sv_check::notes::Catalog, PathBuf)> = [
        notes_catalog.clone(),
        sv_check::notes::Catalog::load(&super::decisions_path())?,
    ]
    .into_iter()
    .map(|catalog| {
        let path = app_dir.join(&catalog.file);
        (catalog, path)
    })
    .collect();
    for (_, path) in &files {
        crate::refuse_link(path, crate::FILE_LINK)?;
    }
    let text = sv_frameworks::plain::read_to_string(&manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let manifest = sv_manifest::Manifest::load(&manifest_path)?;
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let Some(folder) = key_folder else {
        bail!(
            "`sv review` keeps this computer's signing key in your home folder, and none of HOME, \
             USERPROFILE, and XDG_CONFIG_HOME says where that is."
        );
    };
    // What is recorded is signed (ADR-043). The review key, if this computer has one, is only
    // read, to check the seals made with it before signing began.
    let app = App::of(app_dir).map_err(anyhow::Error::msg)?;
    // Before a key is asked for, or made: there may be nothing to list.
    if signed
        && !signed::any(
            &manifest,
            &files,
            &Checker::in_folder(Some(&folder), app_dir),
        )?
    {
        writeln!(
            out,
            "Nothing in {} or {} is signed in a way that counts on this computer, so there is nothing to change or take \
             back. `sv review` asks about what waits for you.",
            manifest_path.display(),
            notes_catalog.file
        )?;
        return Ok(());
    }
    let Some(signing) = signing_key(&folder, input, out, secret)? else {
        writeln!(out, "\nNothing was recorded.")?;
        return Ok(());
    };
    if sv_check::signed::trust_here(&folder, &signing, &app).map_err(anyhow::Error::msg)? {
        writeln!(
            out,
            "This app is now on this computer's list of trusted keys, {}, so what you record here \
             counts here. For CI, the container, or another computer to count it too, give it \
             this line as the variable {} (on GitHub: the repository's Settings, then Secrets and \
             variables, then Actions, then Variables). It is the public half of the key, made to \
             be shared: it lets a computer check a seal, never make one.\n\n{}\n",
            folder.join(sv_check::signed::TRUSTED_FILE).display(),
            sv_check::signed::TRUSTED_VARIABLE,
            signing.trusted_line(&app).map_err(anyhow::Error::msg)?
        )?;
    }
    let today = Day::today().context("this computer's clock is before 1970")?;
    // Signed for this app alone, so an answer copied into another app does not count there.
    let key = signing.for_app(&app);
    let checker = Checker::in_folder(Some(&folder), app_dir);
    let rules = sv_check::secrets::SecretRules::shared().map_err(anyhow::Error::msg)?;
    if signed {
        return signed::go_through(
            app_dir,
            &files,
            None,
            &mut Asking {
                manifest: &manifest,
                manifest_path: &manifest_path,
                doc: &mut doc,
                today,
                key: &key,
                checker: &checker,
                input,
                out,
            },
        );
    }
    // AC.4.1's reviewer must not be the person who asked for the code: asked before the entries are listed, and
    // sealed with the rest of its entry (ADR-133).
    let manifest = ask_reviewer(manifest, &manifest_path, &mut doc, &checker, input, out)?;

    let mut waiting = Vec::new();
    // Entries whose seal was made with the review key and holds here: signed again at one yes.
    let mut older = Vec::new();
    let mut sort = |state: Result<Sealed, ()>, which: Waiting| match state {
        Err(()) => waiting.push(which),
        Ok(Sealed::Here) => older.push(which),
        Ok(Sealed::Signed { .. }) => {}
    };
    for (i, entry) in manifest.finding_review.iter().enumerate() {
        let fields = sv_check::seal::finding_review_fields(entry);
        sort(
            checker
                .recorded(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                .map_err(drop),
            Waiting::Finding(i),
        );
    }
    // A folder left out of the checks counts only once its owner confirms it here (ADR-099). An
    // entry the manifest refuses is not offered: confirming it would change nothing.
    for (i, _) in manifest.left_out().0 {
        sort(
            left_out_recorded(&manifest, i, &checker),
            Waiting::LeftOut(i),
        );
    }
    let confirmations = manifest
        .design
        .iter()
        .filter_map(|(id, a)| Some(("design", id, a.confirmed.as_ref()?)))
        .chain(
            manifest
                .checked_by_hand
                .iter()
                .filter_map(|(id, h)| Some(("checked-by-hand", id, h.confirmed.as_ref()?))),
        );
    for (section, id, c) in confirmations {
        let fields = sv_check::seal::manifest_confirmation_fields(section, id, c);
        sort(
            checker
                .recorded(c.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                .map_err(drop),
            Waiting::Confirmation {
                section,
                id: id.clone(),
            },
        );
    }
    // The owner's own answers: each counts as theirs only once recorded here.
    for (id, a) in &manifest.design {
        if a.by.as_deref() == Some(sv_check::design::OWNER) {
            sort(
                sv_check::seal::owner_recorded(
                    &checker,
                    a.seal.as_deref(),
                    &sv_check::seal::design_answer_fields(id, a),
                )
                .map_err(drop),
                Waiting::DesignAnswer(id.clone()),
            );
        }
    }
    for (id, h) in &manifest.checked_by_hand {
        // One a tick recorded counts for nothing, signed or not (ADR-174): the check itself is offered below instead.
        if h.by.as_deref() == Some(sv_check::design::OWNER)
            && !sv_check::hand::from_a_tick(h.how.as_deref())
        {
            sort(
                sv_check::seal::owner_recorded(
                    &checker,
                    h.seal.as_deref(),
                    &sv_check::seal::hand_check_fields(id, h),
                )
                .map_err(drop),
                Waiting::HandAnswer(id.clone()),
            );
        }
    }
    // The answers that set the level are asked about last, apart from the entries above, until
    // they are confirmed, and again once one of them changes (ADR-024, Later, 9 October 2026).
    let scope_waiting = !counts(&manifest, &Waiting::Scope, &checker);
    // The account changes listed as not offered, asked about after the level's answers (ADR-105).
    let not_offered_waiting = manifest
        .stack
        .run
        .users
        .as_ref()
        .is_some_and(|u| !u.not_offered.is_empty())
        && !counts(&manifest, &Waiting::NotOffered, &checker);
    // The pages meant for everybody, asked about next (ADR-176).
    let public_waiting = public::waiting(&manifest, &checker);
    // The time frames for fixing a known vulnerability, asked about last (backlog 0498).
    let policy_waiting =
        manifest.policy.fix_within_days.is_some() && !counts(&manifest, &Waiting::Policy, &checker);
    // The capability answers, asked about last of all (backlog 0606).
    let capabilities_waiting = !counts(&manifest, &Waiting::Capabilities, &checker);
    for (which, (catalog, path)) in files.iter().enumerate() {
        if let Some(text) = notes_text(path)? {
            let answers = sv_check::notes::read_answers(catalog, &text);
            for (id, who) in answers.answered() {
                if who == sv_check::notes::Writer::Owner {
                    sort(
                        answers.recorded(&id, &checker).map_err(drop),
                        Waiting::Notes(which, id),
                    );
                } else if who == sv_check::notes::Writer::AiTool {
                    sort(
                        answers.confirmed(&id, &checker).map_err(drop),
                        Waiting::NotesConfirm(which, id),
                    );
                }
            }
        }
    }
    if !older.is_empty() {
        sign_again(
            &older,
            &files,
            &mut Asking {
                manifest: &manifest,
                manifest_path: &manifest_path,
                doc: &mut doc,
                today,
                key: &key,
                checker: &checker,
                input: &mut *input,
                out: &mut *out,
            },
        )?;
    }
    // What the files hold now is what taking an entry back returns to, and any seal not among these was made in this
    // sitting (ADR-175).
    let start = signed::Start::now(&manifest_path, &files, &checker)?;
    let last = Last {
        scope: scope_waiting,
        not_offered: not_offered_waiting,
        public: public_waiting,
        policy: policy_waiting,
        capabilities: capabilities_waiting,
    };
    let due = renew::due(app_dir, &manifest, &checker, today);
    opening::say(app_dir, &manifest, &waiting, last.count(), today, out)?;
    renew::say(&due, today, out)?;
    if waiting.is_empty() {
        writeln!(
            out,
            "Nothing in {} or {} is waiting for you{}: every finding set aside, every answer \
             confirmed, and every answer given as yours there was recorded through `sv review` on \
             this computer.",
            manifest_path.display(),
            notes_catalog.file,
            if due.is_empty() {
                ""
            } else {
                ", beyond what is named above"
            }
        )?;
        writeln!(out, "{}", findings_without_entries(app_dir))?;
        ask_last(
            app_dir,
            &mut Asking {
                manifest: &manifest,
                manifest_path: &manifest_path,
                doc: &mut doc,
                today,
                key: &key,
                checker: &checker,
                input: &mut *input,
                out: &mut *out,
            },
            last,
            &files,
            &start,
        )?;
        return Ok(());
    }
    writeln!(
        out,
        "{} {} not recorded as yours on this computer. Each was proposed by your AI coding tool \
         or written into a file by hand, so for now it counts for less than your word, or for \
         nothing. Read the code before you answer.",
        if waiting.len() == 1 {
            "1 entry".to_owned()
        } else {
            format!("{} entries", waiting.len())
        },
        if waiting.len() == 1 { "is" } else { "are" }
    )?;

    let mut recorded = 0;
    let total = waiting.len();
    // The answers given as the owner's, shown together and recorded at one `owner` (backlog 0618): an answer the
    // person gave in the chat arrives here, and one at a time they were handed back to the tool. Each is sealed over
    // its own fields, as one recorded alone is. Enter goes through them one at a time instead, as before.
    // A check by hand is not among them (ADR-174): it is shown with how to make it, and signed alone.
    let own: Vec<usize> = (0..waiting.len())
        .filter(|&i| is_own(&waiting[i]))
        .collect();
    // What each requirement is and what was asked, shown above each answer given as the owner's.
    let asked = Asked::load();
    if own.len() >= 2 {
        let mut whats = Vec::new();
        let mut fields = Vec::new();
        for &i in &own {
            let (what, f) = own_what(&waiting[i], &manifest, &files, today, &asked)?;
            whats.push(what);
            fields.push(f);
        }
        if let together::Together::Record(chosen) = together::ask(&whats, input, out)? {
            for &c in &chosen {
                let seal = key
                    .seal(&sv_check::seal::as_strs(&fields[c]))
                    .map_err(anyhow::Error::msg)?;
                apply_own(
                    &waiting[own[c]],
                    (&seal, today),
                    &manifest_path,
                    &mut doc,
                    &files,
                    &checker,
                )?;
                recorded += 1;
            }
            if !chosen.is_empty() {
                writeln!(
                    out,
                    "  Recorded {} as your own answer{}.",
                    chosen.len(),
                    if chosen.len() == 1 { "" } else { "s" }
                )?;
            }
            // Those left out stay as they are, given as the owner's and not yet recorded.
            let mut i = 0;
            waiting.retain(|_| {
                let keep = !own.contains(&i);
                i += 1;
                keep
            });
        }
    }
    let left = waiting.len();
    for (n, item) in waiting.into_iter().enumerate() {
        writeln!(out, "\n[{} of {left}]", n + 1)?;
        let done = match item {
            Waiting::Finding(i) => {
                let entry = &manifest.finding_review[i];
                let mut asking = Asking {
                    manifest: &manifest,
                    manifest_path: &manifest_path,
                    doc: &mut doc,
                    today,
                    key: &key,
                    checker: &checker,
                    input: &mut *input,
                    out: &mut *out,
                };
                match record_finding(app_dir, entry, rules, false, &mut asking)? {
                    Some(recorded) => {
                        set_finding(&mut doc, i, &recorded).context("writing the entry")?;
                        Some(Waiting::Finding(i))
                    }
                    None => None,
                }
            }
            Waiting::Confirmation { section, id } => {
                let (confirmed, current) = confirmation_of(app_dir, &manifest, section, &id);
                match record_confirmation(
                    (section, &id),
                    &confirmed,
                    &current,
                    false,
                    &mut Asking {
                        manifest: &manifest,
                        manifest_path: &manifest_path,
                        doc: &mut doc,
                        today,
                        key: &key,
                        checker: &checker,
                        input: &mut *input,
                        out: &mut *out,
                    },
                )? {
                    Some(c) => {
                        set_confirmation(&mut doc, section, &id, &c)
                            .with_context(|| format!("writing {section} {id}"))?;
                        Some(Waiting::Confirmation { section, id })
                    }
                    None => None,
                }
            }
            Waiting::HandAnswer(id) => {
                let item = Waiting::HandAnswer(id.clone());
                let (what, _) = own_what(&item, &manifest, &files, today, &asked)?;
                let signed = by_hand::record_given(
                    &id,
                    &manifest.checked_by_hand[&id],
                    &what,
                    false,
                    &asked,
                    &mut Asking {
                        manifest: &manifest,
                        manifest_path: &manifest_path,
                        doc: &mut doc,
                        today,
                        key: &key,
                        checker: &checker,
                        input: &mut *input,
                        out: &mut *out,
                    },
                )?;
                if let Some((own, seal)) = signed {
                    if let Some(how) = own {
                        set_field(&mut doc, "checked-by-hand", &id, "how", &how)?;
                    }
                    apply_own(
                        &item,
                        (&seal, today),
                        &manifest_path,
                        &mut doc,
                        &files,
                        &checker,
                    )?;
                    recorded += 1;
                }
                None
            }
            item @ (Waiting::DesignAnswer(_) | Waiting::Notes(..)) => loop {
                let (what, fields) = own_what(&item, &manifest, &files, today, &asked)?;
                let find_out = asked.find_out(&item);
                match record_own(
                    &what,
                    &fields,
                    (&meaning::own(&item), &find_out),
                    (matches!(item, Waiting::Notes(..)), false),
                    &key,
                    input,
                    out,
                )? {
                    Own::Signed(seal) => {
                        apply_own(
                            &item,
                            (&seal, today),
                            &manifest_path,
                            &mut doc,
                            &files,
                            &checker,
                        )?;
                        recorded += 1;
                    }
                    Own::Edit => {
                        if let Waiting::Notes(which, id) = &item {
                            edit_notes(&files[*which], id, input, out)?;
                        }
                        continue;
                    }
                    Own::Left => {}
                }
                break None;
            },
            Waiting::Scope
            | Waiting::NotOffered
            | Waiting::Public
            | Waiting::Policy
            | Waiting::Capabilities => {
                unreachable!("asked after the list, never in it")
            }
            Waiting::LeftOut(i) => {
                match record_left_out(&manifest.left_out[i], today, &key, input, out)? {
                    Some(entry) => {
                        set_left_out(&mut doc, i, &entry).context("writing the entry")?;
                        Some(Waiting::LeftOut(i))
                    }
                    None => None,
                }
            }
            Waiting::NotesConfirm(which, id) => loop {
                let (catalog, path) = &files[which];
                let text =
                    notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
                let answers = sv_check::notes::read_answers(catalog, &text);
                let prose = answers.prose_of(&id).unwrap_or_default();
                let what = format!(
                    "Your AI coding tool's answer to requirement {id} in {}, marked `Written by: AI \
                     coding tool`:\n\n{}\n",
                    catalog.file,
                    shown_prose(&prose)
                );
                match record_notes_confirmation((&id, &prose), &what, today, &key, input, out)? {
                    Some(NotesAnswer::Confirmed(seal)) => {
                        let sealed = sv_check::notes::with_seal_in(catalog, &text, &id, &seal)
                            .context("the section is not where it was")?;
                        save_text(path, &sealed, &|| {
                            notes_text(path).ok().flatten().is_some_and(|t| {
                                sv_check::notes::read_answers(catalog, &t)
                                    .confirmed(&id, &checker)
                                    .is_ok()
                            })
                        })?;
                        recorded += 1;
                    }
                    // Made the owner's and sealed as theirs, and saved only if it then counts as
                    // the owner's recorded answer (backlog 0425).
                    Some(NotesAnswer::Mine(seal)) => {
                        let sealed = sv_check::notes::as_owners_in(catalog, &text, &id, &seal)
                            .context("the section is not where it was")?;
                        save_text(path, &sealed, &|| {
                            notes_text(path).ok().flatten().is_some_and(|t| {
                                sv_check::notes::read_answers(catalog, &t)
                                    .recorded(&id, &checker)
                                    .is_ok()
                            })
                        })?;
                        recorded += 1;
                    }
                    Some(NotesAnswer::Edit) => {
                        edit_notes(&files[which], &id, input, out)?;
                        continue;
                    }
                    None => {}
                }
                break None;
            },
        };
        if let Some(which) = done {
            save(&manifest_path, &doc, &|m| counts(m, &which, &checker))?;
            recorded += 1;
        }
    }
    writeln!(
        out,
        "\nRecorded {recorded} of {total} as yours.{}",
        if recorded < total {
            " The rest are still proposals; run `sv review` again when you have looked at them."
        } else {
            ""
        }
    )?;
    ask_last(
        app_dir,
        &mut Asking {
            manifest: &manifest,
            manifest_path: &manifest_path,
            doc: &mut doc,
            today,
            key: &key,
            checker: &checker,
            input: &mut *input,
            out: &mut *out,
        },
        last,
        &files,
        &start,
    )?;
    Ok(())
}

/// What each step that asks the owner and records their answer works with: the manifest as read and as it is being
/// written, the day, the key that seals the answer, the checker of seals already there, and the terminal. One struct
/// where each of these steps took the eight separately (backlog 0324: the `too_many_arguments` allows marked where one
/// was owed).
struct Asking<'a> {
    manifest: &'a sv_manifest::Manifest,
    manifest_path: &'a Path,
    doc: &'a mut toml_edit::DocumentMut,
    today: Day,
    key: &'a Signer,
    checker: &'a Checker,
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
}

/// Which of the answers asked about last are waiting.
struct Last {
    scope: bool,
    not_offered: bool,
    public: bool,
    policy: bool,
    capabilities: bool,
}

impl Last {
    fn count(&self) -> usize {
        [
            self.scope,
            self.not_offered,
            self.public,
            self.policy,
            self.capabilities,
        ]
        .iter()
        .filter(|w| **w)
        .count()
    }
}

/// What `review` asks last, whether or not anything else waited: the answers that set the level, the account changes
/// listed as not offered, the pages meant for everybody, the time frames for fixing a known vulnerability, and the capability answers, each when it
/// waits; then the checks by hand none is recorded for (ADR-174), and the checklist before going live, line by line, from the last sealed report (backlog 0604); and last of all, what was signed (ADR-175). Until 22
/// October 2026 `review` held this sequence twice, word for word (backlog 0324).
fn ask_last(
    app_dir: &Path,
    asking: &mut Asking<'_>,
    last: Last,
    files: &[(sv_check::notes::Catalog, PathBuf)],
    start: &signed::Start,
) -> Result<()> {
    // How many are left is said once, and each says where it stands, so none says it is the last while others follow
    // (backlog 0634: the review said "Last," then "One more" twice, then "Last:" again).
    let n = last.count();
    if n > 1 {
        writeln!(asking.out, "\n{n} more questions.")?;
    }
    let mut i = 0;
    let mut at = || {
        i += 1;
        closing_place(i, n)
    };
    if last.scope {
        confirm_scope(asking, &at())?;
    }
    if last.not_offered {
        confirm_not_offered(asking, &at())?;
    }
    if last.public {
        public::confirm(app_dir, asking, &at())?;
    }
    if last.policy {
        confirm_policy(asking, &at())?;
    }
    if last.capabilities {
        confirm_capabilities(asking, &at())?;
    }
    renew::offer(app_dir, asking)?;
    by_hand::offer(app_dir, asking)?;
    ticks::tick_checklist(app_dir, asking)?;
    signed::go_through(app_dir, files, Some(start), asking)
}

use sv_check::hand::{SEPARATE_REVIEW, SOMEONE_ELSE, THE_REQUESTER};

/// Whether the review was by someone other than the person who asked for the code; `None` when the input ends.
fn who_reviewed(input: &mut dyn BufRead, out: &mut dyn Write) -> Result<Option<&'static str>> {
    loop {
        let Some(said) = ask(
            input,
            out,
            "Did someone other than the person who asked the AI tool for the code review it? Type `yes` or `no`.\n> ",
        )?
        else {
            return Ok(None);
        };
        match said.trim().to_ascii_lowercase().as_str() {
            "yes" => return Ok(Some(SOMEONE_ELSE)),
            "no" => return Ok(Some(THE_REQUESTER)),
            _ => writeln!(out, "  Type `yes` or `no`.")?,
        }
    }
}

/// Asks who reviewed the code for AC.4.1, when the owner's check by hand for it waits to be recorded, and writes the
/// answer into stackvet.toml before the entries are listed, so it is shown and sealed with the rest (ADR-133). AC.4.1:
/// "The reviewer must not be the same identity that asked for the AI generation in the first place."
fn ask_reviewer(
    manifest: sv_manifest::Manifest,
    manifest_path: &Path,
    doc: &mut toml_edit::DocumentMut,
    checker: &Checker,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<sv_manifest::Manifest> {
    let Some(h) = manifest.checked_by_hand.get(SEPARATE_REVIEW) else {
        return Ok(manifest);
    };
    let recorded = matches!(
        sv_check::seal::owner_recorded(
            checker,
            h.seal.as_deref(),
            &sv_check::seal::hand_check_fields(SEPARATE_REVIEW, h),
        ),
        Ok(Sealed::Signed { .. })
    );
    // An entry recorded before the question was asked has no answer under its seal, and is asked once more
    // (backlog 0762, ADR-133): the gap it leaves says `sv review` asks, so it must.
    let answered = h.reviewer.is_some();
    if h.by.as_deref() != Some(sv_check::design::OWNER)
        || (recorded && answered)
        || h.result.trim() != "done"
    {
        return Ok(manifest);
    }
    writeln!(
        out,
        "\nBefore the entries: your check made by hand for {SEPARATE_REVIEW}, a person reviewing the code the AI coding \
         tool wrote. The requirement asks that the reviewer is not the person who asked the tool for the code, so the \
         review is a second look."
    )?;
    if recorded {
        writeln!(
            out,
            "You recorded it as yours before `sv` asked who reviewed the code, so that is not written beside it. Your \
             answer is sealed with the entry, so it is listed to record once more below."
        )?;
    }
    let Some(answer) = who_reviewed(input, out)? else {
        return Ok(manifest);
    };
    let entry = doc
        .get_mut("checked-by-hand")
        .and_then(|t| t.get_mut(SEPARATE_REVIEW))
        .and_then(|t| t.as_table_like_mut())
        .context("the entry is not where it was")?;
    entry.insert("reviewer", toml_edit::value(answer));
    save(manifest_path, doc, &|m| {
        m.checked_by_hand
            .get(SEPARATE_REVIEW)
            .is_some_and(|h| h.reviewer.as_deref() == Some(answer))
    })?;
    writeln!(
        out,
        "  {}",
        if answer == SOMEONE_ELSE {
            "Written beside it: reviewed by someone other than the person who asked for the code. Recording the \
             entry as yours seals that too."
        } else {
            "Written beside it: reviewed by the person who asked for the code. Your look is kept and shown, and \
             AC.4.1 stays not verified until someone else reviews it."
        }
    )?;
    sv_manifest::Manifest::load(manifest_path)
}

/// Where one of the closing questions stands, for the words it opens with: "Question 2 of 3", or "One more question"
/// when it is the only one (backlog 0634).
pub(crate) fn closing_place(i: usize, n: usize) -> String {
    if n == 1 {
        "One more question".to_owned()
    } else {
        format!("Question {i} of {n}")
    }
}

/// Signs again, at one yes, the entries whose seal was made with this computer's review key and
/// holds here (ADR-043): such a seal already shows the entry was recorded here, so nothing is asked
/// again. Each is signed over what it says now, which is what its seal holds for.
fn sign_again(
    older: &[Waiting],
    files: &[(sv_check::notes::Catalog, PathBuf)],
    asking: &mut Asking<'_>,
) -> Result<()> {
    let (manifest, manifest_path, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(
        out,
        "{} recorded through `sv review` on this computer before it signed what it records. \
         {} here, and only here. Signed again with this computer's signing key, {} any computer \
         given your list of trusted keys, CI included. Nothing in {} changes but the seal.",
        if older.len() == 1 {
            "1 entry was".to_owned()
        } else {
            format!("{} entries were", older.len())
        },
        if older.len() == 1 {
            "Its seal holds"
        } else {
            "Their seals hold"
        },
        if older.len() == 1 {
            "it would count on"
        } else {
            "they would count on"
        },
        if older.len() == 1 { "it" } else { "them" }
    )?;
    let Some(yes) = ask(
        input,
        out,
        "Sign them again? Type `yes`, or press Enter to leave them as they are.\n> ",
    )?
    else {
        return Ok(());
    };
    if !yes.eq_ignore_ascii_case("yes") {
        writeln!(out, "  Left as they are.\n")?;
        return Ok(());
    }
    let sign = |fields: &[String]| -> Result<String> {
        key.seal(&sv_check::seal::as_strs(fields))
            .map_err(anyhow::Error::msg)
    };
    let mut signed = 0;
    let mut in_manifest = Vec::new();
    for which in older {
        match which {
            Waiting::Finding(i) => {
                let seal = sign(&sv_check::seal::finding_review_fields(
                    &manifest.finding_review[*i],
                ))?;
                finding_table(doc, *i)?.insert("seal", toml_edit::value(seal));
                in_manifest.push(which);
            }
            Waiting::Confirmation { section, id } => {
                let c = match *section {
                    "design" => manifest.design[id].confirmed.as_ref(),
                    _ => manifest.checked_by_hand[id].confirmed.as_ref(),
                }
                .context("the confirmation is not where it was")?;
                let seal = sign(&sv_check::seal::manifest_confirmation_fields(
                    section, id, c,
                ))?;
                doc.get_mut(section)
                    .and_then(toml_edit::Item::as_table_like_mut)
                    .and_then(|t| t.get_mut(id))
                    .and_then(toml_edit::Item::as_table_like_mut)
                    .and_then(|t| t.get_mut("confirmed"))
                    .and_then(toml_edit::Item::as_table_like_mut)
                    .with_context(|| format!("{section} {id} is not where it was"))?
                    .insert("seal", toml_edit::value(seal));
                in_manifest.push(which);
            }
            Waiting::DesignAnswer(id) => {
                let seal = sign(&sv_check::seal::design_answer_fields(
                    id,
                    &manifest.design[id],
                ))?;
                set_seal(doc, "design", id, &seal)?;
                in_manifest.push(which);
            }
            Waiting::HandAnswer(id) => {
                let seal = sign(&sv_check::seal::hand_check_fields(
                    id,
                    &manifest.checked_by_hand[id],
                ))?;
                set_seal(doc, "checked-by-hand", id, &seal)?;
                in_manifest.push(which);
            }
            Waiting::Scope
            | Waiting::NotOffered
            | Waiting::Public
            | Waiting::Policy
            | Waiting::Capabilities => {
                unreachable!("asked after the list, never in it")
            }
            Waiting::LeftOut(i) => {
                let seal = sign(&sv_check::seal::left_out_fields(&manifest.left_out[*i]))?;
                listed_table(doc, "left-out", *i)?.insert("seal", toml_edit::value(seal));
                in_manifest.push(which);
            }
            Waiting::Notes(file, id) => {
                let (catalog, path) = &files[*file];
                let text =
                    notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
                let answers = sv_check::notes::read_answers(catalog, &text);
                let prose = answers.prose_of(id).unwrap_or_default();
                // Signed again, not anew: the day and the name it has stay, and one with none gets none.
                let (on, by) = (answers.day_of(id), answers.name_of(id));
                let seal = sign(&sv_check::seal::with_name(
                    sv_check::seal::with_day(
                        sv_check::seal::notes_fields(id, &prose),
                        on.as_deref(),
                    ),
                    by.as_deref(),
                ))?;
                let resealed = sv_check::notes::with_seal_in(
                    catalog,
                    &text,
                    id,
                    &sv_check::notes::seal_on(&seal, on.as_deref(), by.as_deref()),
                )
                .context("the section is not where it was")?;
                save_text(path, &resealed, &|| {
                    notes_text(path).ok().flatten().is_some_and(|t| {
                        matches!(
                            sv_check::notes::read_answers(catalog, &t).recorded(id, checker),
                            Ok(Sealed::Signed { .. })
                        )
                    })
                })?;
                signed += 1;
            }
            Waiting::NotesConfirm(file, id) => {
                let (catalog, path) = &files[*file];
                let text =
                    notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
                let answers = sv_check::notes::read_answers(catalog, &text);
                let prose = answers.prose_of(id).unwrap_or_default();
                // Signed again, not anew: the day and the name it has stay, and one with none gets none.
                let (on, by) = (answers.day_of(id), answers.name_of(id));
                let seal = sign(&sv_check::seal::with_name(
                    sv_check::seal::with_day(
                        sv_check::seal::notes_confirmed_fields(id, &prose),
                        on.as_deref(),
                    ),
                    by.as_deref(),
                ))?;
                let resealed = sv_check::notes::with_seal_in(
                    catalog,
                    &text,
                    id,
                    &sv_check::notes::seal_on(&seal, on.as_deref(), by.as_deref()),
                )
                .context("the section is not where it was")?;
                save_text(path, &resealed, &|| {
                    notes_text(path).ok().flatten().is_some_and(|t| {
                        matches!(
                            sv_check::notes::read_answers(catalog, &t).confirmed(id, checker),
                            Ok(Sealed::Signed { .. })
                        )
                    })
                })?;
                signed += 1;
            }
        }
    }
    if !in_manifest.is_empty() {
        save(manifest_path, doc, &|m| {
            in_manifest.iter().all(|which| counts(m, which, checker))
        })?;
        signed += in_manifest.len();
    }
    writeln!(out, "  Signed {signed} again.\n")?;
    Ok(())
}

/// The answer or result a confirmation is of, as the manifest says it now.
enum Current {
    Design {
        answer: String,
        location: Option<String>,
        /// What the file it names says, read before the entry is shown: a file changed while the question waits is then
        /// one that changed since, which asks again.
        fingerprint: Option<String>,
    },
    Hand {
        result: String,
    },
}

/// The confirmation stackvet.toml holds for `id`, and what it is of as the file says it now.
fn confirmation_of(
    app_dir: &Path,
    manifest: &sv_manifest::Manifest,
    section: &str,
    id: &str,
) -> (sv_manifest::Confirmed, Current) {
    if section == "design" {
        let a = &manifest.design[id];
        (
            a.confirmed.clone().unwrap_or_default(),
            Current::Design {
                answer: a.answer.clone(),
                location: a.r#where.clone(),
                fingerprint: (a.r#where.as_deref())
                    .and_then(|file| sv_check::review::file_fingerprint(app_dir, file)),
            },
        )
    } else {
        let h = &manifest.checked_by_hand[id];
        (
            h.confirmed.clone().unwrap_or_default(),
            Current::Hand {
                result: h.result.clone(),
            },
        )
    }
}

/// Reads one line, trimmed. `None` at the end of input. In the terminal, what was typed before the question was shown
/// is dropped first, so only an answer to the question on the screen is read (`typed_ahead`).
fn ask(input: &mut dyn BufRead, out: &mut dyn Write, prompt: &str) -> Result<Option<String>> {
    write!(out, "{prompt}")?;
    out.flush()?;
    typed_ahead::drop_if_on();
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        writeln!(out)?;
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

/// The name the person types, refused when it names the AI coding tool.
fn is_tool(name: &str) -> bool {
    name.eq_ignore_ascii_case(sv_check::design::AI_TOOL)
        || name.eq_ignore_ascii_case("AI coding tool")
}

const NAME_PROMPT: &str = "Type your name, or `owner` if this is your app, to record it as your \
    decision; `edit` to change the words or fix a typo first; or press Enter to leave it as a proposal.\n> ";

const NAME_PROMPT_AGAIN: &str = "If you have looked again and it still holds, type your name, or `owner` if this is \
    your app, to sign it again; `edit` to change the words first; or press Enter to leave it as it was signed.\n> ";

fn name_prompt(again: bool) -> &'static str {
    if again {
        NAME_PROMPT_AGAIN
    } else {
        NAME_PROMPT
    }
}

/// What is said of an entry the person leaves.
fn left_words(again: bool) -> &'static str {
    if again {
        "Left as it was signed."
    } else {
        "Left as a proposal."
    }
}

/// What `sv review` writes into a `[[finding-review]]` entry the person records.
struct Recorded {
    /// The entry's fingerprint, in today's form when it was in the earlier one and named one line.
    fingerprint: String,
    by: String,
    why: String,
    on: String,
    seal: String,
}

/// A field of an entry, as `sv review` shows it: on one line, a line break in it written out as `\n`. Anything in
/// `stackvet.toml` may be the AI coding tool's words, and a line break there would let those words go on as lines
/// shaped like `sv`'s own ("Written by: ...", "Left as a proposal.", then an entry that is not in the file), so the
/// person would sign for an entry other than the one they read (ADR-026, Later, 21 November 2026).
fn shown(text: &str) -> String {
    sv_report::one_line(text.trim())
}

/// Prose from a notes file, as `sv review` shows it: each line set in and marked with a bar, so no line of it can be
/// taken for one of `sv`'s own, which never start that way.
fn shown_prose(prose: &str) -> String {
    prose
        .lines()
        .map(|l| format!("    | {}", sv_report::one_line(l)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Asks about one `[[finding-review]]` entry, `again` when it was signed before. What to write when the person records it:
/// `by`, `why`, `on`, the seal, and the fingerprint in today's form.
fn record_finding(
    app_dir: &Path,
    entry: &sv_manifest::FindingReview,
    rules: &sv_check::secrets::SecretRules,
    again: bool,
    asking: &mut Asking<'_>,
) -> Result<Option<Recorded>> {
    let (today, key) = (asking.today, asking.key);
    let (input, out) = (&mut *asking.input, &mut *asking.out);
    let secret = entry.rule.starts_with("secrets.");
    let live = sv_check::review::is_live(entry);
    writeln!(
        out,
        "A finding {} {}.\n  Rule: {}\n  {}: {}",
        if again {
            "signed before as"
        } else {
            "proposed as"
        },
        match entry.verdict.as_str() {
            sv_check::review::FALSE_ALARM if live => "a false alarm: the setting is fine as it is",
            sv_check::review::FALSE_ALARM => "a false alarm: the code is fine",
            sv_check::review::ACCEPTED_RISK =>
                "an accepted risk: a real problem you live with for now",
            sv_check::review::COUNTS =>
                "real: a finding in test code that counts as a finding (ADR-093)",
            _ => "something that is neither a false alarm, an accepted risk, nor a real finding",
        },
        shown(&entry.rule),
        if live { "Setting" } else { "File" },
        shown(&entry.file)
    )?;
    for line in meaning::what_was_found(app_dir, entry) {
        writeln!(out, "  {line}")?;
    }
    // An account's setting has no line of code to look for.
    let lines = if live {
        Vec::new()
    } else {
        // Said before it is looked for, so a person knows a question is coming (backlog 0675).
        writeln!(
            out,
            "  Reading {} to find the line this entry is about...",
            shown(&entry.file)
        )?;
        out.flush()?;
        sv_check::review::lines_with_fingerprint(
            app_dir,
            &entry.rule,
            &entry.file,
            &entry.fingerprint,
        )
    };
    match lines.as_slice() {
        [] if live => {}
        [(n, line)]
            if secret || !sv_check::secrets::scan_text(rules, &entry.file, line).is_empty() =>
        {
            writeln!(
                out,
                "  Line {n}, not shown here because it may hold a key or a password: open the file \
                 to read it."
            )?;
        }
        [(n, line)] => writeln!(out, "  Line {n}: {line}")?,
        [] => writeln!(
            out,
            "  No line of the file has this fingerprint ({}) now. It may be a finding about the \
             app as a whole rather than one line, or the line has changed; `{}` lists each \
             finding with its fingerprint.",
            shown(&entry.fingerprint),
            if sv_check::lapses::is_configvets(&entry.rule) {
                "cv check"
            } else {
                "sv report"
            }
        )?,
        many => {
            // A fingerprint in the form used before 5 October 2026 named a line by its text alone,
            // so on lines that read the same it names them all, and counts for none of them.
            let numbers: Vec<String> = many.iter().map(|(n, _)| n.to_string()).collect();
            writeln!(
                out,
                "  Lines {} read the same, and this fingerprint ({}), in the form `sv` used before \
                 5 October 2026, names a line by its text alone, so it cannot say which one it \
                 means and would count for none of them. Left as it is: ask for the entry to be \
                 written again with the fingerprint `sv report` now prints beside the one you mean.",
                numbers.join(", "),
                shown(&entry.fingerprint)
            )?;
            return Ok(None);
        }
    }
    // Recorded with today's fingerprint, which also watches the lines that set the values the line
    // uses and tells identical lines apart (deep review A2), when the earlier one names one line.
    let fingerprint =
        sv_check::review::todays_form(app_dir, &entry.rule, &entry.file, &entry.fingerprint)
            .unwrap_or_else(|| entry.fingerprint.clone());
    writeln!(
        out,
        "  Reason given: \"{}\"\n  Written by: {}",
        shown(&entry.why),
        shown(entry.by.as_deref().unwrap_or("nobody named"))
    )?;
    if entry.verdict != sv_check::review::FALSE_ALARM
        && entry.verdict != sv_check::review::ACCEPTED_RISK
        && entry.verdict != sv_check::review::COUNTS
    {
        writeln!(
            out,
            "  Its verdict, \"{}\", is not `false-alarm`, `accepted-risk` or `counts`, so it cannot count. \
             Fix it in stackvet.toml first.",
            shown(&entry.verdict)
        )?;
        return Ok(None);
    }
    if secret && entry.verdict == sv_check::review::ACCEPTED_RISK {
        writeln!(
            out,
            "  A key or password in the code cannot be an accepted risk: a real one is replaced and \
             taken out of the code. Left as it is."
        )?;
        return Ok(None);
    }
    meaning::finding(entry, today).show(out)?;
    let least = if secret {
        sv_check::review::LEAST_WHY_CHARS_SECRET
    } else {
        sv_check::review::LEAST_WHY_CHARS
    };
    let mut why = entry.why.trim().to_owned();
    loop {
        let Some(answer) = ask(input, out, name_prompt(again))? else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            left_words(again),
            if live {
                "look at the setting in the account itself; security.md in the report `cv live` wrote says what it could do \
                 and how to put it right. Ask your AI coding tool to explain it, and check what it says."
            } else {
                "open the file at that line and read what it does with what people send; before-going-live.md and \
                 fix-now.md in the report say how to fix it. Ask your AI coding tool to explain it, and check what it says."
            },
        )? {
            return Ok(None);
        }
        if answer.eq_ignore_ascii_case("edit") {
            let Some(own) = editor::words(
                input,
                out,
                "Your reason, in one line: what you looked at, and what it showed.",
                &why,
            )?
            else {
                return Ok(None);
            };
            why = own;
            writeln!(out, "  The reason now: \"{}\"", shown(&why))?;
            continue;
        }
        if is_tool(&answer) {
            writeln!(
                out,
                "  The AI coding tool cannot record a decision. Type your own name, or `owner`."
            )?;
            continue;
        }
        if why.chars().count() < least {
            writeln!(
                out,
                "  The reason is shorter than {least} characters, so it would not count. Type `edit` \
                 to write a longer one{}.",
                if secret {
                    ", saying why the key is not a real one"
                } else {
                    ""
                }
            )?;
            continue;
        }
        let Some(answer) = editor::signing_name(answer, input, out)? else {
            continue;
        };
        let on = today.show();
        let recorded = sv_manifest::FindingReview {
            fingerprint: fingerprint.clone(),
            by: Some(answer.clone()),
            why: why.clone(),
            on: Some(on.clone()),
            seal: None,
            ..entry.clone()
        };
        let fields = sv_check::seal::finding_review_fields(&recorded);
        let seal = key
            .seal(&sv_check::seal::as_strs(&fields))
            .map_err(anyhow::Error::msg)?;
        writeln!(out, "  Recorded as {answer}'s decision, dated {on}.")?;
        return Ok(Some(Recorded {
            fingerprint,
            by: answer,
            why,
            on,
            seal,
        }));
    }
}

/// Asks about one confirmation, of the entry `id` in a section, `again` when it was signed before. The confirmation to
/// write when the person records it.
fn record_confirmation(
    (section, id): (&str, &str),
    proposed: &sv_manifest::Confirmed,
    current: &Current,
    again: bool,
    asking: &mut Asking<'_>,
) -> Result<Option<sv_manifest::Confirmed>> {
    let (today, key) = (asking.today, asking.key);
    let (input, out) = (&mut *asking.input, &mut *asking.out);
    let confirmed = if again {
        "signed before as confirmed"
    } else {
        "proposed as confirmed"
    };
    match current {
        Current::Design {
            answer, location, ..
        } => writeln!(
            out,
            "An answer your AI coding tool gave to requirement {id}, {confirmed} by a \
             person who looked for themselves.\n  The answer: {}{}",
            shown(answer),
            location
                .as_deref()
                .map(|w| format!(", pointing at {}", shown(w)))
                .unwrap_or_default()
        )?,
        Current::Hand { result } => writeln!(
            out,
            "A check your AI coding tool made by hand for requirement {id}, {confirmed} \
             by a person who looked for themselves.\n  The result: {}",
            shown(result)
        )?,
    }
    writeln!(
        out,
        "  What was looked at: \"{}\"\n  Written by: {}",
        shown(proposed.how.as_deref().unwrap_or("nothing written")),
        shown(proposed.by.as_deref().unwrap_or("nobody named"))
    )?;
    let asked = Asked::load();
    if let Some(check) = asked.check(id).filter(|_| section == "checked-by-hand") {
        writeln!(
            out,
            "  How to make the check: {}",
            check.how.split_whitespace().collect::<Vec<_>>().join(" ")
        )?;
    }
    meaning::confirmation(id, current, today).show(out)?;
    let mut how = proposed.how.as_deref().unwrap_or("").trim().to_owned();
    loop {
        let Some(answer) = ask(input, out, name_prompt(again))? else {
            return Ok(None);
        };
        if meaning::left(&answer, out, left_words(again), &asked.find_out_id(id))? {
            return Ok(None);
        }
        if answer.eq_ignore_ascii_case("edit") {
            let Some(own) = editor::words(
                input,
                out,
                "What you looked at or tried, and what you saw, in one line.",
                &how,
            )?
            else {
                return Ok(None);
            };
            how = own;
            writeln!(out, "  What was looked at, now: \"{}\"", shown(&how))?;
            continue;
        }
        if is_tool(&answer) {
            writeln!(
                out,
                "  The AI coding tool cannot confirm its own answer. Type your own name, or `owner`."
            )?;
            continue;
        }
        if how.is_empty() {
            writeln!(
                out,
                "  Nothing says what was looked at, and that is the whole of the evidence. Type \
                 `edit` to write it."
            )?;
            continue;
        }
        let Some(answer) = editor::signing_name(answer, input, out)? else {
            continue;
        };
        let mut c = sv_manifest::Confirmed {
            by: Some(answer.clone()),
            on: Some(today.show()),
            how: Some(how.clone()),
            answer: None,
            r#where: None,
            result: None,
            fingerprint: None,
            seal: None,
        };
        // What was confirmed is what was shown, so an answer changed later is not carried.
        match current {
            Current::Design {
                answer,
                location,
                fingerprint,
            } => {
                c.answer = Some(answer.clone());
                c.r#where = location.clone();
                c.fingerprint = fingerprint.clone();
            }
            Current::Hand { result } => c.result = Some(result.clone()),
        }
        let fields = sv_check::seal::manifest_confirmation_fields(section, id, &c);
        c.seal = Some(
            key.seal(&sv_check::seal::as_strs(&fields))
                .map_err(anyhow::Error::msg)?,
        );
        writeln!(
            out,
            "  Recorded as confirmed by {answer}, dated {}.",
            today.show()
        )?;
        return Ok(Some(c));
    }
}

/// The notes file's text, or `None` when there is none.
fn notes_text(path: &Path) -> Result<Option<String>> {
    match sv_frameworks::plain::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// What the owner did with an answer given as theirs.
enum Own {
    /// It is theirs: the seal to write.
    Signed(String),
    /// To change its words, then be asked again.
    Edit,
    Left,
}

/// Goes through the lines of an answer in a notes file, each put on the line to be changed, and writes them back into
/// its section. Nothing is signed by it: the answer is asked about again, as it then reads.
fn edit_notes(
    (catalog, path): &(sv_check::notes::Catalog, PathBuf),
    id: &str,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<()> {
    let text = notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
    let prose = sv_check::notes::read_answers(catalog, &text)
        .prose_of(id)
        .unwrap_or_default();
    let was: Vec<&str> = prose.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut lines = Vec::new();
    for (i, line) in was.iter().enumerate() {
        let Some(now) = editor::words(
            input,
            out,
            &format!("Line {} of {}.", i + 1, was.len()),
            line,
        )?
        else {
            return Ok(());
        };
        // One left as it is keeps what the file has, its spaces at the start included.
        lines.push(if now == shown(line) {
            (*line).to_owned()
        } else {
            now
        });
    }
    if lines == was {
        writeln!(out, "  The words are as they were.\n")?;
        return Ok(());
    }
    match sv_check::notes::with_prose_in(catalog, &text, id, &lines) {
        Some(changed) => {
            save_text(path, &changed, &|| {
                notes_text(path).ok().flatten().as_deref() == Some(changed.as_str())
            })?;
            writeln!(
                out,
                "  Changed in {}. It is not signed yet: here it is again.\n",
                catalog.file
            )?;
        }
        None => writeln!(
            out,
            "  Not changed: a line of it would be read as a heading, or as who wrote it. Change it in {} \
             instead.\n",
            catalog.file
        )?,
    }
    Ok(())
}

/// Said of every entry given as the owner's and not recorded here, before it is asked about (backlog 0593); or, of one
/// the person signed and is changing, `again`, what signing it now does (ADR-175).
fn given_as_yours(again: bool) -> &'static str {
    if again {
        return "You signed this before, in other words. Signing now puts these in their place; until you do, what you \
                signed before stands.";
    }
    "It is given as yours, but it was not recorded through `sv review`, so for now it counts as your AI coding tool's \
     word. Your AI coding tool can write `by = \"owner\"` as well as you can, so this answer, and any `how` beside it, \
     may be the tool's words, not yours. Record it only if you gave the answer, or made the check, yourself. If it is \
     wrong, change it in the file first."
}

/// Asks the owner whether an answer given as theirs is theirs. The seal to write when it is. The tool can write
/// `by = "owner"` too, so the person is told the words may be the tool's before being asked (backlog 0593).
fn record_own(
    what: &str,
    fields: &[String],
    (meaning, find_out): (&Meaning, &str),
    (can_edit, again): (bool, bool),
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Own> {
    writeln!(out, "{what}\n  {}", given_as_yours(again))?;
    meaning.show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            if can_edit {
                "Type `owner` if this is your own answer, to record it as yours; `edit` to change the words or fix a \
                 typo first; or press Enter to leave it as it is.\n> "
            } else {
                "Type `owner` if this is your own answer, to record it as yours; or press Enter to leave it as it \
                 is.\n> "
            },
        )?
        else {
            return Ok(Own::Left);
        };
        if meaning::left(&answer, out, "Left as it is.", find_out)? {
            return Ok(Own::Left);
        }
        if can_edit && answer.eq_ignore_ascii_case("edit") {
            return Ok(Own::Edit);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner gives these answers. Type `owner` if that is you; someone \
                 else who has looked can confirm the AI coding tool's answer instead."
            )?;
            continue;
        }
        writeln!(out, "  Recorded as your own answer.")?;
        return Ok(Own::Signed(
            key.seal(&sv_check::seal::as_strs(fields))
                .map_err(anyhow::Error::msg)?,
        ));
    }
}

/// Whether an entry is an answer given as the owner's: offered with the others like it, together, before the rest
/// (backlog 0618).
fn is_own(item: &Waiting) -> bool {
    matches!(item, Waiting::DesignAnswer(_) | Waiting::Notes(..))
}

/// What a requirement is, for the person recording an answer to it days after they gave it in the chat: its title,
/// its standard and level, and the question as StackVet put it to them, in plain words (backlog 0618). Read once per
/// review. A file that cannot be read leaves that part out, and the answer is still offered as it was before.
struct Asked {
    frameworks: Option<sv_frameworks::Frameworks>,
    design: Option<sv_check::design::Questions>,
    hand: Option<sv_check::human::HumanChecks>,
}

impl Asked {
    fn load() -> Asked {
        Asked {
            frameworks: sv_cli::data_dir()
                .and_then(|data| sv_cli::load_frameworks(&data))
                .ok(),
            design: sv_check::design::Questions::load(&sv_cli::design_questions_path()).ok(),
            hand: sv_check::human::HumanChecks::load(&sv_frameworks::data::file(
                "human-checks.json",
            ))
            .ok(),
        }
    }

    /// The check by hand for `id`, when it has one.
    fn check(&self, id: &str) -> Option<&sv_check::human::HumanCheck> {
        self.hand
            .as_ref()
            .and_then(|h| h.checks.iter().find(|c| c.id == id))
    }

    /// Where to look for the answer, said to a person who does not know it (backlog 0992).
    fn find_out_id(&self, id: &str) -> String {
        if let Some(q) = self.design.as_ref().and_then(|d| d.get(id)) {
            return q
                .how_to_find_out
                .clone()
                .unwrap_or_else(|| format!("look in the app for {}", q.where_means));
        }
        match self.check(id) {
            Some(c) => c.how.clone(),
            None => "read the words above against the app, or ask somebody who has worked on it."
                .to_owned(),
        }
    }

    fn find_out(&self, item: &Waiting) -> String {
        match item {
            Waiting::DesignAnswer(id) => self.find_out_id(id),
            _ => "read the words above against the app, or ask somebody who has worked on it."
                .to_owned(),
        }
    }

    /// The lines shown above an answer: `V12.2.2 — Its title (ASVS 5.0, level 2)`, then `Asked: ...` when the
    /// question has plain words. `notes` is the catalog a notes or decisions section is read from.
    fn about(&self, id: &str, notes: Option<&sv_check::notes::Catalog>) -> String {
        let (title, asked) = if let Some(s) = notes.and_then(|c| c.section(id)) {
            (
                Some(s.title.clone()),
                Some(s.plain.clone().unwrap_or_else(|| s.asks.clone())),
            )
        } else if let Some(q) = self.design.as_ref().and_then(|d| d.get(id)) {
            (
                Some(q.title.clone()),
                Some(q.plain.clone().unwrap_or_else(|| q.asks.clone())),
            )
        } else {
            // A check by hand's title says what is checked; its instructions run to several sentences.
            (self.check(id).map(|c| c.title.clone()), None)
        };
        let standard =
            standard_of(id).map(
                |name| match self.frameworks.as_ref().and_then(|f| f.get(id)) {
                    Some(r) if r.level_basis.is_some() => {
                        format!(" ({name}, level {} as StackVet sets it)", r.level)
                    }
                    Some(r) => format!(" ({name}, level {})", r.level),
                    None => format!(" ({name})"),
                },
            );
        let mut out = format!(
            "{id}{}{}",
            title
                .map(|t| format!(" — {}", t.trim()))
                .unwrap_or_default(),
            standard.unwrap_or_default()
        );
        if let Some(asked) = asked {
            out.push_str(&format!(
                "\n   Asked: {}",
                asked.split_whitespace().collect::<Vec<_>>().join(" ")
            ));
        }
        out
    }
}

/// The standard a requirement id belongs to, read from its form.
fn standard_of(id: &str) -> Option<&'static str> {
    if id.starts_with(sv_frameworks::load::SBD_PREFIX) {
        Some("Secure by Design checklist 0.5.0")
    } else if id.starts_with("AC.") {
        Some("AISVS 1.0, Appendix C")
    } else if id.starts_with('V') {
        Some("ASVS 5.0")
    } else if id.starts_with('C') {
        Some("AISVS 1.0")
    } else {
        None
    }
}

/// What an answer given as the owner's says, as `sv review` shows it, and the fields its seal is made over: what the
/// requirement is and what was asked (`Asked::about`), then the answer as the file gives it.
fn own_what(
    item: &Waiting,
    manifest: &sv_manifest::Manifest,
    files: &[(sv_check::notes::Catalog, PathBuf)],
    today: Day,
    asked: &Asked,
) -> Result<(String, Vec<String>)> {
    let (what, fields) = own_answer(item, manifest, files, today)?;
    let (id, notes) = match item {
        Waiting::DesignAnswer(id) | Waiting::HandAnswer(id) => (id, None),
        Waiting::Notes(which, id) => (id, Some(&files[*which].0)),
        _ => unreachable!("only an answer given as the owner's"),
    };
    Ok((format!("{}\n   {what}", asked.about(id, notes)), fields))
}

/// The answer as the file gives it, worded as `sv review` always has, and the fields its seal is made over. Signed now, an
/// answer with no other day of its own is of `today`, whatever day the file holds: `apply_own` writes the same one.
fn own_answer(
    item: &Waiting,
    manifest: &sv_manifest::Manifest,
    files: &[(sv_check::notes::Catalog, PathBuf)],
    today: Day,
) -> Result<(String, Vec<String>)> {
    Ok(match item {
        Waiting::DesignAnswer(id) => {
            let a = &manifest.design[id];
            (
                format!(
                    "Your answer to requirement {id}, as stackvet.toml gives it: {}{}.",
                    shown(&a.answer),
                    a.r#where
                        .as_deref()
                        .map(|w| format!(", pointing at {}", shown(w)))
                        .unwrap_or_default()
                ),
                sv_check::seal::design_answer_fields(
                    id,
                    &sv_manifest::DesignAnswer {
                        on: Some(today.show()),
                        ..a.clone()
                    },
                ),
            )
        }
        Waiting::HandAnswer(id) => {
            let h = &manifest.checked_by_hand[id];
            (
                format!(
                    "Your check made by hand for requirement {id}, as stackvet.toml gives it: {}, \
                     on {}: \"{}\"{}",
                    shown(&h.result),
                    shown(h.on.as_deref().unwrap_or("no date")),
                    shown(h.how.as_deref().unwrap_or("nothing written")),
                    match h.reviewer.as_deref() {
                        Some(SOMEONE_ELSE) =>
                            ", reviewed by someone other than the person who asked for the code",
                        Some(THE_REQUESTER) => ", reviewed by the person who asked for the code",
                        _ => "",
                    }
                ),
                sv_check::seal::hand_check_fields(id, h),
            )
        }
        Waiting::Notes(which, id) => {
            let (catalog, path) = &files[*which];
            let text = notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
            let prose = sv_check::notes::read_answers(catalog, &text)
                .prose_of(id)
                .unwrap_or_default();
            (
                format!(
                    "Your answer to requirement {id} in {}, marked `Written by: owner`:\n\n{}\n",
                    catalog.file,
                    shown_prose(&prose)
                ),
                sv_check::seal::with_day(
                    sv_check::seal::notes_fields(id, &prose),
                    Some(&today.show()),
                ),
            )
        }
        _ => unreachable!("only an answer given as the owner's"),
    })
}

/// Writes `seal`, and the day it was made, beside an answer given as the owner's, and saves it only if it then counts as
/// their recorded answer. A check by hand has the day it was made in its entry already.
fn apply_own(
    item: &Waiting,
    (seal, today): (&str, Day),
    manifest_path: &Path,
    doc: &mut toml_edit::DocumentMut,
    files: &[(sv_check::notes::Catalog, PathBuf)],
    checker: &Checker,
) -> Result<()> {
    match item {
        Waiting::DesignAnswer(id) | Waiting::HandAnswer(id) => {
            let section = if matches!(item, Waiting::DesignAnswer(_)) {
                "design"
            } else {
                "checked-by-hand"
            };
            set_seal(doc, section, id, seal)?;
            if matches!(item, Waiting::DesignAnswer(_)) {
                set_field(doc, section, id, "on", &today.show())?;
            }
            save(manifest_path, doc, &|m| counts(m, item, checker))
        }
        Waiting::Notes(which, id) => {
            let (catalog, path) = &files[*which];
            // Read again: another answer recorded just before may have changed the file.
            let text = notes_text(path)?.with_context(|| format!("{} is gone", catalog.file))?;
            let sealed = sv_check::notes::with_seal_in(
                catalog,
                &text,
                id,
                &sv_check::notes::seal_on(seal, Some(&today.show()), None),
            )
            .context("the section is not where it was")?;
            save_text(path, &sealed, &|| {
                notes_text(path).ok().flatten().is_some_and(|t| {
                    sv_check::notes::read_answers(catalog, &t)
                        .recorded(id, checker)
                        .is_ok()
                })
            })
        }
        _ => unreachable!("only an answer given as the owner's"),
    }
}

/// What a person said about a security notes section the AI coding tool wrote.
enum NotesAnswer {
    /// Confirmed as the tool's word they agree with: the seal over the confirmed fields, with its day and
    /// their name.
    Confirmed(String),
    /// The owner's own decision, which the tool only wrote down: the seal over the owner's fields,
    /// to go under a `Written by: owner` line (backlog 0425).
    Mine(String),
    /// To change the section's words, then be asked again.
    Edit,
}

/// The word the owner types to say a section the AI coding tool wrote down is their own decision.
/// Not `owner`, which here confirms the tool's word (backlog 0425; the owner's decision of 13 October
/// 2026).
const MINE: &str = "mine";

/// Asks a person whether a security notes section the AI coding tool wrote is the owner's own
/// decision, or the tool's word they confirm (ADR-022, Later; ADR-026, Later, 14 October 2026). A
/// confirmation is sealed over the confirmed fields, so the section still says the tool wrote it and
/// is shown as confirmed, never as the owner's own answer. `mine` is sealed over the owner's fields,
/// for the section rewritten as the owner's: what changing its `Written by:` line by hand and
/// recording it here did before.
fn record_notes_confirmation(
    (id, prose): (&str, &str),
    what: &str,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<NotesAnswer>> {
    writeln!(
        out,
        "{what}\n  For now it counts as your AI coding tool's word. If this is your own decision and \
         the tool only wrote it down, say so: it then counts as your own answer. If it is the tool's \
         reading and you have checked it against the app, confirm it instead: it is then shown as \
         written by the tool and confirmed by a person, never as your own answer. If it is wrong, \
         change it in the file first."
    )?;
    meaning::notes().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `mine` if this is your own decision; your name, or `owner` if this is your app, to \
             confirm it as the tool's word; `edit` to change the words or fix a typo first; or press Enter to leave it as the tool's word.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left as the tool's word.",
            "read the words above against the app, or ask somebody who has worked on it.",
        )? {
            return Ok(None);
        }
        if answer.eq_ignore_ascii_case("edit") {
            return Ok(Some(NotesAnswer::Edit));
        }
        if answer.eq_ignore_ascii_case(MINE) {
            writeln!(
                out,
                "  Recorded as your own answer, marked `Written by: owner`."
            )?;
            let fields = sv_check::seal::with_day(
                sv_check::seal::notes_fields(id, prose),
                Some(&today.show()),
            );
            return Ok(Some(NotesAnswer::Mine(sv_check::notes::seal_on(
                &key.seal(&sv_check::seal::as_strs(&fields))
                    .map_err(anyhow::Error::msg)?,
                Some(&today.show()),
                None,
            ))));
        }
        if is_tool(&answer) {
            writeln!(
                out,
                "  The AI coding tool cannot confirm its own answer. Type your own name, or `owner`."
            )?;
            continue;
        }
        let Some(answer) = editor::signing_name(answer, input, out)? else {
            continue;
        };
        writeln!(out, "  Recorded as confirmed by {answer}.")?;
        // However `owner` was typed, it is the one word every reader of an entry takes for the owner.
        let by = if answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            sv_check::design::OWNER
        } else {
            answer.trim()
        };
        let fields = sv_check::seal::with_name(
            sv_check::seal::with_day(
                sv_check::seal::notes_confirmed_fields(id, prose),
                Some(&today.show()),
            ),
            Some(by),
        );
        return Ok(Some(NotesAnswer::Confirmed(sv_check::notes::seal_on(
            &key.seal(&sv_check::seal::as_strs(&fields))
                .map_err(anyhow::Error::msg)?,
            Some(&today.show()),
            Some(by),
        ))));
    }
}

/// Puts `seal` on the answer to `id` in `section` of stackvet.toml, changing nothing else.
/// The answers that set the level, asked about after every other entry, and saved when the owner
/// confirms them.
fn confirm_scope(asking: &mut Asking<'_>, at: &str) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(out, "\n{at}: the answers that set the app's level.")?;
    if let Some(entry) = record_scope(manifest, today, key, input, out)? {
        set_scope(doc, &entry);
        save(manifest_path, doc, &|m| counts(m, &Waiting::Scope, checker))?;
    }
    Ok(())
}

/// The account changes listed as not offered, asked about after the level's answers, and saved
/// when the owner confirms them (ADR-105).
fn confirm_not_offered(asking: &mut Asking<'_>, at: &str) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(out, "\n{at}: the account changes your app does not offer.")?;
    if let Some(entry) = record_not_offered(manifest, today, key, input, out)? {
        set_not_offered(doc, &entry);
        save(manifest_path, doc, &|m| {
            counts(m, &Waiting::NotOffered, checker)
        })?;
    }
    Ok(())
}

/// The `not-offered` list, shown for the owner to confirm (ADR-105): the entry to write, sealed, or
/// `None` when they leave it unconfirmed.
fn record_not_offered(
    manifest: &sv_manifest::Manifest,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::AccountChangesReview>> {
    let listed = manifest
        .stack
        .run
        .users
        .as_ref()
        .map(|u| u.not_offered.clone())
        .unwrap_or_default();
    let words: Vec<&str> = listed
        .iter()
        .map(|kind| match kind.as_str() {
            "phone" => "a phone number",
            "two-factor" => "two-factor settings",
            "recovery" => "a way to recover the account, such as a recovery address",
            other => other,
        })
        .collect();
    writeln!(
        out,
        "stackvet.toml says nobody can change these in your app, because it has none: {}.\n  \
         [stack.run.users] not-offered = [{}]\nYour AI coding tool usually writes this. Whether \
         changing each needs the password again is not tried for anything listed, so the list \
         counts only once you confirm it. If the app does let people change one, take it off the \
         list and say how under `change-phone`, `change-two-factor`, or `change-recovery` \
         instead: a list confirmed here and changed later is unconfirmed again.",
        shown(&words.join("; ")),
        listed
            .iter()
            .map(|n| format!("\"{}\"", shown(n)))
            .collect::<Vec<_>>()
            .join(", "),
    )?;
    meaning::not_offered().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if this is your app and it has none of these, to confirm; or press Enter \
             to leave the list unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "sign in to the app, open the account page, and look for a way to change each one.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner knows what it lets people change. Type `owner` if that is \
                 you."
            )?;
            continue;
        }
        let mut entry = sv_manifest::AccountChangesReview {
            not_offered: listed,
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::account_changes_review_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed as your answer.")?;
        return Ok(Some(entry));
    }
}

/// `[policy] fix-within-days`, asked about after the account changes, and saved when the owner confirms it as the
/// documented time frames V15.1.1 asks for (backlog 0498).
fn confirm_policy(asking: &mut Asking<'_>, at: &str) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(
        out,
        "\n{at}: how soon a known vulnerability in your app's packages is fixed."
    )?;
    if let Some(entry) = record_policy(manifest, today, key, input, out)? {
        set_policy(doc, &entry);
        save(manifest_path, doc, &|m| {
            counts(m, &Waiting::Policy, checker)
        })?;
    }
    Ok(())
}

/// `fix-within-days`, shown for the owner to confirm (backlog 0498): the entry to write, sealed, or `None` when they
/// leave it unconfirmed.
fn record_policy(
    manifest: &sv_manifest::Manifest,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::PolicyReview>> {
    let Some(days) = manifest.policy.fix_within_days.clone() else {
        return Ok(None);
    };
    writeln!(
        out,
        "stackvet.toml says a known vulnerability in the app's packages is fixed: {}.\n  \
         `[policy] fix-within-days`\nYour AI coding tool can write this as well as you can, so it counts as your \
         documented time frames (ASVS V15.1.1) only once you confirm it. A severity left out has no \
         time frame. Changed later, it is unconfirmed again.",
        days.said()
    )?;
    meaning::policy().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if these are the time frames you hold the app to, to confirm; or press \
             Enter to leave them unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "decide how soon you can really fix one, starting from the report's list of known vulnerabilities.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner can say how soon its vulnerabilities are fixed. Type `owner` \
                 if that is you."
            )?;
            continue;
        }
        let mut entry = sv_manifest::PolicyReview {
            fix_within_days: days,
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::policy_review_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed as your answer.")?;
        return Ok(Some(entry));
    }
}

/// The capability answers, asked about last, and saved when the owner confirms them as theirs (backlog 0606).
fn confirm_capabilities(asking: &mut Asking<'_>, at: &str) -> Result<()> {
    let (manifest, manifest_path, today, key, checker) = (
        asking.manifest,
        asking.manifest_path,
        asking.today,
        asking.key,
        asking.checker,
    );
    let (doc, input, out) = (&mut *asking.doc, &mut *asking.input, &mut *asking.out);
    writeln!(
        out,
        "\n{at}: what stackvet.toml says your app does and does not do."
    )?;
    if let Some(entry) = record_capabilities(manifest, today, key, input, out)? {
        set_capabilities(doc, &entry);
        save(manifest_path, doc, &|m| {
            counts(m, &Waiting::Capabilities, checker)
        })?;
    }
    Ok(())
}

/// Every capability answer stackvet.toml gives, shown for the owner to confirm all at once (backlog 0606): the entry
/// to write, sealed, or `None` when they leave them unconfirmed.
fn record_capabilities(
    manifest: &sv_manifest::Manifest,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::CapabilitiesReview>> {
    let answers = sv_check::capabilities_word::answers(manifest);
    if answers.is_empty() {
        return Ok(None);
    }
    writeln!(
        out,
        "stackvet.toml answers these about your app. Your AI coding tool usually writes them, and the \
         report shows them as its word until you confirm them here. Confirming changes no requirement: \
         it only says the answers are yours. If one is wrong, press Enter, change it in stackvet.toml, \
         and run `sv review` again."
    )?;
    for (name, said) in &answers {
        let question = sv_frameworks::Condition::from_name(name)
            .map(sv_frameworks::Condition::question)
            .unwrap_or_default();
        writeln!(
            out,
            "  {} = {said}   ({}: {question})",
            shown(name),
            if *said { "yes" } else { "no" }
        )?;
    }
    meaning::capabilities().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if this is your app and every answer above is right, to confirm them; or press \
             Enter to leave them unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "ask your AI coding tool to show you where the app does each one, and look for yourself.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner knows what it does. Type `owner` if that is you."
            )?;
            continue;
        }
        let mut entry = sv_manifest::CapabilitiesReview {
            answers,
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::capabilities_review_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed as your answers.")?;
        return Ok(Some(entry));
    }
}

/// `[capabilities-review]`, written whole, in place of what was there.
fn set_capabilities(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::CapabilitiesReview) {
    let mut answers = toml_edit::InlineTable::new();
    for (name, said) in &entry.answers {
        answers.insert(name, (*said).into());
    }
    let mut table = toml_edit::Table::new();
    table.insert("answers", toml_edit::value(answers));
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    doc.insert("capabilities-review", toml_edit::Item::Table(table));
}

/// `[policy-review]`, written whole, in place of what was there.
fn set_policy(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::PolicyReview) {
    let mut days = toml_edit::InlineTable::new();
    let f = &entry.fix_within_days;
    for (name, value) in [
        ("critical", f.critical),
        ("high", f.high),
        ("medium", f.medium),
        ("low", f.low),
    ] {
        if let Some(d) = value {
            days.insert(name, i64::from(d).into());
        }
    }
    let mut table = toml_edit::Table::new();
    table.insert("fix-within-days", toml_edit::value(days));
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    doc.insert("policy-review", toml_edit::Item::Table(table));
}

/// `[account-changes-review]`, written whole, in place of what was there.
fn set_not_offered(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::AccountChangesReview) {
    let mut table = toml_edit::Table::new();
    table.insert(
        "not-offered",
        toml_edit::value(entry.not_offered.iter().collect::<toml_edit::Array>()),
    );
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    doc.insert("account-changes-review", toml_edit::Item::Table(table));
}

/// The answers that set the level, shown for the owner to confirm (ADR-024, Later, 9 October 2026):
/// the entry to write, sealed, or `None` when they leave the answers as they are.
fn record_scope(
    manifest: &sv_manifest::Manifest,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::ScopeReview>> {
    let categories = match &manifest.data.categories {
        None => "not answered".to_owned(),
        Some(listed) if listed.is_empty() => "[] (nothing about people)".to_owned(),
        Some(listed) => format!("[{}]", shown(&listed.join(", "))),
    };
    // `[app] level`, when it is there, is a third answer that decides the level, and is confirmed with the two (ADR-130).
    let (answers, level) = match manifest.app.level {
        Some(asked) => ("These answers", format!("\n  [app] level = {asked}")),
        None => ("These two answers", String::new()),
    };
    writeln!(
        out,
        "The app is held to ASVS level {} because {}. {answers} in stackvet.toml decide \
         it, and your AI coding tool usually writes them:\n  [app] audience = \"{}\"\n  [data] \
         categories = {categories}{level}\nIf any is wrong, change it in the file first: an answer \
         confirmed here and changed later is unconfirmed again.",
        manifest.target_level(),
        manifest.level_because(),
        manifest.app.audience().name(),
    )?;
    meaning::scope().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if this is your app and both answers are right, to confirm them; or \
             press Enter to leave them unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "list who can sign in, and what the app stores about them; `sv questions` prints the questions.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner knows who uses it and what it holds. Type `owner` if that \
                 is you."
            )?;
            continue;
        }
        let mut entry = sv_manifest::ScopeReview {
            audience: manifest.app.audience().name().to_owned(),
            categories: manifest.data.categories.clone(),
            level: manifest.app.level,
            by: sv_check::design::OWNER.to_owned(),
            on: today.show(),
            seal: None,
        };
        entry.seal = Some(
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::scope_review_fields(&entry),
            ))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed as your answers.")?;
        return Ok(Some(entry));
    }
}

/// `[scope-review]`, written whole, in place of what was there.
fn set_scope(doc: &mut toml_edit::DocumentMut, entry: &sv_manifest::ScopeReview) {
    let mut table = toml_edit::Table::new();
    table.insert("audience", toml_edit::value(&entry.audience));
    if let Some(listed) = &entry.categories {
        table.insert(
            "categories",
            toml_edit::value(listed.iter().collect::<toml_edit::Array>()),
        );
    }
    if let Some(level) = entry.level {
        table.insert("level", toml_edit::value(i64::from(level)));
    }
    table.insert("by", toml_edit::value(&entry.by));
    table.insert("on", toml_edit::value(&entry.on));
    if let Some(seal) = &entry.seal {
        table.insert("seal", toml_edit::value(seal));
    }
    doc.insert("scope-review", toml_edit::Item::Table(table));
}

fn set_field(
    doc: &mut toml_edit::DocumentMut,
    section: &str,
    id: &str,
    name: &str,
    value: &str,
) -> Result<()> {
    doc.get_mut(section)
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|t| t.get_mut(id))
        .and_then(toml_edit::Item::as_table_like_mut)
        .with_context(|| format!("{section} {id} is not where it was"))?
        .insert(name, toml_edit::value(value));
    Ok(())
}

fn set_seal(doc: &mut toml_edit::DocumentMut, section: &str, id: &str, seal: &str) -> Result<()> {
    doc.get_mut(section)
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|t| t.get_mut(id))
        .and_then(toml_edit::Item::as_table_like_mut)
        .with_context(|| format!("{section} {id} is not where it was"))?
        .insert("seal", toml_edit::value(seal));
    Ok(())
}

fn set_finding(doc: &mut toml_edit::DocumentMut, i: usize, recorded: &Recorded) -> Result<()> {
    let table = finding_table(doc, i)?;
    if table.get("fingerprint").and_then(|f| f.as_str()) != Some(recorded.fingerprint.as_str()) {
        table.insert("fingerprint", toml_edit::value(&recorded.fingerprint));
    }
    table.insert("why", toml_edit::value(&recorded.why));
    table.insert("by", toml_edit::value(&recorded.by));
    table.insert("on", toml_edit::value(&recorded.on));
    table.insert("seal", toml_edit::value(&recorded.seal));
    Ok(())
}

/// The `i`th `[[finding-review]]` entry, written either way TOML allows.
fn finding_table(
    doc: &mut toml_edit::DocumentMut,
    i: usize,
) -> Result<&mut dyn toml_edit::TableLike> {
    listed_table(doc, "finding-review", i)
}

/// The `i`th entry of the list `key` names (`[[finding-review]]`, `[[left-out]]`), written either
/// way TOML allows.
fn listed_table<'a>(
    doc: &'a mut toml_edit::DocumentMut,
    key: &str,
    i: usize,
) -> Result<&'a mut dyn toml_edit::TableLike> {
    let table: Option<&mut dyn toml_edit::TableLike> = match doc.get_mut(key) {
        Some(toml_edit::Item::ArrayOfTables(tables)) => tables
            .get_mut(i)
            .map(|t| t as &mut dyn toml_edit::TableLike),
        Some(toml_edit::Item::Value(toml_edit::Value::Array(array))) => array
            .get_mut(i)
            .and_then(toml_edit::Value::as_inline_table_mut)
            .map(|t| t as &mut dyn toml_edit::TableLike),
        _ => None,
    };
    table.context("the entry is not where it was")
}

/// Whether the `i`th `[[left-out]]` entry is the owner's, sealed, with a seal that holds here, as
/// the report reads it (`left_out::LeftOut::of`): how it was sealed, or `Err` when it waits.
fn left_out_recorded(
    manifest: &sv_manifest::Manifest,
    i: usize,
    checker: &Checker,
) -> Result<Sealed, ()> {
    let entry = manifest.left_out.get(i).ok_or(())?;
    if entry.by.as_deref().map(str::trim) != Some(sv_check::design::OWNER) {
        return Err(());
    }
    sv_check::seal::owner_recorded(
        checker,
        entry.seal.as_deref(),
        &sv_check::seal::left_out_fields(entry),
    )
    .map_err(drop)
}

/// A folder left out of the checks, shown for the owner to confirm (ADR-099): the entry to write,
/// sealed, or `None` when they leave it as it is. A reason too short to tell a reader why is not
/// offered: the report prints it beside the folder.
fn record_left_out(
    entry: &sv_manifest::LeftOut,
    today: Day,
    key: &Signer,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<Option<sv_manifest::LeftOut>> {
    let least = sv_check::review::LEAST_WHY_CHARS;
    writeln!(
        out,
        "stackvet.toml leaves the folder `{}` out of the checks, for this reason:\n  \"{}\"\nOnce \
         you confirm it, no finding there counts except a key or password, which counts wherever \
         it is; the report names the folder and prints this reason beside it. Until then the \
         folder is checked and its findings count. If the app's own code is in it, do not \
         confirm it.",
        shown(&entry.folder),
        shown(&entry.why)
    )?;
    if entry.why.trim().chars().count() < least {
        writeln!(
            out,
            "  The reason is shorter than {least} characters, too short to tell a reader why. \
             Write a longer `why` in stackvet.toml, then run `sv review` again."
        )?;
        return Ok(None);
    }
    meaning::left_out().show(out)?;
    loop {
        let Some(answer) = ask(
            input,
            out,
            "Type `owner` if this is your app and the folder should be left out, to confirm it; \
             or press Enter to leave it unconfirmed.\n> ",
        )?
        else {
            return Ok(None);
        };
        if meaning::left(
            &answer,
            out,
            "Left unconfirmed.",
            "ask your AI coding tool what uses the folder, and look at whether the app is built or started from it.",
        )? {
            return Ok(None);
        }
        if !answer.eq_ignore_ascii_case(sv_check::design::OWNER) {
            writeln!(
                out,
                "  Only the app's owner can leave part of it out. Type `owner` if that is you."
            )?;
            continue;
        }
        let mut confirmed = sv_manifest::LeftOut {
            folder: entry.folder.clone(),
            why: entry.why.clone(),
            by: Some(sv_check::design::OWNER.to_owned()),
            on: Some(today.show()),
            seal: None,
        };
        confirmed.seal = Some(
            key.seal(&sv_check::seal::as_strs(&sv_check::seal::left_out_fields(
                &confirmed,
            )))
            .map_err(anyhow::Error::msg)?,
        );
        writeln!(out, "  Confirmed: the folder is left out.")?;
        return Ok(Some(confirmed));
    }
}

/// Writes who confirmed the `i`th `[[left-out]]` entry, when, and the seal, changing nothing else.
fn set_left_out(
    doc: &mut toml_edit::DocumentMut,
    i: usize,
    entry: &sv_manifest::LeftOut,
) -> Result<()> {
    let table = listed_table(doc, "left-out", i)?;
    for (name, value) in [("by", &entry.by), ("on", &entry.on), ("seal", &entry.seal)] {
        if let Some(value) = value {
            table.insert(name, toml_edit::value(value));
        }
    }
    Ok(())
}

/// Whether what was just recorded counts, as the report will read it.
fn counts(manifest: &sv_manifest::Manifest, which: &Waiting, checker: &Checker) -> bool {
    match which {
        Waiting::Finding(i) => manifest.finding_review.get(*i).is_some_and(|e| {
            let fields = sv_check::seal::finding_review_fields(e);
            checker
                .check(e.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                .is_ok()
        }),
        Waiting::DesignAnswer(id) => manifest.design.get(id).is_some_and(|a| {
            sv_check::seal::owner_recorded(
                checker,
                a.seal.as_deref(),
                &sv_check::seal::design_answer_fields(id, a),
            )
            .is_ok()
        }),
        Waiting::HandAnswer(id) => manifest.checked_by_hand.get(id).is_some_and(|h| {
            sv_check::seal::owner_recorded(
                checker,
                h.seal.as_deref(),
                &sv_check::seal::hand_check_fields(id, h),
            )
            .is_ok()
        }),
        Waiting::Notes(..) | Waiting::NotesConfirm(..) => false,
        Waiting::LeftOut(i) => left_out_recorded(manifest, *i, checker).is_ok(),
        Waiting::Capabilities => {
            sv_check::capabilities_word::unconfirmed(manifest, checker).is_empty()
        }
        Waiting::Policy => manifest.policy_review.as_ref().is_some_and(|entry| {
            let fields = sv_check::seal::policy_review_fields(entry);
            entry.still_holds_for(manifest)
                && checker
                    .check(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                    .is_ok()
        }),
        Waiting::Public => {
            let listed = sv_check::public_word::listed(manifest);
            let confirmed = sv_check::public_word::confirmed(manifest, checker);
            !listed.is_empty() && listed.iter().all(|page| confirmed.contains(page))
        }
        Waiting::NotOffered => manifest
            .account_changes_review
            .as_ref()
            .is_some_and(|entry| {
                let fields = sv_check::seal::account_changes_review_fields(entry);
                entry.still_holds_for(manifest)
                    && checker
                        .check(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                        .is_ok()
            }),
        Waiting::Scope => manifest.scope_review.as_ref().is_some_and(|entry| {
            let fields = sv_check::seal::scope_review_fields(entry);
            entry.still_holds_for(manifest)
                && checker
                    .check(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                    .is_ok()
        }),
        Waiting::Confirmation { section, id } => {
            let c = match *section {
                "design" => manifest.design.get(id).and_then(|a| a.confirmed.as_ref()),
                _ => manifest
                    .checked_by_hand
                    .get(id)
                    .and_then(|h| h.confirmed.as_ref()),
            };
            c.is_some_and(|c| {
                let fields = sv_check::seal::manifest_confirmation_fields(section, id, c);
                checker
                    .check(c.seal.as_deref(), &sv_check::seal::as_strs(&fields))
                    .is_ok()
            })
        }
    }
}

fn set_confirmation(
    doc: &mut toml_edit::DocumentMut,
    section: &str,
    id: &str,
    c: &sv_manifest::Confirmed,
) -> Result<()> {
    let entry = doc
        .get_mut(section)
        .and_then(toml_edit::Item::as_table_like_mut)
        .and_then(|t| t.get_mut(id))
        .and_then(toml_edit::Item::as_table_like_mut)
        .context("the entry is not where it was")?;
    let mut table = toml_edit::InlineTable::new();
    let fields = [
        ("by", &c.by),
        ("on", &c.on),
        ("answer", &c.answer),
        ("where", &c.r#where),
        ("result", &c.result),
        ("how", &c.how),
        ("fingerprint", &c.fingerprint),
        ("seal", &c.seal),
    ];
    for (name, value) in fields {
        if let Some(value) = value {
            table.insert(name, value.as_str().into());
        }
    }
    entry.insert("confirmed", toml_edit::value(table));
    Ok(())
}

/// Writes the file, then reads it back and checks that what was recorded counts. If it does not,
/// the file is put back as it was before this write and nothing is claimed.
fn save(
    path: &Path,
    doc: &toml_edit::DocumentMut,
    counts: &dyn Fn(&sv_manifest::Manifest) -> bool,
) -> Result<()> {
    save_text(path, &doc.to_string(), &|| {
        sv_manifest::Manifest::load(path).is_ok_and(|m| counts(&m))
    })
}

/// The same for any file: `counts` reads it back.
///
/// Never through a link, and never half-written: the text goes to a new file beside it, which is
/// then renamed over the name (`write_without_following`, as every other file `sv` writes into
/// the app), so a link planted at the name since `review` looked is replaced rather than written
/// through, and a run cut short leaves the file as it was.
fn save_text(path: &Path, text: &str, counts: &dyn Fn() -> bool) -> Result<()> {
    crate::refuse_link(path, crate::FILE_LINK)?;
    let before = sv_frameworks::plain::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?;
    let dir = path.parent().unwrap_or_else(|| Path::new(""));
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .with_context(|| format!("{} has no file name", path.display()))?;
    crate::write_without_following(dir, name, text.as_bytes())?;
    if counts() {
        return Ok(());
    }
    crate::write_without_following(dir, name, before.as_bytes()).ok();
    bail!(
        "{} was put back as it was, because after writing it what was recorded would not count \
         as written. Nothing was recorded.",
        path.display()
    )
}

#[cfg(test)]
mod confirm_notes_tests;

#[cfg(test)]
mod passphrase_tests;

#[cfg(test)]
mod closing_tests;
#[cfg(test)]
mod scope_tests;

#[cfg(test)]
mod separate_review_tests;

#[cfg(test)]
mod policy_tests;

#[cfg(test)]
mod capabilities_tests;

#[cfg(test)]
mod mine_tests;

#[cfg(test)]
mod report_again_tests;

#[cfg(test)]
mod passphrase_prompts_tests;

#[cfg(test)]
mod one_line_tests;

#[cfg(test)]
mod owner_written_tests;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Scratch(pub(super) sv_frameworks::scratch::Scratch);

    impl Scratch {
        pub(super) fn new(name: &str) -> Scratch {
            let dir = sv_frameworks::scratch::Scratch::unmade(format!(
                "sv-review-{name}-{}",
                std::process::id()
            ));
            std::fs::remove_dir_all(&dir).ok();
            std::fs::create_dir_all(dir.join("app")).unwrap();
            Scratch(dir)
        }
        pub(super) fn app(&self) -> PathBuf {
            self.0.join("app")
        }
        pub(super) fn keys(&self) -> PathBuf {
            self.0.join("config").join("stackvet")
        }
        pub(super) fn manifest(&self) -> String {
            std::fs::read_to_string(self.app().join("stackvet.toml")).unwrap()
        }
        /// `sv review`, with `typed` as what the person types. The first run is asked whether the
        /// signing key it makes should have a passphrase, and the answer is `none`.
        pub(super) fn run(&self, typed: &str) -> (Result<()>, String) {
            let first = !self
                .keys()
                .join(sv_check::signed::SIGNING_KEY_FILE)
                .exists();
            self.run_as_typed(&format!("{}{typed}", if first { "none\n" } else { "" }))
        }
        fn run_as_typed(&self, typed: &str) -> (Result<()>, String) {
            let mut out = Vec::new();
            let result = review(
                &self.app(),
                Some(self.keys()),
                &mut std::io::Cursor::new(typed.as_bytes().to_vec()),
                &mut out,
                &mut ask,
            );
            (result, String::from_utf8(out).unwrap())
        }
        /// `run`, then the report written again by `report` when a file the report reads changed (backlog 0578).
        pub(super) fn run_then_report(
            &self,
            typed: &str,
            no_report: bool,
            report: &mut dyn FnMut(&[String]) -> Result<i32>,
        ) -> (Result<()>, String) {
            let first = !self
                .keys()
                .join(sv_check::signed::SIGNING_KEY_FILE)
                .exists();
            let typed = format!("{}{typed}", if first { "none\n" } else { "" });
            let mut out = Vec::new();
            let result = review_then_report(
                &self.app(),
                Some(self.keys()),
                &mut std::io::Cursor::new(typed.as_bytes().to_vec()),
                &mut out,
                &mut ask,
                false,
                no_report,
                &|| Ok(()),
                report,
            );
            (result, String::from_utf8(out).unwrap())
        }
        /// `sv review --signed`, with `typed` as what the person types.
        pub(super) fn run_signed(&self, typed: &str) -> (Result<()>, String) {
            let mut out = Vec::new();
            let result = sitting(
                &self.app(),
                Some(self.keys()),
                &mut std::io::Cursor::new(typed.as_bytes().to_vec()),
                &mut out,
                &mut ask,
                true,
            );
            (result, String::from_utf8(out).unwrap())
        }
        pub(super) fn checker(&self) -> Checker {
            Checker::in_folder(Some(&self.keys()), &self.app())
        }
    }

    pub(super) const HEAD: &str =
        "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n";
    pub(super) const LINE: &str = "return redirect(request.args.get(\"next\"))";
    pub(super) const WHY: &str =
        "The next= value is looked up in a fixed list of our own paths first.";

    pub(super) fn proposal(why: &str) -> String {
        format!(
            "\n# The AI coding tool's proposal.\n[[finding-review]]\nrule = \"ast.open-redirect\"\n\
             file = \"app.py\"\nfingerprint = \"{}\"\nverdict = \"false-alarm\"\nwhy = \"{why}\"\n\
             by = \"ai-tool\"\n",
            sv_check::review::named("ast.open-redirect", "app.py", LINE)
        )
    }

    pub(super) fn with_app(s: &Scratch, manifest: &str) {
        std::fs::write(s.app().join("app.py"), format!("def go():\n    {LINE}\n")).unwrap();
        std::fs::write(s.app().join("stackvet.toml"), manifest).unwrap();
    }

    fn finding_counts(s: &Scratch, i: usize) -> bool {
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        counts(&m, &Waiting::Finding(i), &s.checker())
    }

    #[test]
    fn a_finding_is_recorded_only_with_a_persons_name_and_a_reason_long_enough() {
        let s = Scratch::new("finding");
        with_app(&s, &format!("{HEAD}{}", proposal("fine.")));
        let (result, out) = s.run(&format!("ai-tool\nowner\nedit\n{WHY}\nowner\n"));
        result.unwrap();
        // The setup: the line the fingerprint names was found and shown.
        assert!(out.contains(&format!("Line 2: {LINE}")), "{out}");
        assert!(out.contains("cannot record a decision"), "{out}");
        assert!(out.contains("shorter than 40 characters"), "{out}");
        assert!(out.contains("Recorded 1 of 1"), "{out}");
        let after = s.manifest();
        assert!(
            after.contains("# The AI coding tool's proposal."),
            "{after}"
        );
        assert!(after.contains("by = \"owner\""), "{after}");
        assert!(after.contains(WHY), "{after}");
        assert!(finding_counts(&s, 0));
        // Nothing waits the second time.
        let (result, out) = s.run("");
        result.unwrap();
        assert!(out.contains("Nothing in"), "{out}");
    }

    #[test]
    fn enter_or_the_end_of_input_leaves_the_file_as_it_was() {
        let s = Scratch::new("left");
        let manifest = format!("{HEAD}{}", proposal(WHY));
        with_app(&s, &manifest);
        for typed in ["\n", ""] {
            let (result, out) = s.run(typed);
            result.unwrap();
            assert!(out.contains("Recorded 0 of 1"), "{out}");
            assert_eq!(s.manifest(), manifest);
        }
    }

    #[test]
    fn an_entry_written_as_an_inline_array_is_recorded_in_place() {
        let s = Scratch::new("inline");
        let fp = sv_check::review::named("ast.open-redirect", "app.py", LINE);
        with_app(
            &s,
            &format!(
                "finding-review = [{{ rule = \"ast.open-redirect\", file = \"app.py\", \
                 fingerprint = \"{fp}\", verdict = \"false-alarm\", why = \"{WHY}\" }}]\n{HEAD}"
            ),
        );
        let (result, out) = s.run("Sam Lee\nyes\n");
        result.unwrap();
        assert!(out.contains("Recorded 1 of 1"), "{out}");
        assert!(finding_counts(&s, 0));
    }

    #[test]
    fn a_line_that_may_hold_a_key_is_never_shown() {
        // Built from pieces, so this file holds no key.
        let key = ["AKIA", "Q7RZ2KV9LP4WN8HF"].concat();
        let line = format!("aws = \"{key}\"");
        for rule in ["ast.something", "secrets.aws-access-key"] {
            let s = Scratch::new(&format!("secret-{rule}"));
            std::fs::write(s.app().join("app.py"), format!("{line}\n")).unwrap();
            std::fs::write(
                s.app().join("stackvet.toml"),
                format!(
                    "{HEAD}[[finding-review]]\nrule = \"{rule}\"\nfile = \"app.py\"\n\
                     fingerprint = \"{}\"\nverdict = \"false-alarm\"\nwhy = \"short\"\n",
                    sv_check::review::named(rule, "app.py", &sv_check::review::masked(&line))
                ),
            )
            .unwrap();
            let (result, out) = s.run("\n");
            result.unwrap();
            // A secrets finding's line is not shown at all; any other is shown masked, as the
            // report shows it.
            let shown = if rule.starts_with("secrets.") {
                "Line 1, not shown".to_owned()
            } else {
                format!("Line 1: {}", sv_check::review::masked(&line))
            };
            assert!(out.contains(&shown), "{rule}: the setup\n{out}");
            assert!(!out.contains(&key[4..]), "{rule}: the key was shown");
        }
    }

    #[test]
    fn a_file_outside_the_app_folder_is_never_read() {
        let s = Scratch::new("outside");
        std::fs::write(s.0.join("private.txt"), format!("{LINE}\n")).unwrap();
        with_app(
            &s,
            &format!(
                "{HEAD}[[finding-review]]\nrule = \"ast.open-redirect\"\nfile = \"../private.txt\"\n\
                 fingerprint = \"{}\"\nverdict = \"false-alarm\"\nwhy = \"{WHY}\"\n",
                sv_check::review::named("ast.open-redirect", "../private.txt", LINE)
            ),
        );
        let (result, out) = s.run("\n");
        result.unwrap();
        assert!(!out.contains(LINE), "{out}");
        assert!(out.contains("No line of the file"), "{out}");
    }

    #[test]
    fn a_confirmation_records_what_was_shown_in_whichever_form_it_was_written() {
        let s = Scratch::new("confirm");
        with_app(
            &s,
            &format!(
                "{HEAD}[design]\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", by = \"ai-tool\", \
                 confirmed = {{ by = \"owner\", answer = \"no\", how = \"Sent a POST and got 405.\" }} }}\n\n\
                 [checked-by-hand.'V12.2.2']\nresult = \"done\"\non = \"2026-10-01\"\nby = \"ai-tool\"\n\
                 how = \"Fetched it.\"\n\n[checked-by-hand.'V12.2.2'.confirmed]\nby = \"ai-tool\"\n"
            ),
        );
        let (result, out) =
            s.run("owner\nowner\nedit\nOpened the site; the padlock is green.\nSam Lee\nyes\n");
        result.unwrap();
        assert!(out.contains("Nothing says what was looked at"), "{out}");
        assert!(out.contains("Recorded 2 of 2"), "{out}");
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        let design = m.design["V8.3.1"].confirmed.clone().unwrap();
        // What was confirmed is the answer shown, not the "no" the proposal named.
        assert_eq!(design.answer.as_deref(), Some("yes"));
        assert_eq!(design.r#where.as_deref(), Some("app.py"));
        let hand = m.checked_by_hand["V12.2.2"].confirmed.clone().unwrap();
        assert_eq!(hand.by.as_deref(), Some("Sam Lee"));
        assert_eq!(hand.result.as_deref(), Some("done"));
        for (section, id) in [("design", "V8.3.1"), ("checked-by-hand", "V12.2.2")] {
            assert!(
                counts(
                    &m,
                    &Waiting::Confirmation {
                        section,
                        id: id.to_owned()
                    },
                    &s.checker()
                ),
                "{section} {id}"
            );
        }
    }

    #[test]
    fn a_write_that_would_not_count_is_put_back() {
        let s = Scratch::new("put-back");
        let manifest = format!("{HEAD}{}", proposal(WHY));
        with_app(&s, &manifest);
        let path = s.app().join("stackvet.toml");
        let mut doc: toml_edit::DocumentMut = manifest.parse().unwrap();
        let fingerprint = sv_check::review::named("ast.open-redirect", "app.py", LINE);
        set_finding(
            &mut doc,
            0,
            &Recorded {
                fingerprint,
                by: "owner".into(),
                why: WHY.into(),
                on: "2026-10-04".into(),
                seal: "v1:0:0".into(),
            },
        )
        .unwrap();
        let err = save(&path, &doc, &|_| false).unwrap_err();
        assert!(format!("{err}").contains("put back"), "{err}");
        assert_eq!(s.manifest(), manifest);
        save(&path, &doc, &|_| true).unwrap();
        assert!(s.manifest().contains("by = \"owner\""));
    }

    #[test]
    fn seals_made_with_the_review_key_are_signed_again_at_one_yes() {
        // ADR-043: an entry sealed with this computer's review key before signing began counts
        // here only. `sv review` signs each again at one yes, asking nothing else, and then it
        // counts on a computer given only the public list.
        let s = Scratch::new("again");
        let fp = sv_check::review::named("ast.open-redirect", "app.py", LINE);
        with_app(
            &s,
            &format!(
                "{HEAD}\n[[finding-review]]\nrule = \"ast.open-redirect\"\nfile = \"app.py\"\n\
                 fingerprint = \"{fp}\"\nverdict = \"false-alarm\"\nwhy = \"{WHY}\"\nby = \"owner\"\n\
                 on = \"2026-10-05\"\n\n[design]\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", \
                 by = \"owner\" }}\n\"V2.2.2\" = {{ answer = \"yes\", by = \"ai-tool\", confirmed = {{ \
                 by = \"Sam Lee\", on = \"2026-10-05\", answer = \"yes\", how = \"Read the handler and \
                 the route list.\" }} }}\n\n[checked-by-hand.'V12.2.2']\nresult = \"done\"\n\
                 on = \"2026-10-01\"\nby = \"owner\"\nhow = \"Opened the live site; the padlock shows a \
                 trusted certificate.\"\n"
            ),
        );
        let notes = "# Security notes\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\n\
                     Written by: owner\n\nFive failed sign-ins in fifteen minutes lock the account for \
                     an hour.\n";
        // Sealed as `sv review` sealed before 6 October 2026's signing: with the review key.
        let (old, _) = Key::load_or_make_in(&s.keys()).unwrap();
        let old = old.for_app(&App::of(&s.app()).unwrap());
        let seal = |fields: &[String]| old.seal(&sv_check::seal::as_strs(fields));
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        let mut doc: toml_edit::DocumentMut = s.manifest().parse().unwrap();
        finding_table(&mut doc, 0).unwrap().insert(
            "seal",
            toml_edit::value(seal(&sv_check::seal::finding_review_fields(
                &m.finding_review[0],
            ))),
        );
        set_seal(
            &mut doc,
            "design",
            "V8.3.1",
            &seal(&sv_check::seal::design_answer_fields(
                "V8.3.1",
                &m.design["V8.3.1"],
            )),
        )
        .unwrap();
        set_seal(
            &mut doc,
            "checked-by-hand",
            "V12.2.2",
            &seal(&sv_check::seal::hand_check_fields(
                "V12.2.2",
                &m.checked_by_hand["V12.2.2"],
            )),
        )
        .unwrap();
        let mut c = m.design["V2.2.2"].confirmed.clone().unwrap();
        c.seal = Some(seal(&sv_check::seal::manifest_confirmation_fields(
            "design", "V2.2.2", &c,
        )));
        set_confirmation(&mut doc, "design", "V2.2.2", &c).unwrap();
        std::fs::write(s.app().join("stackvet.toml"), doc.to_string()).unwrap();
        let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
        let prose = sv_check::notes::read_answers(&catalog, notes)
            .prose_of("V6.1.1")
            .unwrap();
        let notes = sv_check::notes::with_seal_in(
            &catalog,
            notes,
            "V6.1.1",
            &seal(&sv_check::seal::notes_fields("V6.1.1", &prose)),
        )
        .unwrap();
        std::fs::write(s.app().join("security-notes.md"), &notes).unwrap();
        let sealed = s.manifest();
        assert_eq!(
            sealed.matches("seal = \"v2:").count(),
            4,
            "the setup: {sealed}"
        );

        // Left as they are: each still counts here, on the review key.
        let (result, out) = s.run("\n");
        result.unwrap();
        assert!(out.contains("5 entries were recorded"), "{out}");
        assert!(out.contains("Left as they are"), "{out}");
        assert!(out.contains("Nothing in"), "{out}");
        assert_eq!(s.manifest(), sealed);
        // Signed again at one yes.
        let (result, out) = s.run("yes\n");
        result.unwrap();
        assert!(out.contains("Signed 5 again"), "{out}");
        let after = s.manifest();
        assert!(!after.contains("v2:"), "{after}");
        assert_eq!(after.matches("seal = \"v3:").count(), 4, "{after}");
        // Only the seals changed.
        let changed: Vec<&str> = after
            .lines()
            .filter(|l| !sealed.lines().any(|n| n == *l))
            .collect();
        assert!(
            changed.iter().all(|l| l.contains("seal = \"v3:")),
            "{changed:?}"
        );
        let notes_after = std::fs::read_to_string(s.app().join("security-notes.md")).unwrap();
        assert_eq!(
            notes_after.replace(
                notes_after
                    .lines()
                    .find(|l| l.starts_with(sv_check::notes::SEALED_BY))
                    .unwrap(),
                ""
            ),
            notes.replace(
                notes
                    .lines()
                    .find(|l| l.starts_with(sv_check::notes::SEALED_BY))
                    .unwrap(),
                ""
            )
        );
        // Each now counts on a computer given only the public list, with no review key and the
        // app in another folder.
        let list = std::fs::read_to_string(s.keys().join(sv_check::signed::TRUSTED_FILE)).unwrap();
        let elsewhere = s.0.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let ci = Checker::no_key().trusting(
            sv_check::signed::Trust::load(None, Some(list.into())),
            Some(App::of(&elsewhere).unwrap()),
        );
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        for which in [
            Waiting::Finding(0),
            Waiting::DesignAnswer("V8.3.1".into()),
            Waiting::HandAnswer("V12.2.2".into()),
            Waiting::Confirmation {
                section: "design",
                id: "V2.2.2".into(),
            },
        ] {
            assert!(counts(&m, &which, &ci));
            assert!(counts(&m, &which, &s.checker()));
        }
        let answers = sv_check::notes::read_answers(&catalog, &notes_after);
        assert!(matches!(
            answers.recorded("V6.1.1", &ci),
            Ok(Sealed::Signed { .. })
        ));
        // Nothing is asked the third time.
        let (result, out) = s.run("");
        result.unwrap();
        assert!(!out.contains("Sign them again"), "{out}");
        assert!(out.contains("Nothing in"), "{out}");
    }

    #[test]
    fn only_an_older_seal_that_holds_here_is_signed_again_without_asking() {
        // One entry sealed with this computer's review key, and one with another computer's: the
        // first is offered to be signed again at one yes, the second is asked about, since this
        // computer cannot tell it from one the AI coding tool made up.
        let s = Scratch::new("older");
        let fp = sv_check::review::named("ast.open-redirect", "app.py", LINE);
        let entry = |why: &str| {
            format!(
                "\n[[finding-review]]\nrule = \"ast.open-redirect\"\nfile = \"app.py\"\n\
                 fingerprint = \"{fp}\"\nverdict = \"false-alarm\"\nwhy = \"{why}\"\n\
                 by = \"owner\"\non = \"2026-10-05\"\n"
            )
        };
        let theirs_why = "Another reason, on another computer, and long enough to be one.";
        with_app(&s, &format!("{HEAD}{}{}", entry(WHY), entry(theirs_why)));
        let (here, _) = Key::load_or_make_in(&s.keys()).unwrap();
        let (there, _) = Key::load_or_make_in(&s.0.join("there")).unwrap();
        let app = App::of(&s.app()).unwrap();
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        let mut doc: toml_edit::DocumentMut = s.manifest().parse().unwrap();
        for (i, key) in [(0, &here), (1, &there)] {
            let seal = key.for_app(&app).seal(&sv_check::seal::as_strs(
                &sv_check::seal::finding_review_fields(&m.finding_review[i]),
            ));
            finding_table(&mut doc, i)
                .unwrap()
                .insert("seal", toml_edit::value(seal));
        }
        std::fs::write(s.app().join("stackvet.toml"), doc.to_string()).unwrap();
        // Yes to signing again; then Enter for the other, which is asked about.
        let (result, out) = s.run("yes\n\n");
        result.unwrap();
        assert!(out.contains("1 entry was recorded"), "{out}");
        assert!(out.contains("Signed 1 again"), "{out}");
        assert!(out.contains("[1 of 1]"), "{out}");
        assert!(out.contains(theirs_why), "{out}");
        assert!(out.contains("Recorded 0 of 1"), "{out}");
        assert!(finding_counts(&s, 0));
        assert!(!finding_counts(&s, 1));
        let after = s.manifest();
        assert_eq!(after.matches("seal = \"v3:").count(), 1, "{after}");
        assert_eq!(after.matches("seal = \"v2:").count(), 1, "{after}");
        // The signing key `sv review` made is its owner's alone.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(s.keys().join(sv_check::signed::SIGNING_KEY_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn a_list_of_trusted_keys_sv_cannot_read_in_full_is_never_added_to() {
        let s = Scratch::new("bad-list");
        with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
        let manifest = s.manifest();
        std::fs::create_dir_all(s.keys()).unwrap();
        let theirs = sv_check::signed::SigningKey::make_in(&s.0.join("theirs"), None).unwrap();
        let line = theirs
            .trusted_line(&App::of(&s.app()).unwrap())
            .unwrap()
            .replace("namespaces=", "cert-authority,namespaces=");
        std::fs::write(
            s.keys().join(sv_check::signed::TRUSTED_FILE),
            format!("{line}\n"),
        )
        .unwrap();
        let (result, _) = s.run("owner\n");
        let err = format!("{}", result.unwrap_err());
        assert!(err.contains("cert-authority"), "{err}");
        assert_eq!(s.manifest(), manifest);
        assert_eq!(
            std::fs::read_to_string(s.keys().join(sv_check::signed::TRUSTED_FILE)).unwrap(),
            format!("{line}\n")
        );
    }

    #[test]
    fn a_passphrase_is_asked_for_when_chosen_and_nothing_signs_without_it() {
        let s = Scratch::new("passphrase");
        with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
        let (result, out) = s.run_as_typed(
            "\nhorse one\nhorse two\nhorse battery staple\nhorse battery staple\nowner\n",
        );
        result.unwrap();
        assert!(out.contains("The two were not the same"), "{out}");
        assert!(out.contains("Recorded 1 of 1"), "{out}");
        assert!(!out.contains("horse"), "{out}");
        assert!(matches!(
            sv_check::signed::SigningKey::load_from(&s.keys()).unwrap(),
            Some(Stored::Locked(_))
        ));
        assert!(finding_counts(&s, 0));
        // Three wrong passphrases: nothing is recorded, and nothing is asked.
        let manifest = s.manifest();
        std::fs::write(
            s.app().join("stackvet.toml"),
            format!(
                "{manifest}{}",
                proposal("A second reason, long enough to be a reason.")
            ),
        )
        .unwrap();
        let before = s.manifest();
        let (result, out) = s.run_as_typed("wrong\nwrong\nwrong\nowner\n");
        assert!(format!("{}", result.unwrap_err()).contains("Three passphrases"));
        assert!(!out.contains("[1 of 1]"), "{out}");
        assert_eq!(s.manifest(), before);
        // The right one unlocks it.
        let (result, out) = s.run_as_typed("horse battery staple\nowner\n");
        result.unwrap();
        assert!(out.contains("Recorded 1 of 1"), "{out}");
    }

    #[test]
    fn the_owners_own_answers_are_recorded_only_as_the_owners() {
        let s = Scratch::new("own");
        with_app(
            &s,
            &format!(
                "{HEAD}\n# Kept as written.\n[design]\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", \
                 by = \"owner\" }}\n\"V2.2.2\" = {{ answer = \"yes\", by = \"ai-tool\" }}\n\n\
                 [checked-by-hand.'V12.2.2']\nresult = \"done\"\non = \"2026-10-01\"\nby = \"owner\"\n\
                 how = \"Opened the live site; the padlock shows a trusted certificate.\"\n"
            ),
        );
        let notes = "# Security notes\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\n\
                     Written by: owner\n\nFive failed sign-ins in fifteen minutes lock the account for \
                     an hour.\n\n## V8.1.1 — Who may do what\n\nWritten by: AI coding tool\n\n\
                     Administrators may open every page; everyone else only their own.\n\n\
                     ## V2.1.1 — Valid input\n\nWritten by: owner\nSealed by sv review: v1:0000000000000000:\
                     0000000000000000000000000000000000000000000000000000000000000000\n\nNames are at \
                     most eighty letters, and dates are never in the future.\n";
        std::fs::write(s.app().join("security-notes.md"), notes).unwrap();
        // The owner's four, and the tool's notes section between them left as the tool's word. Enter first goes
        // through them one at a time rather than together (backlog 0618; together_tests.rs holds that path).
        let (result, out) = s.run("\nowner\nSam Lee\nyes\nowner\nowner\n\nowner\n");
        result.unwrap();
        // The tool's own answers are not offered as the owner's; its notes section is offered only
        // for a person to confirm (ADR-022, Later).
        assert!(!out.contains("V2.2.2"), "{out}");
        assert!(
            out.contains("Your AI coding tool's answer to requirement V8.1.1"),
            "{out}"
        );
        assert!(out.contains("Left as the tool's word."), "{out}");
        assert!(
            out.contains("Only the app's owner gives these answers"),
            "{out}"
        );
        assert!(out.contains("Five failed sign-ins"), "{out}");
        assert!(out.contains("Recorded 4 of 5"), "{out}");
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        for which in [
            Waiting::DesignAnswer("V8.3.1".into()),
            Waiting::HandAnswer("V12.2.2".into()),
        ] {
            assert!(counts(&m, &which, &s.checker()));
        }
        assert!(m.design["V2.2.2"].seal.is_none());
        assert!(s.manifest().contains("# Kept as written."));
        let after = std::fs::read_to_string(s.app().join("security-notes.md")).unwrap();
        let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
        let answers = sv_check::notes::read_answers(&catalog, &after);
        assert!(answers.recorded("V6.1.1", &s.checker()).is_ok(), "{after}");
        assert!(answers.recorded("V8.1.1", &s.checker()).is_err());
        // A seal that did not hold was replaced, not added to.
        assert!(answers.recorded("V2.1.1", &s.checker()).is_ok(), "{after}");
        assert_eq!(
            after.matches(sv_check::notes::SEALED_BY).count(),
            2,
            "{after}"
        );
        // Only the seal lines changed.
        let added: Vec<&str> = after
            .lines()
            .filter(|l| !notes.lines().any(|n| n == *l))
            .collect();
        assert_eq!(added.len(), 2, "{after}");
        assert!(
            added
                .iter()
                .all(|l| l.starts_with(sv_check::notes::SEALED_BY))
        );
        // The second time, only the tool's section waits, for confirming.
        let (result, out) = s.run("");
        result.unwrap();
        assert!(out.contains("1 entry is not recorded"), "{out}");
        assert!(out.contains("requirement V8.1.1"), "{out}");
        assert!(!out.contains("requirement V6.1.1"), "{out}");
    }

    #[test]
    fn an_owners_section_of_the_decisions_file_is_recorded_under_its_own_heading() {
        // design-decisions.md's sections go by headings with no id (`sv_check::decisions`); the one
        // marked as the owner's is offered and sealed, the tool's is offered only for confirming
        // (ADR-022, Later), and a section that counts toward nothing is never offered.
        let s = Scratch::new("decisions");
        with_app(&s, HEAD);
        let decisions = "# Design decisions\n\n## When to bring in a person\n\nWritten by: owner\n\n\
                         The app keeps health data, so a person should review the design.\n\n\
                         ## What we do if something goes wrong\n\nWritten by: owner\n\nTake the app \
                         offline from the hosting dashboard, rotate the database password, and email \
                         everyone affected within three days.\n\n## Rules that might apply\n\n\
                         Written by: AI coding tool\n\nHealth data of people in Europe: the GDPR may \
                         apply, so ask someone qualified.\n";
        std::fs::write(s.app().join(sv_check::decisions::FILE), decisions).unwrap();
        let (result, out) = s.run("owner\n\n");
        result.unwrap();
        assert!(
            out.contains("SBD-MT-06") && out.contains("Take the app"),
            "{out}"
        );
        assert!(!out.contains("health data, so a person"), "{out}");
        assert!(
            out.contains("Your AI coding tool's answer to requirement SBD-AC-06"),
            "{out}"
        );
        assert!(out.contains("Recorded 1 of 2"), "{out}");
        let after = std::fs::read_to_string(s.app().join(sv_check::decisions::FILE)).unwrap();
        let catalog = sv_check::notes::Catalog::load(&crate::decisions_path()).unwrap();
        let answers = sv_check::notes::read_answers(&catalog, &after);
        assert!(
            answers.recorded("SBD-MT-06", &s.checker()).is_ok(),
            "{after}"
        );
        assert!(answers.recorded("SBD-AC-06", &s.checker()).is_err());
        // Only the seal line was added, under the section it is for.
        let added: Vec<&str> = after
            .lines()
            .filter(|l| !decisions.lines().any(|n| n == *l))
            .collect();
        assert_eq!(added.len(), 1, "{after}");
        let seal_at = after.find(sv_check::notes::SEALED_BY).unwrap();
        assert!(
            after.find("## What we do if").unwrap() < seal_at
                && seal_at < after.find("## Rules that might apply").unwrap(),
            "{after}"
        );
        let (result, out) = s.run("");
        result.unwrap();
        assert!(out.contains("1 entry is not recorded"), "{out}");
        assert!(out.contains("requirement SBD-AC-06"), "{out}");
    }

    #[test]
    fn without_a_home_folder_nothing_is_asked() {
        let s = Scratch::new("no-home");
        with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
        let mut out = Vec::new();
        let result = review(
            &s.app(),
            None,
            &mut std::io::Cursor::new(b"owner\n".to_vec()),
            &mut out,
            &mut ask,
        );
        assert!(result.is_err());
        assert!(!s.manifest().contains("seal"));
    }

    #[test]
    fn an_earlier_fingerprint_on_identical_lines_is_left_and_todays_shows_its_one_line() {
        let s = Scratch::new("identical");
        std::fs::write(
            s.app().join("app.py"),
            format!("def a():\n    {LINE}\n\ndef b():\n    {LINE}\n"),
        )
        .unwrap();
        let entry = |fp: &str| {
            format!(
                "{HEAD}[[finding-review]]\nrule = \"ast.open-redirect\"\nfile = \"app.py\"\n\
                 fingerprint = \"{fp}\"\nverdict = \"false-alarm\"\nwhy = \"{WHY}\"\n"
            )
        };
        // The earlier form names both lines, so recording it would count for neither: left.
        let earlier = entry(&sv_check::review::named(
            "ast.open-redirect",
            "app.py",
            LINE,
        ));
        std::fs::write(s.app().join("stackvet.toml"), &earlier).unwrap();
        let (result, out) = s.run("owner\n");
        result.unwrap();
        assert!(
            out.contains("Lines 2, 5 read the same") && out.contains("Left as it is"),
            "{out}"
        );
        assert!(out.contains("Recorded 0 of 1"), "{out}");
        // Nothing was asked about the entry, so the `owner` typed went to the last question, the
        // answers that set the level (ADR-024, Later, 9 October 2026), which is all that was added.
        assert!(out.contains("Confirmed as your answers"), "{out}");
        assert_eq!(
            s.manifest().split("\n[scope-review]\n").next(),
            Some(earlier.as_str())
        );
        // Today's form names the second line alone, and is recorded as it is.
        let mut second = vec![sv_check::finding::Finding {
            evidence: Vec::new(),
            rule_id: "ast.open-redirect".into(),
            location: sv_check::finding::Location {
                file: "app.py".into(),
                line: 5,
            },
            ..first_finding()
        }];
        sv_check::review::fill_fingerprints(&s.app(), &mut second);
        let todays = entry(&second[0].fingerprint);
        std::fs::write(s.app().join("stackvet.toml"), &todays).unwrap();
        let (result, out) = s.run("owner\n");
        result.unwrap();
        assert!(out.contains(&format!("Line 5: {LINE}")), "{out}");
        assert!(out.contains("Recorded 1 of 1"), "{out}");
        assert!(s.manifest().contains(&second[0].fingerprint));
        assert!(finding_counts(&s, 0));
    }

    fn first_finding() -> sv_check::finding::Finding {
        sv_check::finding::Finding {
            evidence: Vec::new(),
            rule_id: String::new(),
            title: String::new(),
            severity: sv_check::finding::Severity::High,
            confidence: sv_check::finding::Confidence::Medium,
            location: sv_check::finding::Location {
                file: String::new(),
                line: 1,
            },
            secret: None,
            requirement_ids: Vec::new(),
            cwe: Vec::new(),
            description: String::new(),
            impact: String::new(),
            fix: String::new(),
            also_reported_by: Vec::new(),
            fingerprint: String::new(),
            earlier_fingerprints: Vec::new(),
            marked_test_code: false,
            bundled_library: None,
            outranked: None,
            also_on_this_line: Vec::new(),
            vulnerability: None,
            help_uri: None,
        }
    }

    #[test]
    fn what_the_review_writes_shows_control_characters_rather_than_sending_them() {
        let mut out = Visible(Vec::new());
        write!(out, "Set aside \u{1b}]52;c;cHduZWQ=\u{7}this?\n\tyes\r").unwrap();
        let shown = String::from_utf8(out.0).unwrap();
        assert_eq!(
            shown,
            "Set aside \\u{001b}]52;c;cHduZWQ=\\u{0007}this?\n\tyes\\u{000d}"
        );
    }
}
