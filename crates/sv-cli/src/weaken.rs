//! `sv weaken`: one sign-in check at a time is taken out of a copy of the person's app, to see whether their own tests
//! notice (backlog 1056; ADR-190).
//!
//! What to take out is `sv_check::route_guards::removable`'s to find, and what a result means is `sv_check::weaken`'s to
//! decide. This makes the copy, starts it behind the same fence as `sv run`, and says what happened. It credits nothing,
//! is in no report, and changes nothing in the app's own folder.

use crate::exit;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use sv_check::adapters::PrivateFolder;
use sv_check::probes::ProbeRequest;
use sv_check::probes::WHOLE_ID;
use sv_check::route_guards::removable::records::{self, Record};
use sv_check::route_guards::removable::{self, Found, GroupPage, SignInCheck, Why};
use sv_check::signed_in::second_person::{self, AtRecord, Shown};
use sv_check::weaken::{Before, NoBefore, Page, Seen, Tests, Unclear, Verdict, made_up};
use sv_manifest::Manifest;
use sv_run::{RunOutcome, RunPlan};

/// How many checks are taken out unless more are asked for (the owner's choice, 30 December 2026).
pub const USUAL: usize = 5;

/// The most pages asked for in one start, besides the health page. One about a record is asked for three times.
/// Said in words where a page is left out.
const MOST_ASKED: usize = 200;

/// The most kinds of record named in the sentence to hand on.
const MOST_KINDS: usize = 12;

/// The most an app's folder may hold to be copied.
const MOST_COPIED: u64 = 2 * 1024 * 1024 * 1024;

/// How old a copy left behind by a run that was killed must be before the next one removes it: older than any run takes.
const LEFT_BEHIND: std::time::Duration = std::time::Duration::from_secs(3 * 24 * 60 * 60);

/// How to have the tests counted, for a person whose tests write no report `sv` can read.
const COUNT_THE_TESTS: &str = "\nTo have your tests counted, ask your AI coding tool: \"Have the test command in \
    stackvet.toml write a report in JUnit XML, TAP, or JSON to a file in /sv-reports, and name that file as `test-report` \
    under `[stack.run]`. Then check that the report names every test.\"";

/// Starts the copy, asks the questions, and runs the app's tests; or says in words why it could not.
pub type Start<'a> = dyn Fn(&RunPlan, &[ProbeRequest]) -> Result<Seen, NothingSeen> + 'a;

/// Starts the copy and asks for the pages of `RunPlan::as_two_people` as both test users, running no test; or says why not.
pub type AskAsTwo<'a> = dyn Fn(&RunPlan) -> Result<Vec<Shown>, String> + 'a;

/// Why a start of the copy showed nothing, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NothingSeen {
    /// The app answered, and had stopped before its tests. With a check taken out, that is what taking it out did.
    AppStopped(String),
    /// Anything else, which need not be the app's doing.
    Other(String),
}

impl std::fmt::Display for NothingSeen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (NothingSeen::AppStopped(why) | NothingSeen::Other(why)) = self;
        f.write_str(why)
    }
}

impl From<String> for NothingSeen {
    fn from(why: String) -> NothingSeen {
        NothingSeen::Other(why)
    }
}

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
    let as_two = |plan: &RunPlan| {
        let outcome = backend.run(plan, &[]).map_err(|e| said(&e.reason))?;
        outcome
            .as_two_people
            .unwrap_or_else(|| Err("the pages were not asked for".to_owned()))
    };
    let kept_in = copies_folder();
    let status = weaken(
        &manifest,
        app_dir,
        &kept_in,
        most,
        &start,
        &as_two,
        &mut |line| println!("{line}"),
    )?;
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
fn seen(outcome: &RunOutcome, asked: &[ProbeRequest]) -> Result<Seen, NothingSeen> {
    let Some(tests) = &outcome.tests else {
        return Err("your tests could not be started in the app's container"
            .to_owned()
            .into());
    };
    if let Some(limit) = tests.stopped_after {
        return Err(format!(
            "your tests were still running after {}, and were stopped",
            minutes(limit)
        )
        .into());
    }
    if let Some(why) = &tests.not_started {
        let said = format!("your tests could not be started: {why}");
        return Err(match why {
            sv_run::NotStarted::AppStopped(_) => NothingSeen::AppStopped(said),
            sv_run::NotStarted::CouldNotAsk(_) => NothingSeen::Other(said),
        });
    }
    if let Some(lost) = &tests.database_lost {
        return Err(format!("the app's database had stopped: {lost}").into());
    }
    // ADR-124: nothing the setup step printed is said. As in `sv run`, a value under four characters would match ordinary
    // text.
    let hidden = |text: &str| {
        let values = outcome.setup_values.values();
        values
            .filter(|v| v.chars().count() >= 4)
            .fold(text.to_owned(), |text, value| {
                text.replace(value, sv_check::script::SEED_VALUE_SHOWN)
            })
    };
    let (cases, no_names) = match sv_check::suite::reported_cases(tests.report.as_deref()) {
        Some(Ok(cases)) => (Some(cases), None),
        // A report that names no test, or has nothing in it. What the tests printed is not asked: they can print anything.
        Some(Err(refused)) if refused.names_none => (Some(Vec::new()), None),
        None if tests.report_empty => (Some(Vec::new()), None),
        Some(Err(refused)) => (
            None,
            Some(format!(
                "the report it wrote could not be read: {}",
                hidden(&refused.why)
            )),
        ),
        None => (None, tests.report_note.clone()),
    };
    Ok(Seen {
        pages: asked
            .iter()
            .filter(|question| !question.id.contains(MADE_UP))
            .map(|question| {
                let answer = outcome.probe_responses.iter().find(|a| a.id == question.id);
                (question.path.clone(), Page::of(answer))
            })
            .collect(),
        no_record_shown: no_record_shown(outcome, asked),
        tests: Tests {
            no_names,
            ..Tests::new(tests.exit_code, cases.as_deref()).that_printed(&hidden(&tests.output))
        },
    })
}

/// The whole of it, with `start` in place of the container program, and each line said through `say`.
pub fn weaken(
    manifest: &Manifest,
    app_dir: &Path,
    kept_in: &Path,
    most: usize,
    start: &Start,
    as_two: &AskAsTwo,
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
    let run = &manifest.stack.run;
    let mut records = Vec::new();
    for line in &run.records {
        match Record::read(line) {
            Ok(record) => records.push(record),
            Err(why) => {
                return not_assessed(
                    say,
                    format!(
                        "`records` in stackvet.toml names {}, which is not an address sv can ask for: {}.",
                        clean(&format!("{line:?}")),
                        clean(&why)
                    ),
                );
            }
        }
    }
    if let Some(name) = records.iter().flat_map(Record::cites).next()
        && run.setup().is_none()
    {
        return not_assessed(
            say,
            format!(
                "`records` in stackvet.toml cites `{{seed:{name}}}`, and no `seed` is set that would print it."
            ),
        );
    }
    let copy = Copy::of(&plan.app_dir, kept_in)?;
    let found = removable::find(&sv_scan::files::Listing::of(&copy.app), &records);
    plan.app_dir.clone_from(&copy.app);
    plan.only_given_questions = true;
    if !found.about_records.is_empty() {
        say(&format!("{NOT_CHANGED}\n"));
        asked_as_two(&mut plan, run.setup(), &found.about_records, as_two, say);
        if sv_run::interrupted() {
            return Ok(exit::INTERRUPTED);
        }
    }
    if found.checks.is_empty() {
        return not_assessed(
            say,
            format!(
                "sv found no sign-in check it can take out. It reads `@login_required` and the like on Flask and Django \
             pages, and `requireAuth` and the like on Express pages, on one page or a group of them. It does not read a \
             check inside a page's own code, or one on every page at once in Flask or Django.{}{}",
                passed_over(&found),
                records_said(&found)
            ),
        );
    }
    // Only for the records: with none named, a start is what it was.
    plan.setup = found
        .checks
        .iter()
        .any(|c| c.pages().iter().any(|(_, made_up)| made_up.is_some()))
        .then(|| run.setup().map(str::to_owned))
        .flatten();
    let asked = questions(&plan.health_path, &found.checks);

    say(&format!(
        "{}sv found {} it can take out.{}{}\n\n\
         First, the copy as it is, twice, to see that your tests pass and answer the same both times…",
        if found.about_records.is_empty() {
            format!("{NOT_CHANGED}\n\n")
        } else {
            "\n".to_owned()
        },
        checks_found(&found.checks),
        passed_over(&found),
        records_said(&found),
    ));
    let first = match start(&plan, &asked) {
        Ok(seen) => seen,
        // Stopped with Ctrl-C, which says nothing about the app.
        Err(_) if sv_run::interrupted() => return Ok(exit::INTERRUPTED),
        Err(why) => return not_assessed(say, why.to_string()),
    };
    if sv_run::interrupted() {
        return Ok(exit::INTERRUPTED);
    }
    let began = std::time::Instant::now();
    let second = match start(&plan, &asked) {
        Ok(seen) => seen,
        // Stopped with Ctrl-C, which says nothing about the app.
        Err(_) if sv_run::interrupted() => return Ok(exit::INTERRUPTED),
        Err(why) => return not_assessed(say, why.to_string()),
    };
    let each = began.elapsed();
    let before = match Before::of(first, second) {
        Ok(before) => before,
        Err(why) => return not_assessed(say, no_before(&why)),
    };

    // Only a page a stranger is turned away from, both times, has anything to lose.
    let (refused, open): (Vec<&SignInCheck>, Vec<&SignInCheck>) =
        found.checks.iter().partition(|c| {
            c.pages()
                .iter()
                .any(|(address, _)| before.page(address) == Some(&Page::Refused))
        });
    let trying = &refused[..refused.len().min(most)];
    let (one, many) = if trying.iter().any(|c| c.group.is_some()) {
        ("check", "checks")
    } else {
        ("page", "pages")
    };
    if !open.is_empty() {
        say(&format!(
            "\nNot tried, because a stranger was not turned away from them to begin with, or was answered two ways:\n{}",
            open.iter()
                .map(|c| {
                    let answered = match before.page(&c.address) {
                        _ if c.group.is_some() => "none of the pages behind it that sv asked for turned a stranger away",
                        Some(Page::Opened) if before.showed_no_record(&c.address) => {
                            "it opened, and read the same for a record that sv made up: this one may not be there"
                        }
                        Some(Page::Opened) => {
                            "it opened, with the check in place: look at this one"
                        }
                        Some(Page::Other(404)) => {
                            "no such page: the app may have it switched off, or sv may have its address wrong"
                        }
                        Some(Page::Other(405)) => "it takes no plain request, as an address for a form does not",
                        None => "never asked for: sv has a limit of 200 pages",
                        _ => "no answer to go by",
                    };
                    format!(
                        "  {} ({}:{}): {answered}",
                        shown(c),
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
    let passed = match before.passed() {
        Some(n) => format!("Your tests passed both times ({n} of them)."),
        None => format!(
            "Your test command passed both times, but sv cannot tell how many tests it ran, or whether it ran any: {}. \
             So \"no test noticed\" may only mean that no test ran.",
            match before.no_names() {
                Some(why) if plan.test_report.is_some() => clean(why),
                _ => "stackvet.toml names no report that it writes".to_owned(),
            }
        ),
    };
    say(&format!(
        "\n{passed} Now {}, one at a time, about {} each:",
        if trying.len() == refused.len() {
            counted(trying.len(), one, many)
        } else {
            format!(
                "the first {} of {} {many} (`--most {}` tries them all)",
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
                |why| {
                    Verdict::CouldNotTell(match why {
                        NothingSeen::AppStopped(_) => Unclear::Stopped,
                        NothingSeen::Other(why) => Unclear::DidNotRun(why),
                    })
                },
                |after| match &check.group {
                    Some(pages) => {
                        let named = |p: &removable::GroupPage| {
                            let named = if p.address.contains("{seed:") {
                                &p.path
                            } else {
                                &p.address
                            };
                            (p.address.clone(), named.clone())
                        };
                        let pages: Vec<(String, String)> = pages.iter().map(named).collect();
                        before.compare_group(&pages, &after)
                    }
                    None => before.compare(&check.address, &after),
                },
            )
        })?;
        // What a start cut short came to is no result.
        if sv_run::interrupted() {
            return Ok(exit::INTERRUPTED);
        }
        told += usize::from(!matches!(verdict, Verdict::CouldNotTell(_)));
        unnoticed += usize::from(matches!(verdict, Verdict::NoTestNoticed(_)));
        let address = shown(check);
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
        counted(trying.len(), one, many),
        told - unnoticed,
        unnoticed,
        trying.len() - told
    ));
    if before.passed().is_none() {
        say(COUNT_THE_TESTS);
    }
    Ok(if told == 0 {
        exit::NOT_ASSESSED
    } else {
        exit::CLEAN
    })
}

const NOT_CHANGED: &str =
    "Your app's folder is not changed: sv works on a copy, and removes it afterward.";

/// The most pages asked for as two people: each is asked for six times. Said in words where a page is left out.
const MOST_AS_TWO: usize = 100;

/// Asks for the pages about a record as both test users, with nothing taken out, and says what came of it (ADR-196, step
/// one). In a start of its own that runs no test: a sign-in leaves things behind that a test could trip over.
fn asked_as_two(
    plan: &mut RunPlan,
    setup: Option<&str>,
    pages: &[GroupPage],
    as_two: &AskAsTwo,
    say: &mut dyn FnMut(&str),
) {
    if let Some(why) = second_person::missing(plan.users.as_ref()) {
        say(&format!(
            "Not asked: whether a second person could open {}. {why}.",
            counted(
                pages.len(),
                "page about somebody else's record",
                "pages about somebody else's record"
            )
        ));
        return;
    }
    let asked = &pages[..pages.len().min(MOST_AS_TWO)];
    say(&format!(
        "With nothing taken out, sv asks for {} as both of your test users: could a second person open what belongs to the \
         first?",
        counted(asked.len(), "page about a record", "pages about a record"),
    ));
    let (test, setup_before) = (plan.test.take(), plan.setup.take());
    plan.setup = setup.map(str::to_owned);
    plan.as_two_people = asked
        .iter()
        .filter_map(|page| {
            Some(AtRecord {
                address: page.address.clone(),
                made_up: page.made_up.clone()?,
            })
        })
        .collect();
    let answers = as_two(plan);
    plan.as_two_people.clear();
    (plan.test, plan.setup) = (test, setup_before);
    if sv_run::interrupted() {
        return;
    }
    say(&match answers {
        Ok(answers) => said_as_two(asked, &answers, pages.len() - asked.len()),
        Err(why) => format!("  sv could not tell: {}.", clean(why.trim_end_matches('.'))),
    });
}

/// What the answers come to, page by page. A question for the person, and never a finding.
fn said_as_two(pages: &[GroupPage], answers: &[Shown], left: usize) -> String {
    let of = |shown: Shown| -> Vec<String> {
        pages
            .iter()
            .zip(answers)
            .filter(|(_, answer)| **answer == shown)
            .map(|(page, _)| {
                let cites = page.address.contains("{seed:");
                clean(if cites { &page.path } else { &page.address })
            })
            .collect()
    };
    let mut out = Vec::new();
    let same = of(Shown::Same);
    if !same.is_empty() {
        out.push(format!(
            "  A second person could open {} too, and was shown what {} owner is shown:\n    {}\n  {} meant to be shared?",
            counted(same.len(), "page", "pages"),
            if same.len() == 1 { "its" } else { "their" },
            same.join("\n    "),
            if same.len() == 1 { "Is it" } else { "Are they" },
        ));
    }
    let asks = !out.is_empty() || answers.contains(&Shown::Otherwise);
    for (shown, what) in [
        (
            Shown::Otherwise,
            "Could not tell, and worth a look. It opened for the second person, and was not the same page as its owner is \
             shown",
        ),
        (
            Shown::Anybody,
            "Opened for somebody not signed in too, so sv did not compare the two people",
        ),
        (
            Shown::TurnedAway,
            "The second person was turned away, and the owner was not",
        ),
        (
            Shown::NotToTheOwner,
            "Could not tell, since the first test user was not shown a record there either. The page may be switched off, \
             or only send people on. Or the record is not theirs: your setup step must make it for the first user, \
             `SV_USER_A`",
        ),
        (
            Shown::NoAnswer,
            "Could not tell. There was no answer to go by",
        ),
    ] {
        let pages = of(shown);
        if !pages.is_empty() {
            out.push(format!("  {what}: {}.", pages.join(", ")));
        }
    }
    if left > 0 {
        out.push(format!(
            "  Not asked for, since sv has a limit of {MOST_AS_TWO}: {left} more."
        ));
    }
    if asks {
        out.push(
            "  This is a question and not a fault found: sv cannot know which records are meant to be shared, or whether \
             your second test user has a role that may see everything."
                .to_owned(),
        );
    }
    out.push(
        "  Only opening a page was tried. Whether a second person could change or delete a record was not.".to_owned(),
    );
    out.join("\n")
}

/// How many checks can be taken out, those on one page and those on a group of them.
fn checks_found(checks: &[SignInCheck]) -> String {
    let groups = checks.iter().filter(|c| c.group.is_some()).count();
    let single = checks.len() - groups;
    let pages = format!(
        "{} with a sign-in check of {} own",
        counted(single, "page", "pages"),
        if single == 1 { "its" } else { "their" }
    );
    match (single, groups) {
        (_, 0) => format!("{} with a sign-in check", counted(single, "page", "pages")),
        (0, _) => format!(
            "{} on a group of pages that",
            counted(groups, "sign-in check", "sign-in checks")
        ),
        _ => format!(
            "{} on a group of pages, and {pages}, that",
            counted(groups, "sign-in check", "sign-in checks")
        ),
    }
}

/// A page as it is named to the person, or the pages of a group. An address with a value that is new at every start says less than the path the code
/// writes.
fn shown(check: &SignInCheck) -> String {
    if check.group.is_some() {
        return if check.path.trim_matches('/').is_empty() {
            "Pages of the whole app".to_owned()
        } else {
            format!("Pages under {}", clean(&check.path))
        };
    }
    clean(if check.address.contains("{seed:") {
        &check.path
    } else {
        &check.address
    })
}

fn not_assessed(say: &mut dyn FnMut(&str), why: String) -> Result<i32> {
    say(&format!("Not assessed: {why}"));
    Ok(exit::NOT_ASSESSED)
}

/// The questions of every start, as somebody not signed in: the health page, each page found, and then, for each page about
/// one record, the same page twice at a record that is not there. Last of all the health page again, whose second answer is
/// the one kept, since an app that a page's error stopped cannot start its tests either (backlog 1075). The same ones every
/// time, so that nothing differs between two starts but the check taken out.
fn questions(health: &str, checks: &[SignInCheck]) -> Vec<ProbeRequest> {
    let mut pages: Vec<(&str, Option<&str>)> = vec![(health, None)];
    for (address, made_up) in checks.iter().flat_map(SignInCheck::pages) {
        if !pages.iter().any(|(had, _)| *had == address) && pages.len() <= MOST_ASKED {
            pages.push((address, made_up));
        }
    }
    let question = |id: String, path: &str| ProbeRequest {
        id,
        method: "GET".to_owned(),
        path: path.to_owned(),
        headers: Vec::new(),
        body: None,
    };
    let mut out: Vec<ProbeRequest> = pages
        .iter()
        .enumerate()
        .map(|(n, (address, made_up))| {
            let whole = if made_up.is_some() { WHOLE_ID } else { "" };
            question(format!("{whole}weaken:{n}"), address)
        })
        .collect();
    for time in 1..=2 {
        out.extend(pages.iter().enumerate().filter_map(|(n, (_, made_up))| {
            Some(question(
                made_up_id(&format!("{WHOLE_ID}weaken:{n}"), time),
                (*made_up)?,
            ))
        }));
    }
    out.push(question("weaken:still-there".to_owned(), health));
    out
}

/// The id of the question at a made-up record that stands beside the question `id`, the first time or the second.
fn made_up_id(id: &str, time: usize) -> String {
    format!("{id}{MADE_UP}{time}")
}

const MADE_UP: &str = ":made-up:";

/// Those of `asked` whose page read the same at a record that is not there.
fn no_record_shown(outcome: &RunOutcome, asked: &[ProbeRequest]) -> BTreeSet<String> {
    let answer = |id: &str| outcome.probe_responses.iter().find(|a| a.id == id);
    let sent = |path: &str| records::filled(path, &outcome.setup_values).unwrap_or_default();
    asked
        .iter()
        .filter(|question| !question.id.contains(MADE_UP))
        .filter_map(|question| {
            let ids = [1, 2].map(|time| made_up_id(&question.id, time));
            let made_up = asked.iter().find(|other| other.id == ids[0])?;
            made_up::shows_no_record(
                answer(&question.id),
                [answer(&ids[0]), answer(&ids[1])],
                (&sent(&question.path), &sent(&made_up.path)),
            )
            .then(|| question.path.clone())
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

/// What the pages about one record need, in a sentence to hand on, and the lines of `records` that no page begins like.
fn records_said(found: &Found) -> String {
    let mut said = String::new();
    if !found.records_unused.is_empty() {
        let lines: Vec<String> = found.records_unused.iter().map(|l| clean(l)).collect();
        said.push_str(&format!(
            "\n\nNo page with a sign-in check begins like {} in `records`.",
            lines.join(", ")
        ));
    }
    if !found.kinds_unnamed.is_empty() {
        let kinds: Vec<String> = found
            .kinds_unnamed
            .iter()
            .take(MOST_KINDS)
            .map(|k| clean(k))
            .collect();
        let more = found.kinds_unnamed.len() - kinds.len();
        said.push_str(&format!(
            "\n\nTo try pages with a part to fill in, sv needs the address of a real record of each kind. Ask your AI \
             coding tool: \"In stackvet.toml, add to `records` under `[stack.run]` the address of one real record for \
             each of these: {}{}. It must be there every time the app starts fresh. If nothing makes it, write a `seed` \
             command that does, and have it print any number or code that is new each time as a NAME=value line, \
             written {{seed:NAME}} in the address.\"",
            kinds.join(", "),
            if more > 0 {
                format!(", and {more} more")
            } else {
                String::new()
            }
        ));
    }
    said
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
        (
            of(Why::NoPageToAsk),
            "is a check on a group of pages, none of which sv can ask for",
            "are checks on a group of pages, none of which sv can ask for",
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
            counted(found.unread.len(), "file of code", "files of code"),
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
            "your test command passed, and the report it wrote names no test that passed. Either no test ran, or every \
             one was skipped, so there is nothing that could notice. See that the command finds your tests."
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

#[cfg(test)]
#[path = "weaken_records_tests.rs"]
mod records_tests;

#[cfg(test)]
#[path = "weaken_no_test_ran_tests.rs"]
mod no_test_ran_tests;

#[cfg(test)]
#[path = "weaken_express_tests.rs"]
mod express_tests;

#[cfg(test)]
#[path = "weaken_second_person_tests.rs"]
mod second_person_tests;
