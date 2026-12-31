//! `sv weaken`: one sign-in check at a time is taken out of a copy of the person's app, to see whether their own tests
//! notice (backlog 1056; ADR-190).
//!
//! What to take out is `sv_check::route_guards::removable`'s to find, and what a result means is `sv_check::weaken`'s to
//! decide. This makes the copy, starts it behind the same fence as `sv run`, and says what happened. It credits nothing,
//! is in no report, and changes nothing in the app's own folder.

use crate::exit;
use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use sv_check::adapters::PrivateFolder;
use sv_check::probes::ProbeRequest;
use sv_check::route_guards::removable::{self, Found, SignInCheck, Why};
use sv_check::weaken::{Before, NoBefore, Page, Seen, Tests, Unclear, Verdict};
use sv_manifest::Manifest;
use sv_run::{RunOutcome, RunPlan};

/// How many checks are taken out unless more are asked for (the owner's choice, 30 December 2026).
pub const USUAL: usize = 5;

/// The most pages asked for in one start.
const MOST_ASKED: usize = 60;

/// The most an app's folder may hold to be copied.
const MOST_COPIED: u64 = 2 * 1024 * 1024 * 1024;

/// How old a copy left behind by a run that was killed must be before the next one removes it: older than any run takes.
const LEFT_BEHIND: std::time::Duration = std::time::Duration::from_secs(3 * 24 * 60 * 60);

/// Starts the copy, asks the questions, and runs the app's tests; or says in words why it could not.
pub type Start<'a> = dyn Fn(&RunPlan, &[ProbeRequest]) -> Result<Seen, String> + 'a;

/// `sv weaken` for the app in `app_dir`, on the container program of this computer.
pub fn run(app_dir: &Path, most: usize) -> Result<i32> {
    let manifest = Manifest::load_in(app_dir)?.0;
    if let Some(why) =
        crate::fetch::why_not_start(app_dir, manifest.stack.run.install == Some(true))
    {
        println!("Not assessed: {why}.");
        return Ok(exit::NOT_ASSESSED);
    }
    let backend = match sv_run::detect() {
        Ok(backend) => backend,
        Err(e) => {
            println!("Not assessed.\n\n{}", said(&e));
            return Ok(exit::NOT_ASSESSED);
        }
    };
    // From here on Ctrl-C is seen between one step and the next, so the copy is removed.
    sv_run::catch_interrupts();
    let start = |plan: &RunPlan, asked: &[ProbeRequest]| {
        let outcome = backend.run(plan, asked).map_err(|e| said(&e.reason))?;
        seen(&outcome, asked)
    };
    let kept_in = copies_folder();
    let status = weaken(&manifest, app_dir, &kept_in, most, &start, &mut |line| {
        println!("{line}");
    })?;
    if sv_run::interrupted() {
        eprintln!("Stopped with Ctrl-C. The copy, its containers, and its network were removed.");
        exit::exit_with(exit::INTERRUPTED);
    }
    Ok(status)
}

fn said(why: &sv_run::CannotRun) -> String {
    crate::cannot_run_said(&why.explain(), why.kind())
}

/// Where the copy is made. Under the home folder, since a container program on a Mac may be able to read nothing else
/// (ADR-019), and never beside the app, whose folders are the person's.
fn copies_folder() -> PathBuf {
    sv_frameworks::home::state()
        .unwrap_or_else(std::env::temp_dir)
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("weaken")
}

/// What one start showed, or why it shows nothing.
fn seen(outcome: &RunOutcome, asked: &[ProbeRequest]) -> Result<Seen, String> {
    let Some(tests) = &outcome.tests else {
        return Err("your tests could not be started in the app's container".to_owned());
    };
    if let Some(limit) = tests.stopped_after {
        return Err(format!(
            "your tests were still running after {}, and were stopped",
            minutes(limit)
        ));
    }
    if let Some(lost) = &tests.database_lost {
        return Err(format!("the app's database had stopped: {lost}"));
    }
    let cases = sv_check::suite::reported_cases(tests.report.as_deref()).and_then(Result::ok);
    Ok(Seen {
        pages: asked
            .iter()
            .map(|question| {
                let answer = outcome.probe_responses.iter().find(|a| a.id == question.id);
                (question.path.clone(), Page::of(answer))
            })
            .collect(),
        tests: Tests::new(tests.exit_code, cases.as_deref()).that_printed(&tests.output),
    })
}

/// The whole of it, with `start` in place of the container program, and each line said through `say`.
pub fn weaken(
    manifest: &Manifest,
    app_dir: &Path,
    kept_in: &Path,
    most: usize,
    start: &Start,
    say: &mut dyn FnMut(&str),
) -> Result<i32> {
    let mut plan = match RunPlan::from_manifest(manifest, app_dir) {
        Ok(plan) => plan,
        Err(e) => return not_assessed(say, said(&e)),
    };
    if plan.test.is_none() {
        return not_assessed(say,
            "stackvet.toml names no tests (`test` under `[stack.run]`), so there is nothing that could notice.".to_owned(),
        );
    }
    let copy = Copy::of(&plan.app_dir, kept_in)?;
    let found = removable::find(&sv_scan::files::Listing::of(&copy.app));
    if found.checks.is_empty() {
        return not_assessed(
            say,
            format!(
                "sv found no sign-in check it can take out. It reads `@login_required` and the like on Flask and Django \
             pages, not a check inside a page's own code, or one on every page at once.{}",
                passed_over(&found)
            ),
        );
    }
    plan.app_dir.clone_from(&copy.app);
    plan.only_given_questions = true;
    let asked = questions(&plan.health_path, &found.checks);

    say(&format!(
        "Your app's folder is not changed: sv works on a copy, and removes it afterward.\n\n\
         sv found {} with a sign-in check it can take out.{}\n\n\
         First, the copy as it is, twice, to see that your tests pass and answer the same both times…",
        counted(found.checks.len(), "page", "pages"),
        passed_over(&found),
    ));
    let first = match start(&plan, &asked) {
        Ok(seen) => seen,
        // Stopped with Ctrl-C, which says nothing about the app.
        Err(_) if sv_run::interrupted() => return Ok(exit::INTERRUPTED),
        Err(why) => return not_assessed(say, why),
    };
    if sv_run::interrupted() {
        return Ok(exit::INTERRUPTED);
    }
    let began = std::time::Instant::now();
    let second = match start(&plan, &asked) {
        Ok(seen) => seen,
        // Stopped with Ctrl-C, which says nothing about the app.
        Err(_) if sv_run::interrupted() => return Ok(exit::INTERRUPTED),
        Err(why) => return not_assessed(say, why),
    };
    let each = began.elapsed();
    let before = match Before::of(first, second) {
        Ok(before) => before,
        Err(why) => return not_assessed(say, no_before(&why)),
    };

    // Only a page a stranger is turned away from, both times, has anything to lose.
    let (refused, open): (Vec<&SignInCheck>, Vec<&SignInCheck>) = found
        .checks
        .iter()
        .partition(|c| before.page(&c.address) == Some(&Page::Refused));
    let trying = &refused[..refused.len().min(most)];
    if !open.is_empty() {
        say(&format!(
            "\nNot tried, because a stranger was not turned away from them to begin with, or was answered two ways:\n{}",
            open.iter()
                .map(|c| {
                    let answered = match before.page(&c.address) {
                        Some(Page::Opened) => {
                            "it opened, with the check in place: look at this one"
                        }
                        Some(Page::Other(404)) => {
                            "no such page: the app may have it switched off, or sv may have its address wrong"
                        }
                        Some(Page::Other(405)) => "it takes no plain request, as an address for a form does not",
                        _ => "no answer to go by",
                    };
                    format!(
                        "  {} ({}:{}): {answered}",
                        clean(&c.address),
                        clean(&c.file),
                        c.line
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    if trying.is_empty() {
        return not_assessed(say, "no page is left to try.".to_owned());
    }
    say(&format!(
        "\nYour tests passed both times{}. Now {}, one at a time, about {} each:",
        before
            .passed()
            .map_or(String::new(), |n| format!(" ({n} of them)")),
        if trying.len() == refused.len() {
            counted(trying.len(), "page", "pages")
        } else {
            format!(
                "the first {} of {} pages (`--most {}` tries them all)",
                trying.len(),
                refused.len(),
                refused.len()
            )
        },
        minutes(each),
    ));

    let mut told = 0;
    let mut unnoticed = 0;
    for check in trying {
        let verdict = copy.without(check, || {
            start(&plan, &asked).map_or_else(
                |why| Verdict::CouldNotTell(Unclear::DidNotRun(why)),
                |after| before.compare(&check.address, &after),
            )
        })?;
        // What a start cut short came to is no result.
        if sv_run::interrupted() {
            return Ok(exit::INTERRUPTED);
        }
        told += usize::from(!matches!(verdict, Verdict::CouldNotTell(_)));
        unnoticed += usize::from(matches!(verdict, Verdict::NoTestNoticed(_)));
        let address = clean(&check.address);
        let (short, rest) = verdict.said(&address, before.passed(), &clean);
        say(&format!(
            "\n{address}: {short}.\n  {rest}\n  Taken out: {}.",
            check
                .written
                .iter()
                .map(|w| format!("`{}` at {}:{}", clean(&w.what), clean(&w.file), w.line))
                .collect::<Vec<_>>()
                .join(" and ")
        ));
    }
    say(&format!(
        "\n{} tried: a test failed for {}, no test noticed {}, and sv could not tell for {}.\n\
         This says what your tests did in these runs. It counts toward no requirement, and a test that failed is not proof \
         that a page is well tested.",
        counted(trying.len(), "page", "pages"),
        told - unnoticed,
        unnoticed,
        trying.len() - told
    ));
    Ok(if told == 0 {
        exit::NOT_ASSESSED
    } else {
        exit::CLEAN
    })
}

fn not_assessed(say: &mut dyn FnMut(&str), why: String) -> Result<i32> {
    say(&format!("Not assessed: {why}"));
    Ok(exit::NOT_ASSESSED)
}

/// The questions of every start: the health page, and each page found, as somebody not signed in.
fn questions(health: &str, checks: &[SignInCheck]) -> Vec<ProbeRequest> {
    let mut addresses = vec![health.to_owned()];
    for check in checks {
        if !addresses.contains(&check.address) && addresses.len() <= MOST_ASKED {
            addresses.push(check.address.clone());
        }
    }
    addresses
        .into_iter()
        .enumerate()
        .map(|(n, path)| ProbeRequest {
            id: format!("weaken:{n}"),
            method: "GET".to_owned(),
            path,
            headers: Vec::new(),
            body: None,
        })
        .collect()
}

/// Something the app wrote, fit to print: any key in it cut short, and what cannot be seen written out.
fn clean(written: &str) -> String {
    sv_check::text::invisible_written_out(&sv_check::review::masked(written))
}

fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn minutes(time: std::time::Duration) -> String {
    match time.as_secs() {
        s @ 0..90 => counted(s.max(1) as usize, "second", "seconds"),
        s => counted(s.div_ceil(60) as usize, "minute", "minutes"),
    }
}

fn passed_over(found: &Found) -> String {
    let of = |why: Why| found.passed_over.iter().filter(|p| p.why == why).count();
    let parts: Vec<String> = [
        (
            of(Why::PartToFillIn),
            "has an address with a part to fill in",
            "have an address with a part to fill in",
        ),
        (
            of(Why::OnlyChanges),
            "only takes requests that change something",
            "only take requests that change something",
        ),
        (
            of(Why::AddressNotKnown),
            "has an address that begins with something the code does not say",
            "have an address that begins with something the code does not say",
        ),
        (
            of(Why::NotCleanly),
            "has a check sv cannot take out as a piece of its own",
            "have a check sv cannot take out as a piece of its own",
        ),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    let mut said = String::new();
    if !parts.is_empty() {
        said.push_str(&format!(" Others it passes over: {}.", parts.join("; ")));
    }
    if !found.on_no_page.is_empty() {
        let places: Vec<String> = found
            .on_no_page
            .iter()
            .take(3)
            .map(|w| format!("{}:{}", clean(&w.file), w.line))
            .collect();
        said.push_str(&format!(
            " It also saw {} on code it could not match to a page's address, and tried none of them: {}{}.",
            counted(found.on_no_page.len(), "sign-in check", "sign-in checks"),
            places.join(", "),
            if found.on_no_page.len() > places.len() { ", and others" } else { "" }
        ));
    }
    if !found.unread.is_empty() {
        let names: Vec<String> = found.unread.iter().take(3).map(|f| clean(f)).collect();
        said.push_str(&format!(
            " It could not read {}, and looked for no check there: {}{}.",
            counted(found.unread.len(), "Python file", "Python files"),
            names.join(", "),
            if found.unread.len() > names.len() {
                ", and others"
            } else {
                ""
            }
        ));
    }
    said
}

fn no_before(why: &NoBefore) -> String {
    match why {
        NoBefore::Failing { names, last_lines } => {
            let mut said = "your tests do not pass on the app as it is, so nothing can be learned from them. Get them \
                            passing first"
                .to_owned();
            if !names.is_empty() {
                let names: Vec<String> = names.iter().map(|n| clean(n)).collect();
                said.push_str(&format!(": \"{}\" failed", names.join("\", \"")));
            }
            said.push('.');
            if !last_lines.is_empty() {
                said.push_str(" The last thing they printed:");
                for line in last_lines {
                    // Cut after a key in it is, so half of one is never what is left.
                    let line = clean(line);
                    let short: String = line.chars().take(200).collect();
                    let more = if short.len() < line.len() { "…" } else { "" };
                    said.push_str(&format!("\n    {short}{more}"));
                }
            }
            said
        }
        NoBefore::Differed => {
            "your tests answered two ways on the same app, so a change in them says nothing."
                .to_owned()
        }
        NoBefore::NonePassed => {
            "your tests' report names no test that passed, so there is nothing that could notice."
                .to_owned()
        }
    }
}

/// The copy of an app, removed with the folder it is in.
struct Copy {
    app: PathBuf,
    _folder: PrivateFolder,
}

impl Copy {
    fn of(app_dir: &Path, kept_in: &Path) -> Result<Copy> {
        std::fs::create_dir_all(kept_in)
            .with_context(|| format!("making {}", kept_in.display()))?;
        remove_left_behind(kept_in);
        let real = |p: &Path| {
            sv_frameworks::paths::canonical(p).with_context(|| format!("reading {}", p.display()))
        };
        let from = real(app_dir)?;
        if real(kept_in)?.starts_with(&from) {
            bail!(
                "the app's folder, {}, holds the folder sv keeps its copies in, so it cannot be copied there",
                from.display()
            );
        }
        let folder = PrivateFolder::new_in(kept_in).context("making a folder for the copy")?;
        let app = folder.path().join("app");
        let mut left = MOST_COPIED;
        copy_folder(&from, &app, &mut left)?;
        Ok(Copy {
            app,
            _folder: folder,
        })
    }

    /// Takes `check` out, does `with`, and puts the files back as they were.
    fn without(&self, check: &SignInCheck, with: impl FnOnce() -> Verdict) -> Result<Verdict> {
        let read = |file: &str| std::fs::read_to_string(self.file(file)?).ok();
        let Some(texts) = check.taken_out(&read) else {
            return Ok(Verdict::CouldNotTell(Unclear::NotTakenOut));
        };
        let mut before: BTreeMap<PathBuf, Vec<u8>> = BTreeMap::new();
        for (file, text) in &texts {
            let path = self
                .file(file)
                .with_context(|| format!("{file} is not a file of the copy"))?;
            before.insert(path.clone(), std::fs::read(&path)?);
            std::fs::write(&path, text).with_context(|| format!("changing the copy of {file}"))?;
        }
        let verdict = with();
        for (path, bytes) in before {
            std::fs::write(&path, bytes).context("putting the copy back as it was")?;
        }
        Ok(verdict)
    }

    /// A file of the copy, when it is one: an ordinary file whose folders are the copy's own. A link would lead out of it.
    fn file(&self, relative: &str) -> Option<PathBuf> {
        let path = sv_frameworks::paths::canonical(self.app.join(relative)).ok()?;
        let inside = path.starts_with(sv_frameworks::paths::canonical(&self.app).ok()?);
        let ordinary =
            std::fs::symlink_metadata(self.app.join(relative)).is_ok_and(|m| m.is_file());
        (inside && ordinary).then_some(path)
    }
}

/// Copies a folder's files, folders, and links, each link as a link. `.git` stays behind, since a copy has no use for its
/// history, and so does anything that is not a file, a folder, or a link.
fn copy_folder(from: &Path, to: &Path, left: &mut u64) -> Result<()> {
    std::fs::create_dir(to).with_context(|| format!("making {}", to.display()))?;
    let entries = std::fs::read_dir(from).with_context(|| format!("reading {}", from.display()))?;
    for entry in entries {
        if sv_run::interrupted() {
            bail!("stopped with Ctrl-C while copying the app; the copy was removed");
        }
        let entry = entry.with_context(|| format!("reading {}", from.display()))?;
        let (path, into) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if entry.file_name() == ".git" {
            continue;
        }
        if kind.is_dir() {
            copy_folder(&path, &into, left)?;
        } else if kind.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(&path)?, &into)
                .with_context(|| format!("copying the link {}", path.display()))?;
        } else if kind.is_file() {
            let size = entry.metadata()?.len();
            *left = left.checked_sub(size).with_context(|| {
                format!(
                    "the app's folder holds more than {} GB, which is more than sv will copy",
                    MOST_COPIED >> 30
                )
            })?;
            std::fs::copy(&path, &into).with_context(|| format!("copying {}", path.display()))?;
        }
    }
    // Last, since a folder nobody may write in could not be filled.
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions()).ok();
    Ok(())
}

/// Removes the copies of runs that were killed before they could. The folder holds nothing but copies `sv` made.
fn remove_left_behind(kept_in: &Path) {
    for entry in std::fs::read_dir(kept_in).into_iter().flatten().flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LEFT_BEHIND));
        let ours = entry.file_name().to_string_lossy().starts_with("sv-tools-");
        if ours && old && entry.file_type().is_ok_and(|t| t.is_dir()) {
            std::fs::remove_dir_all(entry.path()).ok();
        }
    }
}

#[cfg(test)]
#[path = "weaken_tests.rs"]
mod tests;
