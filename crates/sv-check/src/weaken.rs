//! Whether an app's own tests noticed that a page's sign-in check was gone (backlog 1056; ADR-190).
//!
//! `sv weaken` starts a copy of the app twice as it is, and then once for each check with that check taken out
//! (`route_guards::removable`). Each time it asks for the pages as a stranger and runs the app's own tests. This decides
//! what that shows, and touches nothing.
//!
//! **It credits nothing and is no finding.** It says what one removal did, in one run.
//!
//! # What a result rests on
//!
//! - **The tests passed twice on the unchanged copy, the same ones both times.** Without that nothing is said at all.
//! - **At least one test ran.** A report that names none that passed ends it. With no report nobody knows, so a result says
//!   that beside it, and never that the tests passed (backlog 1097).
//! - **The stranger was refused before, and was not refused after:** the page opened, or it crashed. Refused all the same,
//!   and something else may guard it too, or the page sends everybody on: the tests cannot be blamed for noticing nothing.
//! - **Everything else answered as before:** the health page, and every other page asked for. A removal that broke the app
//!   would turn the tests red too, and that is not noticing. For a check on a group of pages, those pages may change, and
//!   only from refused to something else (backlog 1075).
//! - **The app was still there at the end.** One an error stopped cannot start its tests, which looks like a failed one.
//! - **A test noticed** only when one that passed both times failed, by name when the report gives names, and never when
//!   every test failed or fewer ran.

use crate::junit::TestCase;
pub mod made_up;

use crate::unasked_routes::Answer;
use std::collections::{BTreeMap, BTreeSet};

/// What a stranger's request for a page came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// Turned away: 401, 403, sent somewhere else, or asked for a password.
    Refused,
    /// Shown a page.
    Opened,
    /// The app failed on it (a status of 500 or more).
    Crashed,
    /// Some other answer, by its status.
    Other(u16),
    /// No answer.
    Silent,
}

impl Page {
    pub fn of(response: Option<&crate::probes::ProbeResponse>) -> Page {
        let answer: Answer = response
            .map(crate::unasked_routes::read)
            .unwrap_or_default();
        match answer.status {
            None => Page::Silent,
            Some(_) if answer.opened() => Page::Opened,
            Some(200..=399 | 401 | 403) => Page::Refused,
            Some(500..) => Page::Crashed,
            Some(other) => Page::Other(other),
        }
    }
}

/// How one run of the app's tests went.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tests {
    pub exit_code: i32,
    /// Each test's name and how it went, when the app's tests write a report that could be read.
    pub cases: Option<BTreeMap<String, Case>>,
    /// Why there are no names, in words, when the tests were to write a report.
    pub no_names: Option<String>,
    /// The last lines they printed, which say why when they did not start at all.
    pub last_lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    Passed,
    Failed,
    Skipped,
}

impl Tests {
    /// One name may be given to several cases, as a test run over a list of values is: it passed when all of them did.
    pub fn new(exit_code: i32, cases: Option<&[TestCase]>) -> Tests {
        let cases = cases.map(|cases| {
            let mut out: BTreeMap<String, Case> = BTreeMap::new();
            for case in cases {
                let name = if case.classname.is_empty() {
                    case.name.clone()
                } else {
                    format!("{} {}", case.classname, case.name)
                };
                let went = match (case.passed, case.skipped) {
                    (true, _) => Case::Passed,
                    (false, true) => Case::Skipped,
                    (false, false) => Case::Failed,
                };
                out.entry(name)
                    .and_modify(|so_far| {
                        *so_far = match (*so_far, went) {
                            (Case::Failed, _) | (_, Case::Failed) => Case::Failed,
                            (Case::Passed, Case::Passed) => Case::Passed,
                            _ => Case::Skipped,
                        }
                    })
                    .or_insert(went);
            }
            out
        });
        Tests {
            exit_code,
            cases,
            no_names: None,
            last_lines: Vec::new(),
        }
    }

    /// With the last three lines of `output` that have something on them.
    pub fn that_printed(mut self, output: &str) -> Tests {
        let mut lines: Vec<String> = output
            .lines()
            .rev()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .take(3)
            .map(str::to_owned)
            .collect();
        lines.reverse();
        self.last_lines = lines;
        self
    }

    fn passed(&self) -> BTreeSet<&str> {
        self.cases
            .iter()
            .flatten()
            .filter(|(_, went)| **went == Case::Passed)
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

/// One start of the copy: what each address asked for came to, the health page among them, and the tests.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seen {
    pub pages: BTreeMap<String, Page>,
    /// The addresses of pages about one record that read the same for one that is not there (`made_up`).
    pub no_record_shown: BTreeSet<String>,
    pub tests: Tests,
}

/// The two starts of the unchanged copy, once they agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Before {
    seen: Seen,
    /// The addresses answered two ways, which say nothing.
    unsteady: BTreeSet<String>,
}

/// Why the unchanged copy gives nothing to compare with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoBefore {
    /// The tests did not pass, with the names of up to three that failed when they are known, and the last lines printed.
    Failing {
        names: Vec<String>,
        last_lines: Vec<String>,
    },
    /// The report could be read one time and not the other, or the tests that passed were not the same ones.
    Differed,
    /// The report names no test that passed.
    NonePassed,
}

impl Before {
    pub fn of(first: Seen, second: Seen) -> Result<Before, NoBefore> {
        for seen in [&first, &second] {
            let failed: Vec<String> = seen
                .tests
                .cases
                .iter()
                .flatten()
                .filter(|(_, went)| **went == Case::Failed)
                .map(|(name, _)| name.clone())
                .take(3)
                .collect();
            if seen.tests.exit_code != 0 || !failed.is_empty() {
                return Err(NoBefore::Failing {
                    names: failed,
                    last_lines: seen.tests.last_lines.clone(),
                });
            }
        }
        if first.tests.cases != second.tests.cases {
            return Err(NoBefore::Differed);
        }
        if first.tests.cases.is_some() && first.tests.passed().is_empty() {
            return Err(NoBefore::NonePassed);
        }
        let unsteady = first
            .pages
            .iter()
            .filter(|(address, page)| second.pages.get(*address) != Some(page))
            .map(|(address, _)| address.clone())
            .collect();
        Ok(Before {
            seen: first,
            unsteady,
        })
    }

    /// Whether a page about one record read the same, as it is, for one that is not there.
    pub fn showed_no_record(&self, address: &str) -> bool {
        self.seen.no_record_shown.contains(address)
    }

    /// How a stranger's request for `address` was answered both times, `None` when the two differed or it was not asked.
    pub fn page(&self, address: &str) -> Option<&Page> {
        (!self.unsteady.contains(address))
            .then(|| self.seen.pages.get(address))
            .flatten()
    }

    /// Why it is not known how many tests ran, when that was said.
    pub fn no_names(&self) -> Option<&str> {
        self.seen.tests.no_names.as_deref()
    }

    /// How many tests passed, when the app's tests say.
    pub fn passed(&self) -> Option<usize> {
        self.seen
            .tests
            .cases
            .is_some()
            .then(|| self.seen.tests.passed().len())
    }

    /// What the copy without the check on `address` shows.
    pub fn compare(&self, address: &str, after: &Seen) -> Verdict {
        if self.page(address) != Some(&Page::Refused) {
            return Verdict::CouldNotTell(Unclear::NotRefusedBefore);
        }
        let to_a_stranger = match after.pages.get(address) {
            Some(Page::Opened) if after.no_record_shown.contains(address) => {
                return Verdict::CouldNotTell(Unclear::NoRecordShown);
            }
            Some(Page::Opened) => WithoutIt::Opened,
            Some(Page::Crashed) => WithoutIt::Crashed,
            Some(Page::Refused) => return Verdict::CouldNotTell(Unclear::StillRefused),
            Some(Page::Other(404 | 410)) => return Verdict::CouldNotTell(Unclear::NoSuchPage),
            Some(Page::Silent)
                if self.others_changed(after, &|other| other == address)
                    == Some(Unclear::Stopped) =>
            {
                return Verdict::CouldNotTell(Unclear::Stopped);
            }
            _ => return Verdict::CouldNotTell(Unclear::AnsweredOtherwise),
        };
        if let Some(why) = self.others_changed(after, &|other| other == address) {
            return Verdict::CouldNotTell(why);
        }
        self.tests(to_a_stranger, &after.tests)
    }

    /// What the copy without the check on a group of pages shows. `pages` is each one's address, and how it is named to
    /// the person.
    pub fn compare_group(&self, pages: &[(String, String)], after: &Seen) -> Verdict {
        let mut group = OfAGroup::default();
        for (address, named) in pages {
            if self.page(address) != Some(&Page::Refused) {
                continue;
            }
            group.asked += 1;
            match after.pages.get(address) {
                Some(Page::Opened) if !after.no_record_shown.contains(address) => {
                    group.opened.push(named.clone());
                }
                Some(Page::Crashed) => group.crashed.push(named.clone()),
                Some(Page::Refused) => group.refused += 1,
                _ => {}
            }
        }
        if group.asked == 0 {
            return Verdict::CouldNotTell(Unclear::NotRefusedBefore);
        }
        // One that did not refuse a stranger before had nothing to lose, so a change in it is the app's breaking.
        let may_change = |other: &str| {
            self.page(other) == Some(&Page::Refused)
                && !matches!(after.pages.get(other), None | Some(Page::Silent))
                && pages.iter().any(|(address, _)| address == other)
        };
        if let Some(why) = self.others_changed(after, &may_change) {
            return Verdict::CouldNotTell(why);
        }
        if group.opened.is_empty() && group.crashed.is_empty() {
            return Verdict::CouldNotTell(Unclear::NoneOfTheGroup(group.asked));
        }
        self.tests(WithoutIt::Group(group), &after.tests)
    }

    /// Whether a page other than those that may change was answered in another way, or not at all.
    fn others_changed(&self, after: &Seen, may_change: &dyn Fn(&str) -> bool) -> Option<Unclear> {
        let changed: Vec<Option<&Page>> = self
            .seen
            .pages
            .keys()
            .filter(|other| !may_change(other))
            .filter_map(|other| Some((self.page(other)?, after.pages.get(other))))
            .filter(|(before, now)| *now != Some(*before))
            .map(|(_, now)| now)
            .collect();
        if changed.contains(&Some(&Page::Silent)) {
            return Some(Unclear::Stopped);
        }
        (!changed.is_empty()).then_some(Unclear::OthersChanged(changed.len()))
    }

    fn tests(&self, to_a_stranger: WithoutIt, after: &Tests) -> Verdict {
        let (Some(_), Some(cases)) = (&self.seen.tests.cases, &after.cases) else {
            // Without names on both sides, the exit status is all there is. A report that was there before and is not now
            // says the tests did not get to their end.
            if self.seen.tests.cases.is_some() {
                return Verdict::CouldNotTell(Unclear::FewerTests);
            }
            return if after.exit_code == 0 {
                Verdict::NoTestNoticed(to_a_stranger)
            } else {
                Verdict::Noticed(to_a_stranger, Vec::new())
            };
        };
        let passed = self.seen.tests.passed();
        let ran = |name: &&str| cases.get(*name).is_some_and(|went| *went != Case::Skipped);
        if !passed.iter().all(ran) {
            return Verdict::CouldNotTell(Unclear::FewerTests);
        }
        let failed: Vec<String> = passed
            .iter()
            .filter(|name| cases.get(**name) == Some(&Case::Failed))
            .map(|name| (*name).to_owned())
            .collect();
        if failed.len() > 1 && failed.len() == passed.len() {
            return Verdict::CouldNotTell(Unclear::EveryTestFailed(failed.len()));
        }
        match (failed.is_empty(), after.exit_code == 0) {
            (true, true) => Verdict::NoTestNoticed(to_a_stranger),
            (false, false) => Verdict::Noticed(to_a_stranger, failed),
            // The report and the exit status say two things.
            _ => Verdict::CouldNotTell(Unclear::ReportDisagrees),
        }
    }
}

/// What a stranger got with the check gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WithoutIt {
    Opened,
    Crashed,
    /// The check was on a group of pages.
    Group(OfAGroup),
}

/// What became of the pages of a group that had turned a stranger away.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OfAGroup {
    pub asked: usize,
    pub opened: Vec<String>,
    pub crashed: Vec<String>,
    /// Still turned away, so something else guards them.
    pub refused: usize,
}

impl OfAGroup {
    fn said(&self, cleaned: &dyn Fn(&str) -> String) -> String {
        let count = |n: usize| {
            if n == 1 {
                "1 page".to_owned()
            } else {
                format!("{n} pages")
            }
        };
        let some = |pages: &[String]| {
            let named: Vec<String> = pages.iter().take(3).map(|p| cleaned(p)).collect();
            let more = pages.len() - named.len();
            let more = if more > 0 {
                format!(", and {more} more")
            } else {
                String::new()
            };
            format!("({}{more})", named.join(", "))
        };
        let mut said = format!(
            "This one check stands in front of a group of pages, and sv asked for {} of them. With it gone, ",
            self.asked
        );
        let mut parts = Vec::new();
        if !self.opened.is_empty() {
            parts.push(format!(
                "anybody could open {} {}",
                count(self.opened.len()),
                some(&self.opened)
            ));
        }
        if !self.crashed.is_empty() {
            parts.push(format!(
                "{} crashed instead of asking for a sign-in {}",
                count(self.crashed.len()),
                some(&self.crashed)
            ));
        }
        if self.refused > 0 {
            parts.push(format!(
                "{} still turned a stranger away, so something else guards {} too",
                count(self.refused),
                if self.refused == 1 { "it" } else { "them" }
            ));
        }
        said.push_str(&parts.join("; "));
        said
    }
}

/// What taking one check out showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Tests that passed before failed: their names, or none when the app's tests give no names.
    Noticed(WithoutIt, Vec<String>),
    NoTestNoticed(WithoutIt),
    CouldNotTell(Unclear),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unclear {
    /// The check could not be taken out of the copy as it is now.
    NotTakenOut,
    /// The app did not run without it, with the reason in words.
    DidNotRun(String),
    NotRefusedBefore,
    StillRefused,
    AnsweredOtherwise,
    /// The app said there is no such page, which a missing record and a second guard that hides one both look like.
    NoSuchPage,
    /// It opened, and read the same for a record that is not there.
    NoRecordShown,
    /// None of the pages of a group that were asked for opened or crashed; how many there were.
    NoneOfTheGroup(usize),
    /// The app no longer answered.
    Stopped,
    /// So many other pages answered differently too.
    OthersChanged(usize),
    FewerTests,
    EveryTestFailed(usize),
    ReportDisagrees,
}

impl Verdict {
    /// The result for a person, after the page's address: the short answer, and the rest. `tests` is how many passed on
    /// the unchanged copy, when that is known, and `cleaned` makes a name the app wrote fit to print.
    pub fn said(
        &self,
        address: &str,
        tests: Option<usize>,
        cleaned: &dyn Fn(&str) -> String,
    ) -> (&'static str, String) {
        let gone = |how: &WithoutIt| match how {
            WithoutIt::Opened => {
                "With the sign-in check gone, anybody could open this page".to_owned()
            }
            WithoutIt::Crashed => {
                "With the sign-in check gone, this page crashed instead of asking for a sign-in"
                    .to_owned()
            }
            WithoutIt::Group(group) => group.said(cleaned),
        };
        match self {
            Verdict::Noticed(how, names) => {
                let who = match &names[..] {
                    [] => {
                        "your tests failed. They give no list of names, so which one is not known"
                            .to_owned()
                    }
                    [one] => format!("your test \"{}\" failed", cleaned(one)),
                    [first, rest @ ..] => format!(
                        "{} of your tests failed, \"{}\" among them",
                        rest.len() + 1,
                        cleaned(first)
                    ),
                };
                ("a test failed", format!("{}, and {who}.", gone(how)))
            }
            Verdict::NoTestNoticed(how) => {
                // Whether the command ran a test at all is not known without a list of them.
                let (all, if_so) = match tests {
                    Some(1) => ("your one test still passed".to_owned(), " A"),
                    Some(n) => (format!("all {n} of your tests still passed"), " A"),
                    None => (
                        "your test command still passed. sv cannot tell whether it ran any test"
                            .to_owned(),
                        " If it did, a",
                    ),
                };
                let leaked = match how {
                    WithoutIt::Group(group) if !group.opened.is_empty() => "",
                    WithoutIt::Opened => "",
                    WithoutIt::Crashed | WithoutIt::Group(_) if tests.is_none() => {
                        " Nothing was shown to a stranger."
                    }
                    WithoutIt::Crashed | WithoutIt::Group(_) => {
                        " Nothing was shown to a stranger, but no test protects this check."
                    }
                };
                // One page is enough: the check is the same for all of them.
                let address = match how {
                    WithoutIt::Group(group) => group
                        .opened
                        .first()
                        .or(group.crashed.first())
                        .map_or_else(|| address.to_owned(), |page| cleaned(page)),
                    _ => address.to_owned(),
                };
                (
                    "no test noticed",
                    format!(
                        "{}, and {all}.{leaked}{if_so} later change could remove the check without anybody knowing. Ask your AI \
                         coding tool: \"Write a test that opens {address} without signing in, and passes only when the \
                         visitor is refused or sent to sign in.\"",
                        gone(how)
                    ),
                )
            }
            Verdict::CouldNotTell(why) => ("could not tell", why.said()),
        }
    }
}

impl Unclear {
    fn said(&self) -> String {
        match self {
            Unclear::NotTakenOut => {
                "The check could not be taken out of the copy as a piece of its own.".to_owned()
            }
            Unclear::DidNotRun(why) => {
                format!("Without the sign-in check the app could not be tried: {why}")
            }
            Unclear::NotRefusedBefore => {
                "A stranger was not turned away from this page to begin with.".to_owned()
            }
            Unclear::StillRefused => "With the sign-in check gone, a stranger was still refused, or sent to another \
                                      page. Something else may guard this one too, or it may send everybody on, as a \
                                      page for signing out does."
                .to_owned(),
            Unclear::NoSuchPage => "With the sign-in check gone, the app said there is no such page. If the page is about \
                                    one record, that one may not be there, or something else may be hiding it."
                .to_owned(),
            Unclear::NoRecordShown => "With the sign-in check gone, this page opened, and it read the same for a record \
                                       that sv made up. So it showed nothing of the record it was asked for: that one \
                                       may not be there, or something else may be guarding it."
                .to_owned(),
            Unclear::NoneOfTheGroup(n) => format!(
                "With this check gone, {} it stands in front of neither opened nor crashed. Something else may guard {} \
                 too.",
                if *n == 1 {
                    "the one page sv asked for that".to_owned()
                } else {
                    format!("the {n} pages sv asked for that")
                },
                if *n == 1 { "it" } else { "them" }
            ),
            Unclear::Stopped => "With the sign-in check gone, the app stopped answering altogether, so your tests could \
                                 say nothing about the check. An error the app does not catch can do that."
                .to_owned(),
            Unclear::AnsweredOtherwise => {
                "With the sign-in check gone, the page neither opened nor refused, so what the tests did says nothing \
                 about the check."
                    .to_owned()
            }
            Unclear::OthersChanged(n) => format!(
                "Taking the check out changed {n} other {} too, so what the tests did may not be about this one.",
                if *n == 1 { "page" } else { "pages" }
            ),
            Unclear::FewerTests => {
                "Without the sign-in check, not all of your tests ran to the end, so they cannot be compared.".to_owned()
            }
            Unclear::EveryTestFailed(n) => format!(
                "All {n} of your tests failed, which looks like the app breaking and not like a test noticing."
            ),
            Unclear::ReportDisagrees => {
                "Your tests' report and their exit status say two different things.".to_owned()
            }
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
#[path = "weaken_groups_tests.rs"]
mod groups_tests;
