//! The reports: what `sv` found, what it did not look at, and what nobody has answered.
//!
//! Everything else in this workspace prints to a terminal, where a line scrolls past and is gone.
//! A report is kept, sent to somebody, and read by a person who was not there when it ran — which is
//! exactly why it is the most dangerous thing here to get wrong. A terminal line saying "not
//! assessed" that nobody reads costs nothing; the same omission in a document that somebody files as
//! evidence of a security review is how an app ships believing it was checked.
//!
//! Three rules, and every one of them has a test that fails when it is broken:
//!
//! 1. **There is no `pass`.** An applicable requirement is either *needs attention* — a check found
//!    something and cited it — or *checked*, meaning at least one automated check looked at it and was
//!    satisfied, or *not verified*, meaning nothing has produced evidence either way. `Checked` is
//!    deliberately not called a pass: one config check being happy is not an ASVS requirement met,
//!    and the report says so in the words around the number.
//! 2. **Not-verified is counted and printed, not implied.** The reports lead with how much was *not*
//!    examined, because a report that leads with findings reads as thorough in proportion to how
//!    little it looked.
//! 3. **A requirement nobody could even decide the applicability of is its own bucket.** Not
//!    applicable, not failing, not verified: *not assessed*, with the question that would settle it.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::dbg_macro,
        // A library prints nothing: what it has to say goes back to the program, which says it (backlog 1101).
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::todo,
        clippy::unimplemented
    )
)]
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

pub mod bluf;
mod build_loop;
pub use build_loop::*;
pub mod chapters;
pub mod checklist;
pub mod dashboard;
pub mod declared;
// A report on somebody else's project, fetched from its address (backlog 0670, ADR-154).
pub mod fetched;
pub mod folder;
pub mod groups;
pub mod hook;
pub mod html;
pub mod interview;
pub mod json;
pub mod lapses;
pub mod live;
pub mod markdown;
pub mod oscal;
pub mod pages;
pub mod pdf;
pub mod sarif;
pub mod seen;
pub mod threats;
pub mod tool_behavior;
pub mod unasked_routes;
pub mod weaknesses;
mod written;

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use sv_check::Finding;
use sv_frameworks::applicability::Buckets;
use sv_frameworks::{Condition, Frameworks, Source};
// In the crate below this one, where the code that writes out the prompts and the coding rules can use them too
// (backlog 0924); by these names here, as they always were.
use sv_frameworks::said;
use sv_frameworks::shown::hides_or_reorders;
pub use sv_frameworks::shown::one_line;
use sv_frameworks::told::{Part, Said};
pub use sv_frameworks::{fence, told};
use sv_manifest::{ClaimState, ResolvedClaim};

/// What is known about one applicable requirement.
#[must_use = "what is known about a requirement is worked out to be reported"]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// A check found something and named this requirement.
    NeedsAttention,
    /// A check that names this requirement ran and was satisfied. One automated check, not a pass.
    Checked,
    /// Checks that name this requirement ran and were satisfied, and each tried only part of what it
    /// asks (ADR-053): V8.2.2 with another user refused reading a record, and changing or deleting
    /// it not tried. Below *checked*, above the app's own tests, and never a pass.
    CheckedInPart,
    /// The app's own tests name this requirement, in code, and passed (ADR-050).
    ///
    /// Its own tier, below *checked* and above *documented*: a test ran, and the app did what it
    /// asked, which is more than an answer; but the AI coding tool wrote both the test and the command
    /// that runs it, and nothing here reads whether the test asks what the requirement asks. So never
    /// *checked*, no threat settled, and still on the list before going live.
    AppTested,
    /// The owner answered a design question about this requirement in stackvet.toml.
    ///
    /// The weakest tier there is, below *documented*, because the owner asserting a property is not
    /// the property: writing a document is what a documentation requirement asks for, and writing
    /// "yes, authorization is on the server" is not authorization being on the server. It stays on
    /// the list of tests to write for exactly that reason.
    Attested,
    /// The AI coding tool that wrote the app answered a design question about this requirement, or
    /// somebody did without saying who.
    ///
    /// Below *attested*, at the owner's decision (26 September 2026): the tool knows the code, and its
    /// `yes` is still the author grading its own work. Everything that keeps *attested* honest holds
    /// here too: it stays a test to write and settles no threat.
    Stated,
    /// The owner made a check by hand and recorded what they saw (`[checked-by-hand]`).
    ///
    /// Just above *attested*, at the owner's decision (26 September 2026): they watched the app
    /// behave rather than describing how it is built. Still their word, which nothing here repeats,
    /// so never *checked*, still a test to write where a test could show it, and no threat settled.
    ByHand,
    /// The owner answered this requirement's question in the security notes.
    ///
    /// Its own tier, below *checked* and above *not verified*, because it is a different kind of
    /// thing: a person's written decision, not a machine's reading of the code. Nothing here reads
    /// whether the answer is right, or whether the app does what it says — several of these
    /// requirements have a twin that asks exactly that, and the twins stay not verified.
    Documented,
    /// Nothing has produced evidence about this either way. The honest default, and the common one.
    NotVerified,
}

impl Status {
    /// Every status, strongest evidence first: a problem found, a check, the app's own tests, the
    /// owner's notes, the owner's check by hand, the owner's answer, the AI coding tool's answer,
    /// nothing. The order
    /// the count tables are read in; `Ord` is the order the requirement lists show them in.
    pub const ALL: [Status; 9] = [
        Status::NeedsAttention,
        Status::Checked,
        Status::CheckedInPart,
        Status::AppTested,
        Status::Documented,
        Status::ByHand,
        Status::Attested,
        Status::Stated,
        Status::NotVerified,
    ];

    /// The status as a person reads it: its label, or, when only the AI coding tool's word stands
    /// behind it and a person confirmed it through `sv review` (`confirmed_only_by`), the label that
    /// says so. Never the owner's own words for the tool's.
    pub fn shown(self, confirmed_only: bool) -> &'static str {
        match (self, confirmed_only) {
            (Status::Attested, true) => "stated by the AI coding tool, confirmed through sv review",
            (Status::ByHand, true) => "checked by the AI coding tool, confirmed through sv review",
            (Status::Documented, true) => {
                "written by the AI coding tool, confirmed through sv review"
            }
            (status, _) => status.label(),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Status::NeedsAttention => "needs attention",
            Status::Checked => "checked",
            Status::CheckedInPart => "checked in part",
            Status::AppTested => "tested by the app's own tests",
            Status::Documented => "documented by the owner",
            Status::Attested => "attested by the owner",
            Status::Stated => "stated by the AI coding tool",
            Status::ByHand => "checked by hand by the owner",
            Status::NotVerified => "not verified",
        }
    }

    /// The row for this status in the table of what applies (compliance.md and report.html).
    ///
    /// Each one that rests on a person's word says whose, and that it is not a check, so a row
    /// read on its own cannot be taken for the one above it.
    pub fn applies_row(self) -> &'static str {
        match self {
            Status::NeedsAttention => "Applies, needs attention",
            Status::Checked => "Applies, checked by an automated check",
            Status::CheckedInPart => {
                "Applies, checked in part: an automated check tried some of what it asks"
            }
            Status::AppTested => {
                "Applies, the app's own tests ran without failing: written by your AI coding tool, not a check of sv's"
            }
            Status::Documented => {
                "Applies, answered in the security notes: by you, or written by your AI coding tool and confirmed by a person"
            }
            Status::ByHand => "Applies, rests on your word: you checked it by hand",
            Status::Attested => {
                "Applies, rests on your word: you answered yes about how it is built"
            }
            Status::Stated => "Applies, rests on your AI coding tool's word: it answered yes",
            Status::NotVerified => "Applies, not verified by anything",
        }
    }
}

/// Whether the only thing behind an *attested*, *checked by hand*, or *documented* status is somebody
/// confirming what the AI coding tool said, read from the ids of the checks that credited it. The one
/// rule for whose word a status rests on: the report's pages read it through
/// `RequirementLine::confirmed_only`, and `sv explain` reads it from `report.json` with the same ids,
/// so the two cannot tell a person different things (backlog 0226, part 1, item 2, where `sv explain`
/// told the owner "answered by you" for the tool's answer they had only confirmed).
pub fn confirmed_only_by(
    status: Status,
    attested_by: &[String],
    by_hand: &[String],
    documented_by: &[String],
) -> bool {
    match status {
        Status::Attested => !attested_by.iter().any(|c| c == "design.attested"),
        Status::ByHand => by_hand
            .iter()
            .all(|c| c == sv_check::confirm::HAND_CONFIRMED),
        Status::Documented => documented_by
            .iter()
            .all(|c| c == sv_check::notes::CONFIRMED),
        _ => false,
    }
}

impl RequirementLine {
    /// True when the only thing behind an *attested* or *checked by hand* status is somebody
    /// confirming what the AI coding tool said, rather than the owner's own record.
    ///
    /// Same rank, at the owner's decision (27 September 2026), and never shown as the owner's own:
    /// the label says the tool said it first and a person confirmed it.
    pub fn confirmed_only(&self) -> bool {
        let ids = |by: &[CheckedBy]| by.iter().map(|c| c.check_id.clone()).collect::<Vec<_>>();
        confirmed_only_by(
            self.status,
            &ids(&self.attested_by),
            &ids(&self.by_hand),
            &ids(&self.documented_by),
        )
    }

    /// The status as a person reads it: the tier's label, or the confirmed version of it.
    pub fn shown_label(&self) -> &'static str {
        self.status.shown(self.confirmed_only())
    }

    /// The words shown after the status when an information-only finding names this requirement,
    /// so it is seen beside the credit rather than lost. Empty when none does.
    pub fn information_note(&self) -> String {
        if self.information.is_empty() {
            return String::new();
        }
        format!(
            "; also noted, for information, and not counted against it: {}",
            self.information.join(", ")
        )
    }

    /// Whose word the status rests on, for `report.json`, or `None` for a status that rests on a
    /// check, a test, a finding, or nothing.
    pub fn rests_on_whom(&self) -> Option<&'static str> {
        let confirmed = "somebody confirming the AI coding tool's answer through sv review";
        match self.status {
            Status::Stated => Some("the AI coding tool"),
            Status::Attested | Status::ByHand | Status::Documented if self.confirmed_only() => {
                Some(confirmed)
            }
            Status::Attested | Status::ByHand | Status::Documented => Some("the owner"),
            _ => None,
        }
    }

    /// The words after the status that say why the credits behind it do or do not count (backlog
    /// 226, part 2, item 17): on a row that needs attention, the checks and tests that passed as
    /// well, which a finding outranks; on a row a set-aside false alarm kept from *checked*, which
    /// one. Empty when neither applies.
    pub fn counting_note(&self) -> String {
        let passed: Vec<&str> = self
            .checked_by
            .iter()
            .chain(&self.tested_by)
            .map(|c| c.check_id.as_str())
            .collect();
        if self.status == Status::NeedsAttention && !passed.is_empty() {
            return format!(
                "; these passed as well and do not count, since a finding outranks every credit: {}",
                passed.join(", ")
            );
        }
        if !self.withheld_by.is_empty() && !passed.is_empty() {
            return format!(
                "; {} passed and does not count: {} was set aside here as a false alarm, and a \
                 person's word that a rule was wrong does not show the protection is in place",
                passed.join(", "),
                self.withheld_by.join(", ")
            );
        }
        String::new()
    }

    /// Whose word the status rests on, for the line after the label.
    pub fn whose_word(&self) -> &'static str {
        match (self.status, self.confirmed_only()) {
            (Status::Attested | Status::ByHand | Status::Documented, true) => {
                "the word of whoever confirmed it through sv review"
            }
            (Status::Attested, false) => "your word",
            (Status::ByHand, false) => "your word, from a check you made by hand",
            _ => "your AI coding tool's word",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RequirementLine {
    pub id: String,
    pub description: String,
    pub chapter: String,
    /// The ASVS level, so the short version can say how much of the work is at level 1. Zero for a
    /// Secure by Design control or an AISVS appendix entry, which have no ASVS level.
    pub level: u8,
    pub status: Status,
    /// Rule ids of the findings that cite this requirement and make it need attention.
    pub findings: Vec<String>,
    /// The fingerprint of each finding in `findings`, in the same order, so a program can tell which findings these
    /// are and not only their rules (backlog 0754). An empty string for a finding that has none. Left out of
    /// `report.json` when `findings` is empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub finding_fingerprints: Vec<String>,
    /// Rule ids of the information-only findings that cite it (`Finding::withholds_credit` false):
    /// shown beside whatever the status is, never deciding it.
    pub information: Vec<String>,
    /// The checks that looked at this requirement and were satisfied, each with what it covered.
    pub checked_by: Vec<CheckedBy>,
    /// Checks that were satisfied about part of a requirement no check can settle.
    ///
    /// A design-review requirement asks several things, and a scanner can answer one of them at
    /// most: SBD-AC-05 asks for a secret manager, automatic key rotation *and* no secrets in the
    /// code, and a clean credential scan says something true about the third alone. Filed as
    /// "checked", it would claim the other two; dropped, it would hide the part that was examined.
    /// So it is shown here, and the requirement stays not verified until a person answers it.
    pub supported_by: Vec<CheckedBy>,
    /// The app's own tests that name this requirement and passed (ADR-050): a test of the AI coding
    /// tool's, not a check of `sv`'s, so never in `checked_by`.
    pub tested_by: Vec<CheckedBy>,
    /// Where in the security notes the owner answered this requirement's question.
    pub documented_by: Vec<CheckedBy>,
    /// The owner's answer to a design question about this requirement.
    pub attested_by: Vec<CheckedBy>,
    /// The owner's record of a check made by hand, with what they saw.
    pub by_hand: Vec<CheckedBy>,
    /// Rule ids of the false alarms set aside here that kept a check or a test from counting: why a
    /// requirement something passed for is not *checked* (backlog 226, part 2, item 17).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub withheld_by: Vec<String>,
    /// Whose word the status rests on, when it rests on somebody's word (`rests_on_whom`): the
    /// owner, the AI coding tool, or somebody confirming the tool's answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whose_word: Option<&'static str>,
}

/// One check that was satisfied about a requirement, and what it examined to say so.
///
/// The scope travels with the claim rather than being looked up elsewhere, because "checked" without
/// "over what" is the part of a report that gets skimmed and believed.
#[derive(Debug, Clone, Serialize)]
pub struct CheckedBy {
    pub check_id: String,
    pub scope: String,
    /// The check tried only part of what the requirement asks (ADR-053). A requirement whose every
    /// check is in part is *checked in part*, never *checked*.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_part: bool,
    /// Whose word a credit from a person's word rests on (`credit_from_whom`), for a program reading
    /// `report.json`: `attested_by` holds the owner's yes and the AI coding tool's alike (backlog
    /// 226, part 2, item 17). `None` for a check or a test.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whose: Option<&'static str>,
    /// What is known of that word, as fields: who, the day, the last day it counts, what they wrote, and its seal
    /// (ADR-156, Later, 28 December 2026). The OSCAL export reads it from here, never out of `scope`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word: Option<sv_check::verified::Word>,
}

/// Whose word one credit of a person's word rests on: the owner's own record, the AI coding tool's
/// answer, or somebody confirming the tool's answer through `sv review` (`confirmed_only_by`).
pub fn credit_from_whom(tier: sv_check::Tier, check_id: &str) -> &'static str {
    use sv_check::Tier;
    let confirmed = match tier {
        Tier::Attested => check_id != "design.attested",
        Tier::ByHand => check_id == sv_check::confirm::HAND_CONFIRMED,
        Tier::Documented => check_id == sv_check::notes::CONFIRMED,
        _ => false,
    };
    match tier {
        Tier::Stated => "the AI coding tool",
        _ if confirmed => "somebody confirming the AI coding tool's answer through sv review",
        _ => "the owner",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExcludedRequirement {
    pub id: String,
    pub description: String,
    /// The chapter it belongs to, so the compliance page can count what does not apply beside what
    /// does, chapter by chapter.
    pub chapter: String,
    pub reason: String,
    pub condition: String,
    /// `claim` when the exclusion rests on the manifest's word, `derived` when on the code.
    pub rests_on: &'static str,
}

impl ExcludedRequirement {
    /// Whose word the exclusion rests on, for a person (backlog 0403): the answer in `stackvet.toml`, which the AI
    /// coding tool writes, or what the code contains. `rests_on` keeps the short form for a program.
    pub fn rests_on_words(&self) -> &'static str {
        if self.rests_on == "claim" {
            "the answer in stackvet.toml, which your AI coding tool writes with you"
        } else {
            "what the app's code contains"
        }
    }
}

/// The requirements that do not apply only because stackvet.toml says no about the app, counted, with
/// the answers they rest on (backlog 0600). A tool can answer `false` to a dozen questions it did not check, and
/// "does not apply" then grows on its word alone; the count says so where the counts are. `None` when no
/// requirement rests on such an answer.
pub fn resting_on_a_no(excluded: &[ExcludedRequirement], claims: &[ClaimLine]) -> Option<String> {
    let answered_no = |name: &str| {
        claims
            .iter()
            .find(|c| c.name == name && c.claimed == Some(false))
    };
    // The answers' names, the owner's confirmed ones apart: a confirmed "no" is labeled theirs and weighs the same in
    // the count (backlog 0606).
    let mut unrecorded: Vec<String> = Vec::new();
    let mut confirmed: Vec<String> = Vec::new();
    let mut n = 0;
    for ex in excluded {
        if ex.rests_on != "claim" {
            continue;
        }
        let Some(claim) = answered_no(&ex.condition) else {
            continue;
        };
        n += 1;
        let name = format!("`{}`", ex.condition);
        let list = if claim.confirmed_by_owner() {
            &mut confirmed
        } else {
            &mut unrecorded
        };
        if !list.contains(&name) {
            list.push(name);
        }
    }
    if n == 0 {
        return None;
    }
    unrecorded.sort();
    confirmed.sort();
    let all: Vec<String> = confirmed.iter().chain(&unrecorded).cloned().collect();
    let mut whose = Vec::new();
    if !confirmed.is_empty() {
        whose.push(format!(
            "you confirmed {} through `sv review`",
            list_and(&confirmed)
        ));
    }
    if !unrecorded.is_empty() {
        whose.push(format!(
            "stackvet.toml does not record who gave {}, so {} read as your AI coding tool's word",
            list_and(&unrecorded),
            if unrecorded.len() == 1 {
                "it is"
            } else {
                "each is"
            },
        ));
    }
    Some(format!(
        "{n} requirement{} {} not apply only because stackvet.toml says no to {}. `sv` did not \
         check {}: {}, and finding nothing in the code does not show that an app lacks something. If one \
         is wrong, change it to `true` and run `sv` again.",
        if n == 1 { "" } else { "s" },
        if n == 1 { "does" } else { "do" },
        list_and(&all),
        if all.len() == 1 {
            "that answer"
        } else {
            "those answers"
        },
        whose.join("; "),
    ))
}

#[derive(Debug, Clone, Serialize)]
pub struct UndecidedRequirement {
    pub id: String,
    pub description: String,
    /// The chapter it belongs to, as for `ExcludedRequirement`.
    pub chapter: String,
    /// The questions that would settle it, in the words they are asked in.
    pub blocked_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClaimLine {
    pub name: String,
    pub claimed: Option<bool>,
    pub found_in_code: Option<bool>,
    pub state: String,
    /// One sentence a person can act on.
    pub note: String,
    /// Who gave the answer, as a design answer's `by` says it: `ai-tool` for an answer stackvet.toml gives, since a
    /// capability line records nobody and an answer is never the owner's on nobody's say-so; `owner` once the owner
    /// confirmed it through `sv review` (backlog 0606); `None` when it gives none (backlog 0600).
    pub by: Option<&'static str>,
}

/// `ClaimLine::by` for an answer the owner confirmed through `sv review` (backlog 0606).
pub const CONFIRMED_BY_OWNER: &str = "owner";

/// `ClaimLine::by` for an answer no line of stackvet.toml gave, which `sv` takes by default (backlog 0677, part 1).
pub const SV_DEFAULT: &str = "sv-default";

/// Marks each answer named in `defaulted` as `sv`'s default, by its condition's name, with a note saying so (backlog
/// 0677, part 1): it was never anybody's word, so it is not read as the AI coding tool's, or as the manifest's.
pub fn mark_defaulted(claims: &mut [ClaimLine], defaulted: &[String]) {
    for claim in claims.iter_mut() {
        if defaulted.contains(&claim.name) {
            claim.by = Some(SV_DEFAULT);
            claim.note = match claim.found_in_code {
                Some(true) => "Nobody has said, so sv takes the answer that keeps the requirements that turn on this \
                               switched on. The code shows it too.",
                _ => "Nobody has said, so sv takes the answer that keeps the requirements that turn on this \
                      switched on.",
            }
            .to_owned();
        }
    }
}

/// Marks each answer named in `confirmed` as the owner's, by its condition's name (backlog 0606). An answer nobody gave
/// stays nobody's: a confirmation is of an answer, never of a silence.
pub fn mark_confirmed(claims: &mut [ClaimLine], confirmed: &[String]) {
    for claim in claims.iter_mut() {
        if claim.by.is_some() && confirmed.contains(&claim.name) {
            claim.by = Some(CONFIRMED_BY_OWNER);
        }
    }
}

impl ClaimLine {
    /// Who gave the answer, for a person, in a report: of a fetched project, an answer in its own stackvet.toml is its
    /// author's, or whoever changed it since (backlog 0677, part 2).
    pub fn who_said_in(&self, report: &Report) -> &'static str {
        match (&report.fetched, self.by) {
            (Some(f), Some(by)) if by != SV_DEFAULT && by != CONFIRMED_BY_OWNER => {
                match f.answers {
                    crate::fetched::Answers::Changed => {
                        "whoever changed the project's stackvet.toml since it was fetched"
                    }
                    _ => "the project's author, in its own stackvet.toml",
                }
            }
            _ => self.who_said(),
        }
    }

    /// Who gave the answer, for a person.
    pub fn who_said(&self) -> &'static str {
        match self.by {
            Some(CONFIRMED_BY_OWNER) => "yours, confirmed through `sv review`",
            Some(SV_DEFAULT) => "nobody: sv's default",
            Some(_) => "not recorded, so read as your AI coding tool's",
            None => "nobody",
        }
    }

    /// Whether no line of stackvet.toml gave this answer, and `sv` took it by default.
    pub fn defaulted(&self) -> bool {
        self.by == Some(SV_DEFAULT)
    }

    /// Whether the owner confirmed this answer through `sv review`.
    pub fn confirmed_by_owner(&self) -> bool {
        self.by == Some(CONFIRMED_BY_OWNER)
    }
}

/// A check found something and named a requirement this app is not being assessed against.
///
/// Worth its own section rather than a silent drop. It means one of two things and both matter: the
/// requirement was excluded when it should not have been, or a check is citing a requirement that
/// has nothing to do with it. Dropping the line quietly hides a wrong exclusion behind a clean
/// count, which is the failure this whole report is arranged to prevent.
#[derive(Debug, Clone, Serialize)]
pub struct OutOfScopeFinding {
    pub rule_id: String,
    pub requirement_id: String,
    /// Which bucket the requirement actually landed in.
    pub landed_in: String,
}

/// A check that was satisfied about nothing the tables above can hold.
#[derive(Debug, Clone, Serialize)]
pub struct SatisfiedElsewhere {
    pub check_id: String,
    pub scope: String,
    /// Why it is here rather than against a requirement.
    pub why: String,
}

/// A Secure by Design control above this app's target level, and where its level came from.
///
/// Listed rather than only counted. The checklist has no levels; each control's is either an ASVS
/// counterpart's or `sv`'s own, and a reader deciding whether to look at one anyway needs to know
/// which.
#[derive(Debug, Clone, Serialize)]
pub struct ChecklistAboveLevel {
    pub id: String,
    pub description: String,
    pub basis: String,
}

/// Something `sv` did not examine, and why. Never folded into a clean result.
#[derive(Debug, Clone, Serialize)]
pub struct Gap {
    pub what: String,
    pub why: String,
    /// Which kind of gap this is, for a program reading `report.json` (backlog 226, part 2, item
    /// 20). Every gap says one: there is no default, so a gap added later does not build until it
    /// does.
    pub reason: GapReason,
    /// The requirement ids this gap names in its own words, and only those: a citation is a claim,
    /// so a gap that does not name its requirements carries none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<String>,
    /// For a gap left out (`GapReason::LeftOut`), which of the six it is, so a program need not read `what` to tell
    /// them apart (backlog 0751). `None` for every other reason, and then left out of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<GapKind>,
    /// Every path the gap is about, where it is about paths (backlog 0751): `why` names five at most. Empty for a gap
    /// about no path, and then left out of the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paths: Vec<String>,
}

/// Which of the six things a gap left out is (backlog 0751; ADR-099, Later, 10 December 2026). For three of them a
/// finding can go missing while `examined` still says the family ran: `LeftOutFolder` once confirmed,
/// `InstalledCode`, and `Link`. For the others nothing goes missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapKind {
    /// A folder `[[left-out]]` in stackvet.toml leaves out of the checks.
    LeftOutFolder,
    /// The folders named as not the app: still checked, and their findings count.
    NotTheApp,
    /// Symbolic links in the app, not followed.
    Link,
    /// Folders skipped as installed or built code.
    InstalledCode,
    /// An outside tool left out; its own entry in `examined` says so.
    ToolLeftOut,
    /// A credit withheld because the copy `sv` ran had a setting loosened.
    LoosenedSetting,
}

/// Why something was not examined, in one word a program can read (backlog 226, part 2, item 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapReason {
    /// An option was not given, or one was: `--run`, `--advisories`, `--no-tools`, or the like.
    NotAsked,
    /// A program it needs is not there: an outside tool, or the container backend.
    NotInstalled,
    /// A file was there and could not be read: it did not parse, is not text, or would not open.
    CouldNotRead,
    /// `sv` has nothing that reads this language or kind of file.
    NoReader,
    /// Something ran and did not finish: a failure, a time limit, or Ctrl-C.
    Stopped,
    /// Only a person can check it.
    PersonOnly,
    /// The owner's design answer says it is planned, not built.
    Planned,
    /// Some of it was read and some was not.
    Partial,
    /// Left out on purpose, by `sv`'s own rule or the owner's word: installed or built code, a
    /// link not followed, a folder named as not the app.
    LeftOut,
    /// Read, in a form that is out of date: a file under its old name, or one that changed while
    /// the run was reading it.
    Outdated,
    /// A check crashed while it ran (backlog 0234): the rest of the report is written, and the gap says where.
    /// Nothing that check would have said is in the report.
    Crashed,
}

/// Whether this report looked for one family of findings, for a program reading `report.json`
/// (DESIGN, "What was examined, for a program"). `gaps` says the same to a person, in sentences; a
/// program cannot tell from them whether a finding that stopped appearing was fixed or was simply
/// not looked for this time, and one that closes its own records when a finding disappears needs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Examined {
    /// The start of the `rule_id` of every finding this entry speaks for: `bandit.`, `ast.`, or one
    /// check's whole id. The longest entry that a finding's `rule_id` starts with decides for it;
    /// a finding no entry matches was not looked for.
    pub rules: String,
    pub state: ExaminedState,
    /// Why it did not run, or ran only in part, in the words the matching gap uses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The program that did the looking when it was not the one this entry is named for: Opengrep
    /// for `semgrep.`, when semgrep is not installed. In a sentence a person can read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stand_in: Option<String>,
    /// For an outside tool asked to look: which program it was, its version, its arguments, its
    /// exit code, and how long it took (backlog 226, part 2, item 14). `None` for `sv`'s own checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<sv_check::adapters::ToolRun>,
    /// For the advisory comparison: which database it was, how many records it held, and the newest
    /// of them (backlog 226, part 2, item 20). A comparison against a database months old reads the
    /// same as one against today's unless the report says which it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advisories: Option<AdvisoryDatabase>,
    /// The outside tool this entry is, by its name (`Semgrep`, `Bandit`), so the report can say what each one did
    /// (backlog 0379). `None` for `sv`'s own checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outside_tool: Option<String>,
}

/// The advisory database a report compared the app's packages with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AdvisoryDatabase {
    /// The folder, as it was given with `--advisories`.
    pub folder: String,
    /// The records `sv` read from it.
    pub records: usize,
    /// The day the newest of them was published, when any says.
    pub newest: Option<String>,
}

/// "The app's packages were compared with …", naming the advisory database, its size and its newest
/// record, for the top of a page, or `None` when no comparison was made.
pub fn advisories_line(report: &Report) -> Option<String> {
    let db = report.examined.iter().find_map(|e| e.advisories.as_ref())?;
    Some(format!(
        "The app's packages were compared with the advisory database in {}: {} record{}, {}.",
        db.folder,
        db.records,
        if db.records == 1 { "" } else { "s" },
        match &db.newest {
            Some(day) => format!(
                "the newest published {day}. A vulnerability published after that is not in it"
            ),
            None => "none of them saying when it was published".to_owned(),
        }
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExaminedState {
    /// It looked at everything it reads. A finding of this family that is not in the report was
    /// looked for and not found.
    Ran,
    /// It looked at some of the app and not the rest. A finding that is not in the report may be
    /// in the part it did not read.
    Partly,
    /// It did not look at all.
    NotRun,
    /// There was nothing of its kind in the app to look at, such as a tool for a language the app
    /// does not use.
    NothingToExamine,
}

impl Examined {
    pub fn ran(rules: impl Into<String>) -> Self {
        Self {
            rules: rules.into(),
            state: ExaminedState::Ran,
            why: None,
            stand_in: None,
            tool: None,
            advisories: None,
            outside_tool: None,
        }
    }

    pub fn not_run(rules: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            rules: rules.into(),
            state: ExaminedState::NotRun,
            why: Some(why.into()),
            stand_in: None,
            tool: None,
            advisories: None,
            outside_tool: None,
        }
    }

    pub fn partly(rules: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            rules: rules.into(),
            state: ExaminedState::Partly,
            why: Some(why.into()),
            stand_in: None,
            tool: None,
            advisories: None,
            outside_tool: None,
        }
    }

    /// The same entry, with the advisory database it compared against.
    pub fn with_advisories(mut self, database: AdvisoryDatabase) -> Self {
        self.advisories = Some(database);
        self
    }

    /// The same entry, with what the outside tool was and how its run went.
    pub fn with_tool(mut self, tool: Option<sv_check::adapters::ToolRun>) -> Self {
        self.tool = tool;
        self
    }

    /// The same entry, marked as the outside tool it is, by its name (backlog 0379).
    pub fn as_outside_tool(mut self, name: impl Into<String>) -> Self {
        self.outside_tool = Some(name.into());
        self
    }

    /// The same entry, saying which program did the looking in place of the one it is named for.
    pub fn stood_in_by(mut self, why: impl Into<String>) -> Self {
        self.stand_in = Some(why.into());
        self
    }

    pub fn nothing_to_examine(rules: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            rules: rules.into(),
            state: ExaminedState::NothingToExamine,
            why: Some(why.into()),
            stand_in: None,
            tool: None,
            advisories: None,
            outside_tool: None,
        }
    }

    /// The entry that decides for a finding with this `rule_id`: the longest whose `rules` it
    /// starts with. `None` means nothing looked for it.
    pub fn deciding<'a>(entries: &'a [Examined], rule_id: &str) -> Option<&'a Examined> {
        entries
            .iter()
            .filter(|e| rule_id.starts_with(&e.rules))
            .max_by_key(|e| e.rules.len())
    }
}

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Counts {
    pub applicable: usize,
    pub needs_attention: usize,
    pub checked: usize,
    /// Checked only in part: each check tried some of what the requirement asks (ADR-053). Never
    /// added to `checked`.
    pub checked_in_part: usize,
    /// Requirements whose only evidence is the app's own tests (ADR-050). Never folded into
    /// `checked`.
    pub app_tested: usize,
    /// Requirements the owner answered in the security notes. Never folded into `checked`.
    pub documented: usize,
    /// Requirements the owner answered a design question about. Never folded into either.
    pub attested: usize,
    /// Requirements the AI coding tool answered a design question about. Below `attested`.
    pub stated: usize,
    /// Requirements the owner checked by hand and recorded. Just above `attested`.
    pub by_hand: usize,
    pub not_verified: usize,
    pub not_applicable: usize,
    pub not_assessed: usize,
    pub out_of_level: usize,
    /// Appendix C requirements that apply and that nothing has reached, counted apart from
    /// `applicable` and `not_verified`: see `Report::ai_process`.
    pub ai_process: usize,
}

impl Counts {
    /// Every status a requirement that applies can have, with how many have it, strongest evidence
    /// first: a problem found, a check, the app's own tests, the owner's notes, the owner's check by
    /// hand, the owner's answer, the AI coding tool's answer, nothing.
    ///
    /// The numbers add up to `applicable`, and every table and sentence that counts what applies is
    /// made from this list, so none of them can leave a status out (deep review R5: the tables and
    /// the opening sentence counted three or four of the seven, and on an app with an owner's
    /// answers did not add up). `Status::ALL` is checked against the enum by an exhaustive match
    /// in its test, so a status added later cannot be left out here either.
    pub fn by_status(&self) -> [(Status, usize); 9] {
        Status::ALL.map(|s| (s, self.of(s)))
    }

    /// How many applicable requirements have this status.
    pub fn of(&self, status: Status) -> usize {
        match status {
            Status::NeedsAttention => self.needs_attention,
            Status::Checked => self.checked,
            Status::CheckedInPart => self.checked_in_part,
            Status::AppTested => self.app_tested,
            Status::Documented => self.documented,
            Status::ByHand => self.by_hand,
            Status::Attested => self.attested,
            Status::Stated => self.stated,
            Status::NotVerified => self.not_verified,
        }
    }

    /// How many a check looked at: a problem found, or a check satisfied, in whole or in part.
    pub fn looked_at_by_a_check(&self) -> usize {
        self.needs_attention + self.checked + self.checked_in_part
    }

    /// How many rest on somebody's word and nothing else: the owner's notes, the owner's check by
    /// hand, the owner's answer, or the AI coding tool's. Never added to the ones a check looked at.
    pub fn on_somebodys_word(&self) -> usize {
        self.documented + self.by_hand + self.attested + self.stated
    }
}

/// The opening sentence of the counts, the same in compliance.md and report.html, with `open` and
/// `close` around each number and its words (`**` in Markdown, `<strong>` in HTML).
///
/// Its numbers add up to how many apply. It once said "N have been looked at by something and M
/// have not", with N the problems found and the checks and M the ones nothing reached, and the
/// requirements that rest on somebody's word were in neither (deep review R5). They are a group of
/// their own here, never added to what something looked at.
pub fn lede(c: &Counts, open: &str, close: &str) -> String {
    let word = c.on_somebodys_word();
    let looked = format!(
        "{open}{} {} been looked at by something{close}",
        c.looked_at_by_a_check(),
        if c.looked_at_by_a_check() == 1 {
            "has"
        } else {
            "have"
        }
    );
    let nothing = format!(
        "{open}{} {} not been looked at at all{close}",
        c.not_verified,
        if c.not_verified == 1 { "has" } else { "have" }
    );
    let mut parts = vec![looked];
    if c.app_tested > 0 {
        parts.push(format!(
            "{open}{} {} been tested only by the app's own tests{close} (written by your AI \
             coding tool, and not a check of `sv`'s)",
            c.app_tested,
            if c.app_tested == 1 { "has" } else { "have" }
        ));
    }
    if word > 0 {
        parts.push(format!(
            "{open}{word} {} only on somebody's word{close} (yours, or your AI coding tool's, which \
             nothing here repeated)",
            if word == 1 { "rests" } else { "rest" }
        ));
    }
    let middle = if parts.len() == 1 {
        format!("{} and {nothing}", parts[0])
    } else {
        format!("{}, and {nothing}", parts.join(", "))
    };
    format!(
        "{} requirement{} to this app. Of those, {middle}.",
        c.applicable,
        if c.applicable == 1 {
            " applies"
        } else {
            "s apply"
        }
    )
}

/// The prefix of an OWASP AISVS Appendix C requirement id.
pub const APPENDIX_C: &str = "AC.";

/// OWASP AISVS Appendix C, *AI-Assisted Secure Coding*, apart from the app's own requirements.
///
/// Its requirements are about how the app is built with an AI coding tool: a written workflow, how
/// the tool was chosen, what it is given, pipeline and organization infrastructure. No check in `sv`
/// reaches them, so in the headline numbers every one read *not verified*, about a sixth of the
/// whole on the Flask example, and made the app look further from done than anything in it was.
/// They are listed here instead, by what happens to each: given to the AI coding tool as rules
/// (`sv rules`, `stackvet_guidance`), which is not evidence; asked of the owner; or reached by
/// nothing. One that a check found a problem with, or has any evidence for, stays among the app's
/// requirements and counts as they do.
#[derive(Debug, Clone, Serialize, Default)]
pub struct AiProcess {
    pub lines: Vec<AiProcessLine>,
    /// Appendix C requirements that do not apply to this app (listed with the others that do not).
    pub not_applicable: usize,
    /// Appendix C requirements waiting on a question nobody has answered.
    pub not_assessed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiProcessLine {
    pub id: String,
    pub level: u8,
    pub description: String,
    /// `rules-given`, `your-decision`, or `nothing-reaches-it`.
    pub route: &'static str,
}

impl AiProcess {
    pub fn count(&self, route: &str) -> usize {
        self.lines.iter().filter(|l| l.route == route).count()
    }

    /// The paragraph before the list, the same in every format.
    pub fn summary(&self) -> Said {
        let n = self.lines.len();
        let mut out = said![
            n,
            if n == 1 {
                " requirement"
            } else {
                " requirements"
            },
            " of OWASP AISVS Appendix C (AI-Assisted Secure Coding) apply to how this \
             app is built with an AI coding tool, rather than to the app itself, and nothing has \
             checked ",
            if n == 1 {
                "it. It is"
            } else {
                "them. They are"
            },
            " listed here rather than in the counts above.",
        ];
        let rules = self.count("rules-given");
        if rules > 0 {
            out.add(said![
                " ",
                rules,
                if rules == 1 { " is" } else { " are" },
                " what the rules given to your AI coding tool come from (`sv rules`, or \
                 `stackvet_guidance` from inside the tool); the rules are instructions, and \
                 following them is not evidence that ",
                if rules == 1 { "it is" } else { "they are" },
                " met.",
            ]);
        }
        let yours = self.count("your-decision");
        if yours > 0 {
            out.add(said![
                " ",
                yours,
                if yours == 1 {
                    " is your decision, and is among your questions."
                } else {
                    " are your decisions, and are among your questions."
                },
            ]);
        }
        let nothing = self.count("nothing-reaches-it");
        if nothing > 0 {
            out.add(said![
                " Nothing in `sv` reaches the other ",
                nothing,
                ": most are about a CI pipeline or an organization's AI tooling.",
            ]);
        }
        if self.not_applicable > 0 {
            out.add(said![
                " ",
                self.not_applicable,
                if self.not_applicable == 1 {
                    " more does not apply to this app, and is listed with the others that do not."
                } else {
                    " more do not apply to this app, and are listed with the others that do not."
                },
            ]);
        }
        if self.not_assessed > 0 {
            out.add(said![
                " ",
                self.not_assessed,
                if self.not_assessed == 1 {
                    " more waits on a question nobody has answered."
                } else {
                    " more wait on a question nobody has answered."
                },
            ]);
        }
        out
    }

    /// What a route means, for the list. Of a fetched project, a rule `sv` gives an AI coding tool says nothing of how
    /// the project was built (backlog 0677, part 2).
    pub fn route_text(report: &Report, route: &str) -> &'static str {
        match route {
            "rules-given" if report.fetched.is_some() => {
                "a rule sv gives an AI coding tool, which says nothing of how this project was built"
            }
            "rules-given" => "given to your AI coding tool as a rule",
            "your-decision" => "your decision, among your questions",
            _ => "nothing in `sv` reaches it",
        }
    }
}

/// The `sv` that made a report: its version, and the commit it was built from. The commit is
/// `unknown` for a build made outside a checkout with none given (see `crates/sv-cli/build.rs`).
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct MadeBy {
    pub version: String,
    pub commit: String,
    /// Whether `sv` was built from a checkout with changes to tracked files not committed (backlog 0233): then
    /// the commit does not say exactly what was built.
    pub uncommitted_changes: bool,
}

impl MadeBy {
    /// `0.1.0 (commit 9573c0d1a2b3)`: the commit cut to twelve characters, which is plenty to find
    /// it by and short enough to read.
    pub fn describe(&self) -> String {
        let commit = match self.commit.get(..12) {
            Some(short) if self.commit.chars().all(|c| c.is_ascii_hexdigit()) => short,
            _ => self.commit.as_str(),
        };
        format!("{} (commit {commit})", self.version)
    }
}

/// When a run started and what it read. See `Report::run_record`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunRecord {
    /// `2026-10-04T18:55:02Z`, for a person.
    pub started: String,
    /// The same moment in milliseconds since 1970, for a program comparing two reports.
    pub started_unix_ms: u64,
    /// The SHA-256 of `stackvet.toml`'s bytes as this run read them, in lowercase hex.
    pub securevibe_toml_sha256: String,
    /// Twelve hex digits naming this run, on every page of its report and in its SARIF, so pages
    /// read apart can be told to be of one run (backlog 226, part 2, item 12). Empty in a record
    /// made before it, and then left out.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub run_id: String,
    /// What this run read besides `stackvet.toml` that can move a requirement, so two runs that
    /// differ can say why (ADR-083, decision 3). Left out of a record made before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inputs: Option<RunInputs>,
    /// The options of `sv report` this report was written with that change what it holds (`--run`, `--slow`,
    /// `--no-tools`, `--keep-tool-output`, `--advisories DIR`, `--codeql-results FILE`, each path made
    /// absolute), so `sv review` can write it again the same way (backlog 0578). Left out of a report written another
    /// way (`sv bundle`, the MCP server) and of one made before it; empty for a report written with none of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

/// The SHA-256 of each thing a run read, besides `stackvet.toml`, that can change which
/// requirements are credited, in lowercase hex; `None` for a file that was not there. The seals
/// a review leaves are lines in these files and in `stackvet.toml`, so they are covered too. The
/// keys that check the seals, in the person's own settings, are left out on purpose: no record
/// of a secret key, not even its hash, is kept outside the place it lives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RunInputs {
    /// The security notes (`security-notes.md`) as this run read them.
    pub security_notes_sha256: Option<String>,
    /// The design decisions (`design-decisions.md`) as this run read them.
    pub design_decisions_sha256: Option<String>,
    /// Every file in `sv`'s data folder, by name and content: the standards, the rules, and what
    /// each check knows. Two copies of one version of `sv` can be given different data.
    pub sv_data_sha256: Option<String>,
    /// The same folder, file by file, so a report says which file differs, not only that the folder does (backlog
    /// 0233). A list of records rather than a map from name to hash: the credential scan reads a file name beside a
    /// value as a secret assigned, and a data file can be named for passwords or secrets. Left out of an older record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sv_data_files: Vec<DataFileHash>,
    /// The helper images `sv` ran, each as the name and digest it is run by (backlog 0238), so a run is repeatable and a
    /// moved tag cannot change what ran. Left out of a record that predates it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helper_images: Vec<String>,
    /// The digest of the app's own image, as the local Docker has it, when the app was run (backlog 0238). `None` when the
    /// app was not run, or Docker could not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_image_digest: Option<String>,
}

/// One file of `sv`'s data folder and the SHA-256 of its content (backlog 0233).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DataFileHash {
    /// The file's name in the folder, written with `/` on every system.
    pub file: String,
    pub sha256: String,
}

impl RunRecord {
    /// "2026-10-10T00:01:02Z, run 1a2b3c4d5e6f", for the line at the top of each page.
    pub fn describe(&self) -> String {
        let started = utc_for_a_person(&self.started);
        if self.run_id.is_empty() {
            started
        } else {
            format!("{started}, run {}", self.run_id)
        }
    }
}

/// `2026-10-04T18:55:02Z`, as a person reads it: `2026-10-04 18:55:02 UTC`. The `Z` says UTC only to
/// someone who knows the notation, and a report read beside a local clock looked stale (backlog 0255).
/// Anything not in that shape is returned as it was.
pub fn utc_for_a_person(stamp: &str) -> String {
    let shaped = stamp.len() == 20
        && stamp.as_bytes()[10] == b'T'
        && stamp.ends_with('Z')
        && stamp[..10].bytes().all(|b| b.is_ascii_digit() || b == b'-')
        && stamp[11..19]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b':');
    if shaped {
        format!("{} {} UTC", &stamp[..10], &stamp[11..19])
    } else {
        stamp.to_owned()
    }
}

fn default_manifest_file() -> String {
    sv_frameworks::names::MANIFEST.to_owned()
}

/// Why a report's app is held to its ASVS level, on whose word, and what level 2 would add.
#[derive(Debug, Clone, Serialize)]
pub struct LevelWhy {
    /// The answers that decide it, in words: "stackvet.toml says customers use it".
    pub because: String,
    /// At level 1, how many more requirements would apply at level 2.
    pub level_two_more: usize,
    /// At level 1, what the app's own code shows that the answers do not: a sign-up route, or
    /// field names for sensitive information (ADR-024, Later, 9 October 2026). A question for the
    /// owner, never a finding.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<sv_check::level_hints::Hint>,
    /// Whether a person confirmed those answers through `sv review`, and whether that still holds
    /// (ADR-024, Later, 9 October 2026). `None` when nobody has tried: the answers are then
    /// unconfirmed, as every report said before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<ScopeConfirmed>,
}

/// Whose word the answers that set the level are, from `[scope-review]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum ScopeConfirmed {
    /// Confirmed through `sv review`, the seal holds here, and the answers are the same as then:
    /// who, when, and what the seal shows, as every other recorded entry says it.
    Confirmed {
        by: String,
        on: String,
        sealed: String,
    },
    /// Confirmed, the seal holds, and an answer has changed since: unconfirmed again.
    Changed { by: String, on: String },
    /// An entry whose seal does not count here, and why, as the end of a sentence.
    NotCounted { why: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub app_name: String,
    pub target_level: u8,
    /// Why the app is held to `target_level`, and how many more requirements level 2 would bring at
    /// level 1 (the gap analysis of 7 October 2026, finding 17). `None` for a report built without
    /// a manifest's answers, which then says nothing more than its level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_why: Option<LevelWhy>,
    /// The older report this run was compared with (`--baseline`, ADR-029, Later, 9 October 2026),
    /// and which of this run's findings it holds. `None` without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<BaselineNote>,
    /// What the record of the build loop shows (ADR-076): how often the AI coding tool asked `sv`
    /// while the app was built. `None` for a report not written to a report folder, which then says
    /// nothing about it; a report folder's report always has one, with no calls when nothing shows
    /// `sv` was used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_loop: Option<BuildLoop>,
    /// How long each stage of the run and each outside tool took, in the order they ran (backlog
    /// 226, part 2, item 13). Empty for a report not made by a run, and then left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub timings: Vec<Timing>,
    /// What `sv` saw of the running app (ADR-082), written as its own file, `seen.json`, and kept
    /// out of `report.json`. `None` when the app was not asked anything.
    #[serde(skip)]
    pub seen: Option<seen::Seen>,
    /// The lines of the app's code each code finding is on, the one before and after with it, redacted, by file and
    /// line (backlog 0378, part 2). Never in `report.json`: it holds the app's code, and the report pages show it.
    #[serde(skip)]
    pub code_lines: std::collections::BTreeMap<(String, usize), Vec<(usize, String)>>,
    /// The app's software bill of materials, as `sbom.cdx.json` beside the report holds it (backlog 0382). Never in
    /// `report.json`: it is a file of its own. `None` in a report made without one.
    #[serde(skip)]
    pub sbom: Option<SbomFile>,
    /// Passed in rather than read from a clock, so the same app twice produces the same bytes.
    pub generated: Option<String>,
    /// Which `sv` made this report, so whoever reads it can tell which checks it had. Without it, a
    /// review naming a rule the reader's `sv` does not have could not be explained.
    pub sv: MadeBy,
    /// When the run that made this report started, and which `stackvet.toml` it read. Only in
    /// `report.json`, and only when a run filled it in, so a report built without one is unchanged.
    ///
    /// Two runs at once on family-hub (3 October 2026) wrote the same folder, and the one that
    /// finished last, a failed run, replaced the good report with nothing to say it was older (BACKLOG,
    /// "What the owner hit building family-hub", item 2). With this, a run can tell that the report
    /// it would replace came from a run that started after it, and a reader can tell two reports of
    /// different files apart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_record: Option<RunRecord>,
    /// Somebody else's project, fetched from its address (backlog 0670, ADR-154): its address, its commit, and whose
    /// answers its `stackvet.toml` holds. Every page then says so at its top, and the short version is written for a
    /// reader weighing the risk of using it (`fetched`). `None` for an app of the person's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fetched: Option<fetched::FetchedProject>,
    /// The manifest's file name as this run read it: `stackvet.toml`, or `stackvet.toml` while
    /// an app still has it under that name (ADR-062). Older reports carry none, and are read as the
    /// new name.
    #[serde(default = "default_manifest_file")]
    pub manifest_file: String,
    /// One sentence about the app having been started, and under which fence.
    ///
    /// Absent when it was not started, in which case the gap list says so. Present and prominent
    /// when it was, because a report whose evidence came from a *running* app is a different kind
    /// of document from one that only read files, and the reader should not have to work that out
    /// from which sections happen to be populated.
    pub run_note: Option<String>,
    /// Everything the checks did while the app ran, one step per entry.
    ///
    /// Kept apart from `run_note` rather than joined into it. Thirty steps crammed into one
    /// sentence made a 381-word paragraph, and it was the first thing on the page: the reader met a
    /// wall of semicolons before they met a single finding. A list can be skimmed, and the HTML
    /// report folds it away until somebody wants it.
    pub run_steps: Vec<String>,
    /// The last lines the app's own test runner printed, when its suite failed under `--run`.
    pub test_output: Option<sv_check::suite::FailingOutput>,
    /// Whether the app was started, said once and plainly. `None` only where nobody recorded it.
    pub run_status: Option<RunStatus>,
    pub counts: Counts,
    pub requirements: Vec<RequirementLine>,
    /// OWASP AISVS Appendix C, apart from the app's own requirements. See `AiProcess`.
    pub ai_process: AiProcess,
    pub excluded: Vec<ExcludedRequirement>,
    pub undecided: Vec<UndecidedRequirement>,
    pub claims: Vec<ClaimLine>,
    pub findings: Vec<Finding>,
    /// Findings a person set aside: false alarms, no longer in `findings`, and accepted risks,
    /// still in it. See `sv_check::review`.
    pub set_aside: Vec<sv_check::review::SetAside>,
    /// Every signed entry that counts today and stops by the calendar, with its last day (ADR-180). Always in the file, so
    /// a program can tell none from a report made before it was said.
    pub lapses: Vec<lapses::Lapse>,
    /// Rules that fired in test code and are information, not findings (ADR-091): not counted, listed
    /// in their own section for a person to review with `sv review`. Left out of the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_information: Vec<Finding>,
    /// Entries in `[[finding-review]]` that do not count, each with its reason.
    pub reviews_not_counted: Vec<String>,
    pub out_of_scope: Vec<OutOfScopeFinding>,
    /// Checks that ran, were satisfied, and whose requirements are not in the tables above —
    /// because they name no requirement at all, or name ones this app is not being assessed against.
    ///
    /// Shown rather than dropped. The first version of this held only the first case, and the
    /// consequence showed up the moment the probes were folded in: they verified three requirements
    /// that are above this app's target level, the count said "0 checked", and a reader would have
    /// concluded the probes never ran. A vanishing positive claim is safer than a vanishing finding
    /// and still tells the reader something untrue.
    pub satisfied_elsewhere: Vec<SatisfiedElsewhere>,
    pub checklist_above_level: Vec<ChecklistAboveLevel>,
    /// Applicable requirements with nothing stronger than someone's word and no test in the app naming them,
    /// lowest level first. A test that names a requirement and passes is the one route to evidence
    /// for every requirement, including the ones no check here can reach, so this is the list of
    /// what to write.
    pub tests_to_write: Vec<TestToWrite>,
    /// Applicable requirements a test in the app names, still without evidence: the tests were not
    /// run, or did not pass.
    pub named_not_credited: Vec<String>,
    /// How many unverified requirements were left out of `tests_to_write` because a test cannot
    /// show them: documentation, deployment, a development process, or design review.
    pub not_for_tests: usize,
    /// The applicable requirements only a person can settle, each with what doing something about
    /// it involves. Empty when the catalogs were not given.
    pub only_you_can_check: Vec<sv_check::human::Item>,
    /// For an app that will be on the internet, the requirements only its live site can answer,
    /// and who answers each (`live`). Empty for any other app. Credits nothing.
    pub before_going_live: Vec<live::LiveItem>,
    /// Whether stackvet.toml says the app will be on the internet (`deployment = "internet"`): when the checklist
    /// before going live (`checklist`, backlog 0589) has its steps at the host and at the live address.
    #[serde(default)]
    pub on_the_internet: bool,
    /// The kinds of data and the outside services `stackvet.toml` names, for a later report to be set against
    /// (`declared`, backlog 0999).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared: Option<declared::Declared>,
    /// What the hook record showed (backlog 0566, ADR-122), only when the person asked for it to be read for this run
    /// (`sv report --hook-record`). Its own section, apart from every count; credits nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_record: Option<hook::HookSeen>,
    /// What the AI coding tool did that is worth a look (backlog 0630, ADR-131): its own section, read from git, the hook
    /// record when it was read, and the last report. Decides nothing and counts toward nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_behavior: Option<tool_behavior::ToolBehavior>,
    /// The routes in the code no request of the run reached (backlog 0887, ADR-173), when any route was read. Decides
    /// nothing and counts toward nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unasked_routes: Option<sv_check::unasked_routes::UnaskedRoutes>,
    /// The checklist lines the owner ticked in `sv review` (backlog 0604, ADR-121), by each line's key, with the day,
    /// for those whose seal holds here. Shown as done in the checklist; credits nothing.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub checklist_done: std::collections::BTreeMap<String, String>,
    /// What the AI coding tool's own files in the folder let it do (ADR-049). Not the app, so it
    /// credits nothing and finds nothing; the report says it apart from everything else.
    pub ai_tool: sv_check::ai_tool::AiToolFiles,
    /// The comments in the app's code that tell a scanner to look away (backlog 0400): each on a line of its own in
    /// a section of their own, counting against no requirement and crediting nothing (the owner's choice, 14
    /// October 2026).
    pub look_away: sv_check::look_away::LookAway,
    /// How many of those no catalog has an instruction for: the design-review controls, which are
    /// standards that are checklists already. Counted rather than listed.
    pub no_instructions_yet: usize,
    /// Every question a person could answer for this app: the design questions and security notes
    /// nobody has answered, the ones only the AI coding tool has, and the checks to make by hand.
    /// Wider than `only_you_can_check`, which leaves out what a test could also settle; this is what
    /// the AI coding tool is given to ask the owner (`interview`).
    pub questions_for_you: Vec<sv_check::human::Item>,
    /// What could go wrong with this app, and what the evidence says about each. Empty when the
    /// threat rules were not given.
    pub threats: Vec<threats::ThreatLine>,
    /// The parts of the app the threats concern, and whether each is there.
    pub threat_parts: Vec<threats::PartLine>,
    /// The MITRE ATLAS release the threats' references were read from, when they carry any.
    pub threat_atlas_release: Option<String>,
    pub gaps: Vec<Gap>,
    /// The same limits as `gaps`, per family of findings, for a program. Filled by whoever ran the
    /// checks (`sv report`); empty when a report is built without them.
    pub examined: Vec<Examined>,
    /// What the checks that read the app's files could not do, which makes `sv report` exit 2 (DESIGN,
    /// "Exit codes for CI"). Filled by `sv report`; not in report.json, where `gaps` and `examined`
    /// say the same.
    #[serde(skip)]
    pub could_not_run: Vec<String>,
    /// What they read only in part (a link not followed), which makes it exit 2 only with
    /// `--fail-on not-assessed`.
    #[serde(skip)]
    pub partly_read: Vec<String>,
    /// The kinds of run that did not happen this time, and how many applicable requirements only
    /// they could have checked (gap analysis 6.1). Filled by `sv report` (`not_run_this_time`);
    /// `None` when a report is built without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_run_this_time: Option<NotRunThisTime>,
    /// For each requirement left *not verified*, what could settle it, in a short phrase for its row (backlog 0426):
    /// a check of the running app, an outside tool, the app's own tests, or only the person. Filled by `sv report`
    /// (`could_settle`); never a credit, and empty when a report is built without it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub could_settle: BTreeMap<String, String>,
    /// A plain-language line for each requirement that has one (`data/plain-requirements.json`, backlog 0372), shown
    /// beside the framework's own words, never in place of them. Not in `report.json`: it is `sv`'s data, not the app's.
    #[serde(skip)]
    pub plain: BTreeMap<String, String>,
    /// The paper `report.pdf` is laid out on, from stackvet.toml's `report-paper` (ADR-116).
    #[serde(skip)]
    pub paper: pdf::Paper,
}

/// What kind of run a report came from, said by what it was not: the short version's line about
/// the kinds of run that did not happen. Plain `sv check` can credit a handful of requirements; most
/// need the app running, signed in, or an outside tool, and a reader seeing only "not verified"
/// could not tell which.
#[derive(Debug, Clone, Default, Serialize)]
pub struct NotRunThisTime {
    /// Each kind of run that did not happen, in words with how to run it.
    pub kinds: Vec<String>,
    /// Applicable requirements not already found failing or checked that only those kinds of run
    /// have a check able to credit.
    pub only_they_reach: usize,
}

/// The kinds of run this report did not have, and how many requirements only they reach.
///
/// `reach` is `data/reach.json`: for each requirement, the kinds of run with a check that can
/// credit it (written by `tools/coverage.py`), and the languages the outside tools that can credit
/// it read. `tools_run` is whether the outside tools ran, and `app_languages` the languages the app
/// is written in: a tool's reach counts only for an app in a language it reads (backlog 0471).
/// Whether the app ran, and signed in, is read from `run_status`; with none recorded, nothing is
/// said about it. `None` when every kind of run happened.
pub fn not_run_this_time(
    report: &Report,
    reach: &Reach,
    tools_run: bool,
    app_languages: &std::collections::BTreeSet<String>,
) -> Option<NotRunThisTime> {
    let mut not_run: Vec<&str> = Vec::new();
    let mut kinds = Vec::new();
    match &report.run_status {
        Some(RunStatus::NotAsked { .. }) | Some(RunStatus::CouldNotStart { .. }) => {
            not_run.extend(["running", "signed-in"]);
            kinds.push("the running app, signed in or not (`sv report --run`)".to_owned());
        }
        Some(RunStatus::Started {
            signed_in: false, ..
        }) => {
            not_run.push("signed-in");
            kinds.push(
                "signed-in checks (a `users` section in stackvet.toml with test accounts)"
                    .to_owned(),
            );
        }
        _ => {}
    }
    if !tools_run {
        not_run.push("tools");
        kinds.push(
            "outside tools such as Semgrep (they run with `sv report` at a terminal, and from the MCP server only \
             when you set it up to run them)"
                .to_owned(),
        );
    }
    if kinds.is_empty() {
        return None;
    }
    let only_they_reach = report
        .requirements
        .iter()
        .filter(|r| {
            !matches!(
                r.status,
                Status::NeedsAttention | Status::Checked | Status::CheckedInPart
            )
        })
        .filter(|r| {
            // A tool reaches the requirement here only if it reads one of the app's languages; one
            // recorded with no languages is taken to read any.
            let tools_read_it = || {
                reach
                    .tools_languages
                    .get(&r.id)
                    .is_none_or(|langs| langs.iter().any(|l| l == "*" || app_languages.contains(l)))
            };
            reach.requirements.get(&r.id).is_some_and(|k| {
                let here: Vec<&str> = k
                    .iter()
                    .map(String::as_str)
                    .filter(|k| *k != "tools" || tools_read_it())
                    .collect();
                !here.is_empty() && here.iter().all(|k| not_run.contains(k))
            })
        })
        .count();
    Some(NotRunThisTime {
        kinds,
        only_they_reach,
    })
}

/// `data/reach.json`, read.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Reach {
    /// Requirement id to the kinds of run that can credit it.
    pub requirements: BTreeMap<String, Vec<String>>,
    /// Requirement id to the languages the outside tools that can credit it read, `*` for any.
    #[serde(default)]
    pub tools_languages: BTreeMap<String, Vec<String>>,
}

/// For each requirement left *not verified*, what could settle it, in a phrase for its row (backlog 0426).
///
/// Read from `reach` as `not_run_this_time` reads it, with the same rule for the outside tools' languages. A kind of
/// run that did not happen is named with how to run it; one that happened and settled nothing is said to have, so the
/// row does not invite the same run again. A requirement no check reaches is the app's tests' to settle when a test
/// could, and otherwise the person's. The phrase is about what *could* settle the row, never a credit.
pub fn could_settle(
    report: &Report,
    reach: &Reach,
    tools_run: bool,
    app_languages: &std::collections::BTreeSet<String>,
) -> BTreeMap<String, String> {
    let (app_ran, signed_in) = match &report.run_status {
        Some(RunStatus::Started { signed_in, .. }) => (true, *signed_in),
        Some(_) => (false, false),
        // Nothing recorded about the app's run: nothing is said about it.
        None => (true, true),
    };
    let a_test_could: std::collections::BTreeSet<&str> = report
        .tests_to_write
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    let listed: std::collections::BTreeSet<&str> = report
        .only_you_can_check
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    let mut out = BTreeMap::new();
    for r in report
        .requirements
        .iter()
        .filter(|r| r.status == Status::NotVerified)
    {
        let tools_read_it = reach
            .tools_languages
            .get(&r.id)
            .is_none_or(|langs| langs.iter().any(|l| l == "*" || app_languages.contains(l)));
        let kinds: Vec<&str> = reach
            .requirements
            .get(&r.id)
            .map(|k| {
                k.iter()
                    .map(String::as_str)
                    .filter(|k| *k != "tools" || tools_read_it)
                    .collect()
            })
            .unwrap_or_default();
        let mut said: Vec<&str> = Vec::new();
        let running = kinds.contains(&"running");
        let needs_sign_in = kinds.contains(&"signed-in");
        if (running || needs_sign_in) && !app_ran {
            said.push("a check of the running app could settle it (`sv report --run`)");
        } else if needs_sign_in && !signed_in {
            said.push(
                "a check signed in as a test user could settle it (a `users` section in stackvet.toml, and \
                 `sv report --run`)",
            );
        } else if running || needs_sign_in {
            said.push("the app ran, and no check of it settled this");
        }
        if kinds.contains(&"tools") {
            said.push(if tools_run {
                "the outside tools ran, and none settled this"
            } else {
                "an outside tool could (they run with `sv report` at a terminal)"
            });
        }
        if kinds.contains(&"production") {
            said.push("only the live site can show it (`sv probe` once it is on the internet)");
        }
        if kinds.contains(&"advisories") {
            said.push("the advisory data could, once it is downloaded");
        }
        if kinds.contains(&"static") && said.is_empty() {
            said.push("sv's own reading of the code looked, and settled nothing");
        }
        if a_test_could.contains(r.id.as_str()) {
            // Of a fetched project, the test is its author's to write (backlog 0677, part 2).
            said.push(if report.fetched.is_some() {
                "a test of the project's own could, which its author would write"
            } else {
                "a test of the app's could (ask your AI coding tool to write one)"
            });
        }
        if said.is_empty() {
            said.push(if listed.contains(r.id.as_str()) {
                "only you can (it is in \"What only you can check\")"
            } else {
                "only you can: no check of sv's speaks to it"
            });
        }
        out.insert(r.id.clone(), said.join("; "));
    }
    out
}

/// What could settle a row left *not verified*, as its status cell says it after the status (backlog 0426); empty for
/// any other row, a row with supporting checks (whose cell already says a person has to answer it), and a report built
/// without `could_settle`.
pub fn could_settle_note(report: &Report, line: &RequirementLine) -> String {
    if line.status != Status::NotVerified || !line.supported_by.is_empty() {
        return String::new();
    }
    report
        .could_settle
        .get(&line.id)
        .map(|said| format!(" \u{2014} {said}"))
        .unwrap_or_default()
}

/// What could settle a requirement, from its kinds of run in `data/reach.json` alone, for an answer that has no report
/// to read the run from (`stackvet_explain`, backlog 0426): each kind with how to run it.
pub fn could_settle_kinds(kinds: &[String]) -> Said {
    let kinds: Vec<&'static str> = kinds
        .iter()
        .filter_map(|k| {
            Some(match k.as_str() {
                "static" => "sv's own reading of the code",
                "running" => "a check of the running app (`sv report --run`)",
                "signed-in" => {
                    "a check signed in as a test user (a `users` section in stackvet.toml, and `sv report --run`)"
                }
                "tools" => "an outside tool (they run with `sv report` at a terminal)",
                "production" => "the live site (`sv probe` once it is on the internet)",
                "advisories" => "the advisory data, once it is downloaded",
                _ => return None,
            })
        })
        .collect();
    if kinds.is_empty() {
        return said![
            "no check of sv's speaks to it: a test of the app's, or the person's own answer, can"
        ];
    }
    let mut said = Said::default();
    for (n, kind) in kinds.iter().enumerate() {
        said.add(said![if n > 0 { "; " } else { "" }, *kind]);
    }
    said
}

/// How many of the requirements that apply have a plain-language line, said above them (backlog 0372); `None` when
/// none has, or all have.
pub fn plain_note(report: &Report) -> Option<String> {
    let all = report.requirements.len();
    let with = report
        .requirements
        .iter()
        .filter(|r| report.plain.contains_key(&r.id))
        .count();
    (with > 0 && with < all).then(|| {
        format!(
            "{with} of these {all} requirements have a line in plain words, with the standard's own words beside \
             it; the rest show the standard's words only, for now. The standard's words are what a requirement \
             means."
        )
    })
}

/// `data/plain-requirements.json`, read: requirement id to its plain-language line (backlog 0372).
#[derive(Debug, serde::Deserialize)]
pub struct PlainRequirements {
    #[serde(rename = "_comment", default)]
    _comment: String,
    pub plain: BTreeMap<String, String>,
}

/// `data/reach.json`, read.
pub fn read_reach(text: &str) -> anyhow::Result<Reach> {
    Ok(serde_json::from_str::<Reach>(text)?)
}

#[derive(Debug, Clone, Serialize)]
pub struct TestToWrite {
    pub id: String,
    pub level: u8,
    pub description: String,
}

/// Whether `--run` started the app.
///
/// The report's counts change a great deal with it, and a reader, or the AI coding tool reading the
/// terminal for the owner, should not have to work out from them which happened. On the owner's
/// first build from scratch the tool had to.
#[must_use = "how a run ended is worked out to be reported"]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum RunStatus {
    /// Not asked for; `why` says how to ask.
    NotAsked { why: String },
    /// The app came up and was asked questions.
    Started {
        image: String,
        /// Requests sent without signing in, and how many of them it answered.
        asked: usize,
        answered: usize,
        /// Whether it was asked more as signed-in users.
        signed_in: bool,
        /// Its own tests: `passed`, `failed`, `stopped` (for taking too long), `could-not-write` (stopped on the app's
        /// read-only folder), `database-stopped` (a database it needs had stopped by the end of them, or before them),
        /// `none-passed` (the command ended well and its report names no test that passed), `could-not-start` (a command
        /// was declared, and nothing could run it), or `not-declared`.
        tests: String,
        /// When a database `sv` started beside it had stopped, in words, when one had (backlog 1050).
        #[serde(skip_serializing_if = "Option::is_none")]
        database_lost: Option<String>,
    },
    /// Asked for, and the app could not be started or never answered.
    CouldNotStart { why: String },
}

impl RunStatus {
    /// Whether a test run's output says it stopped on writing into a folder it may not write to: the app's own folder,
    /// mounted read-only while it runs (backlog 0639). The owner's Cursor build wrote `--junitxml=junit.xml` into it,
    /// and pytest stopped with `Read-only file system: '/app/junit.xml'`; its 27 tests pass.
    pub fn wrote_into_read_only(output: &str) -> bool {
        output.contains("Read-only file system") || output.contains("EROFS")
    }

    /// `tests` for a run, from the exit code of its test command, when one was declared and run.
    pub fn tests_state(exit_code: Option<i32>) -> &'static str {
        match exit_code {
            None => "not-declared",
            Some(0) => "passed",
            Some(_) => "failed",
        }
    }

    /// One line, for the terminal.
    pub fn line(&self) -> String {
        match self {
            RunStatus::NotAsked { why } => format!("The app was not started. {why}"),
            RunStatus::CouldNotStart { why } => {
                format!("--run was given, and the app could not be started. {why}")
            }
            RunStatus::Started {
                image,
                asked,
                answered,
                signed_in,
                tests,
                database_lost,
            } => {
                let then = if *signed_in {
                    ", and was then asked more as test users signed in to it"
                } else {
                    ""
                };
                let tests = match tests.as_str() {
                    "passed" => "Its own tests passed.",
                    "failed" => {
                        "Its own tests failed; the report shows the last lines they printed."
                    }
                    "stopped" => {
                        "Its own tests took longer than a test run may and were stopped, so they \
                         credit nothing; the report shows the last lines they printed."
                    }
                    "could-not-write" => {
                        "Its own tests stopped on writing into the app's folder, which is read-only while it runs, \
                         so whether they pass is not known from this run; the report shows the last lines they \
                         printed."
                    }
                    "database-stopped" => {
                        "Its own tests credit nothing, since a database it needs had stopped."
                    }
                    "could-not-start" => {
                        "Its own tests could not be started, so they credit nothing; the report says why."
                    }
                    "none-passed" => {
                        "Its test command ended well, and the report it wrote names no test that passed, so its own \
                         tests credit nothing."
                    }
                    _ => "stackvet.toml declares no test command, so its own tests were not run.",
                };
                let lost = database_lost.as_ref().map_or(String::new(), |lost| {
                    format!(" {lost}, so nothing the app showed without it is used.")
                });
                format!(
                    "The app was started with {image} and answered {answered} of the {asked} \
                     request{} sent to it without signing in{then}.{lost} {tests}",
                    if *asked == 1 { "" } else { "s" }
                )
            }
        }
    }
}

/// `text` as a terminal can show it safely: line breaks and tabs kept, and every other control
/// character, and every character that hides or reorders text, written out as `\u{...}`. Text from the
/// app reaches the terminal in file names, findings, and what its tests printed, and an escape
/// character there can move the cursor, rewrite what is on screen, retitle the window, or on some
/// terminals set the clipboard (the deep review's improvement 5). `sv` prints no colors of its own.
pub fn visible(text: &str) -> std::borrow::Cow<'_, str> {
    written_out(text, |c| format!("\\u{{{:04x}}}", u32::from(c)))
}

/// The same for a JSON document, whose own way of writing such a character is used (`\u202e`), so that what a terminal
/// shows safely is still JSON to a program. Through `visible` a package whose name holds an invisible character made
/// `sv sbom` print a document no program could read (backlog 0879).
pub fn visible_json(document: &str) -> std::borrow::Cow<'_, str> {
    // Every character `written_out` picks is below U+10000, so one escape writes it.
    written_out(document, |c| format!("\\u{:04x}", u32::from(c)))
}

fn written_out(text: &str, escape: impl Fn(char) -> String) -> std::borrow::Cow<'_, str> {
    let unsafe_char = |c: char| (c.is_control() && c != '\n' && c != '\t') || hides_or_reorders(c);
    if !text.chars().any(unsafe_char) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        if unsafe_char(c) {
            out.push_str(&escape(c));
        } else {
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The sentence before a failing suite's output, the same in every format.
pub fn test_output_intro(t: &sv_check::suite::FailingOutput) -> String {
    let what = if t.lines_total == 0 {
        "It printed nothing.".to_owned()
    } else if t.lines_kept == t.lines_total {
        format!(
            "This is everything it printed ({} line{}).",
            t.lines_total,
            if t.lines_total == 1 { "" } else { "s" }
        )
    } else {
        format!(
            "These are the last {} of the {} lines it printed, where test runners put which tests \
             failed and why.",
            t.lines_kept, t.lines_total
        )
    };
    let redacted = match t.redacted {
        0 => String::new(),
        1 => " One value that looked like a credential is cut short.".to_owned(),
        n => format!(" {n} values that looked like credentials are cut short."),
    };
    match &t.stopped_after {
        Some(after) => format!(
            "The app's own tests had not finished after {after}, the most a test run may take, \
             and were stopped. {what}{redacted}"
        ),
        // Writing into the app's folder, read-only while it runs: most often a test report written beside the code
        // rather than under /sv-reports (backlog 0639). Not a failing test, and not a passing one.
        None if t.exit_code != 0 && RunStatus::wrote_into_read_only(&t.text) => format!(
            "The app's own tests stopped when `sv` ran them (exit {}) on writing into the app's folder, which is \
             read-only while it runs (the output says `Read-only file system`), so whether they pass is not known \
             from this run. Most often it is the test report: a test command that writes one must write it under \
             `/sv-reports`, as `--junitxml=/sv-reports/junit.xml`. `sv preflight` says where the test command \
             writes its report. {what}{redacted}",
            t.exit_code
        ),
        // The shell's own code for a program it could not find: most often the test runner, not installed where the
        // app runs (backlog 0532).
        None if t.exit_code == 127 => format!(
            "The app's own tests could not start when `sv` ran them (exit 127, the shell's code for a program it \
             could not find): most often the test runner is not installed where the app runs. `sv preflight` says \
             whether the packages `install = true` installs include it. {what}{redacted}"
        ),
        None => format!(
            "The app's own tests failed when `sv` ran them (exit {}). {what}{redacted}",
            t.exit_code
        ),
    }
}

/// What the reports say above the findings in test or sample code.
pub const TEST_CODE_SECTION: &str = "Listed apart because they are in code that tests the app or \
     shows how to use it, not in the app itself: a folder or file named for tests, fixtures, or \
     examples, Rust code built only for its tests, or a folder stackvet.toml says is not the app; \
     or in a copy of another project's library kept in the app, such as jQuery in public/js, named \
     beside each; or only worth a look, from one of five Semgrep rules that were wrong 279 times in \
     280 when measured on real apps, or a file path built from a value StackVet did not see come from a \
     request, said beside each. They still count toward the requirements they \
     are about. Test code can hold a real key, sample code gets copied, an old copy of a library \
     carries that library's own problems, and one worth-a-look finding in 280 was real, so read each \
     one before deciding it does not matter.";

/// What the reports call the findings listed apart, as they are: in test or sample code, in copies
/// of other projects' libraries, only worth a look, or more than one of these. An app with only test
/// code apart reads as it always has.
pub fn apart_named(apart: &[&sv_check::Finding]) -> Said {
    let tests = apart.iter().any(|f| f.in_test_code());
    let libraries = apart.iter().any(|f| f.bundled_library.is_some());
    let look = apart.iter().any(|f| {
        f.worth_a_look()
            || matches!(
                f.outranked,
                Some(
                    sv_check::finding::Outranked::CheckedWhileRunning { .. }
                        | sv_check::finding::Outranked::ListensInContainer
                )
            )
    });
    let not_held_to = apart
        .iter()
        .any(|f| f.outranked == Some(sv_check::finding::Outranked::NotHeldTo));
    let other_framework = apart.iter().any(|f| {
        matches!(
            f.outranked,
            Some(sv_check::finding::Outranked::OtherFramework { .. })
        )
    });
    let ids_only = apart.iter().any(|f| {
        matches!(
            f.outranked,
            Some(sv_check::finding::Outranked::LogsOnlyIds { .. })
        )
    });
    let other_language = apart.iter().any(|f| {
        matches!(
            f.outranked,
            Some(sv_check::finding::Outranked::OtherLanguage { .. })
        )
    });
    let mut kinds: Vec<&'static str> = Vec::new();
    if tests || !(libraries || look || not_held_to || other_framework || ids_only || other_language)
    {
        kinds.push("in test or sample code");
    }
    if libraries {
        kinds.push(if kinds.is_empty() {
            "in copies of other projects' libraries kept in the app"
        } else {
            "in copies of other projects' libraries"
        });
    }
    if look {
        kinds.push("only worth a look");
    }
    if not_held_to {
        kinds.push("about requirements this app is not held to");
    }
    if other_framework {
        kinds.push("from rules written for a framework this app does not use");
    }
    if ids_only {
        kinds.push("log lines that log only ids");
    }
    if other_language {
        kinds.push("from rules written for another language than the file's");
    }
    let mut said = Said::default();
    for (n, kind) in kinds.iter().enumerate() {
        if n > 0 {
            let last = n + 1 == kinds.len();
            said.push(Part::Ours(if last { ", or " } else { ", " }));
        }
        said.push(Part::Ours(kind));
    }
    said
}

/// The findings in the app itself, then those in test or sample code, each in the report's order.
/// Every report lists the two apart, the app's first: on `sv`'s own code, three findings in four
/// were in its tests, and mixed together they buried the rest. Both still count toward the
/// requirements they are about; this changes where a finding is listed, never whether it counts.
pub fn app_then_tests(report: &Report) -> (Vec<&sv_check::Finding>, Vec<&sv_check::Finding>) {
    report.findings.iter().partition(|f| !f.apart())
}

/// The app's own findings split into the things to fix and the notes worth knowing (ADR-110, Later). A note is an
/// `Info` finding: it says something about how the app is built and asks for nothing, so it is never counted, named,
/// or advised on as a thing to fix. The order within each is kept.
pub fn fix_then_notes(
    app: Vec<&sv_check::Finding>,
) -> (Vec<&sv_check::Finding>, Vec<&sv_check::Finding>) {
    app.into_iter().partition(|f| !is_note(f))
}

/// An information note in the app's own code: worth knowing, never a thing to fix (ADR-110, Later). One listed apart
/// (in test code, a bundled library) keeps its place in that section.
pub fn is_note(f: &sv_check::Finding) -> bool {
    f.severity == sv_check::Severity::Info && !f.apart()
}

/// Where the reports list a finding, for a program reading `report.json` (ADR-193): among the things to fix, among the
/// notes worth knowing, or apart, as what is in test code is.
pub fn listed(f: &sv_check::Finding) -> &'static str {
    if f.apart() {
        "apart"
    } else if is_note(f) {
        "note"
    } else {
        "to-fix"
    }
}

/// One outside tool's run, as the "Outside tools" section shows it (backlog 0379).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    /// The tool, by its name, with the program that stood in for it when one did.
    pub name: String,
    /// Whether it ran, and why not when it did not, in a sentence.
    pub what: String,
    /// The version it answered, when it ran.
    pub version: Option<String>,
    /// The findings in this report that are its own, those listed under a worse one on their line among them.
    pub found: usize,
    /// The findings of `sv`'s own, or another tool's, that it reported too: the same problem on the same line.
    pub agreed: usize,
    /// How long it took, when it ran.
    pub took: Option<String>,
}

/// Every outside tool `sv` knows, in the order it knows them, with what each did this run (backlog 0379). Empty when
/// the report names none.
pub fn outside_tools(report: &Report) -> Vec<ToolRow> {
    report
        .examined
        .iter()
        .filter_map(|e| {
            let name = e.outside_tool.as_ref()?;
            let ran = matches!(e.state, ExaminedState::Ran | ExaminedState::Partly);
            let why = e.why.clone().unwrap_or_default();
            let what = match e.state {
                ExaminedState::Ran => match &e.stand_in {
                    Some(stood) => format!("Ran. {stood}"),
                    None => "Ran.".to_owned(),
                },
                ExaminedState::Partly => format!("Ran on part of the app: {why}"),
                ExaminedState::NotRun => format!("Did not run: {why}"),
                ExaminedState::NothingToExamine => format!("Nothing for it to read: {why}"),
            };
            let tool = e.tool.as_ref();
            let what = match tool.filter(|t| ran && !t.rules.is_empty()) {
                Some(t) => format!("{what} {}", rules_read(&t.rules)),
                None => what,
            };
            Some(ToolRow {
                name: match tool {
                    Some(t) if ran && !t.program.is_empty() && &t.program != name => {
                        format!("{name} ({} in its place)", t.program)
                    }
                    _ => name.clone(),
                },
                what,
                version: tool.filter(|_| ran).and_then(|t| t.version.clone()),
                found: each_problem(&report.findings)
                    .filter(|f| f.rule_id.starts_with(&e.rules))
                    .count(),
                // Two of a tool's own rules on one problem are not another check agreeing with it.
                agreed: each_problem(&report.findings)
                    .filter(|f| !f.rule_id.starts_with(&e.rules))
                    .filter(|f| f.also_reported_by.iter().any(|r| r.starts_with(&e.rules)))
                    .count(),
                took: tool
                    .filter(|_| ran)
                    .map(|t| format!("{:.1} s", t.took_ms as f64 / 1000.0)),
            })
        })
        .collect()
}

/// Every problem by itself: each finding, and after it the others gathered under it because they are on its line
/// (`one_per_line`).
fn each_problem(findings: &[sv_check::Finding]) -> impl Iterator<Item = &sv_check::Finding> {
    findings
        .iter()
        .flat_map(|f| std::iter::once(f).chain(&f.also_on_this_line))
}

/// What a tool given its rules as files read them from (ADR-182): an old file of rules knows nothing newer than itself.
fn rules_read(rules: &[sv_check::adapters::rules_folder::RulesRead]) -> String {
    let each: Vec<String> = rules
        .iter()
        .map(|r| match &r.changed {
            Some(day) => format!("`{}` (last changed {day})", r.file),
            None => format!("`{}`", r.file),
        })
        .collect();
    format!(
        "Its rules were read from files downloaded beforehand: {}.",
        each.join(", ")
    )
}

/// "Found by Bandit, rule `B613`." for a finding an outside tool raised, by the tool's name and its own rule id; `None`
/// for `sv`'s own (backlog 0379). The longest matching entry decides, as it does for `Examined`.
/// The words of the link to an outside tool's own page about its rule (backlog 0378).
pub const RULE_PAGE: &str = "The tool's own page about this rule";

pub fn found_by(report: &Report, f: &sv_check::Finding) -> Option<String> {
    let e = report
        .examined
        .iter()
        .filter(|e| e.outside_tool.is_some() && f.rule_id.starts_with(&e.rules))
        .max_by_key(|e| e.rules.len())?;
    let rule = &f.rule_id[e.rules.len()..];
    // With the version it answered, when it ran (backlog 0378, part 2): a rule's meaning can change between versions.
    let version = e
        .tool
        .as_ref()
        .and_then(|t| t.version.as_deref())
        .map(|v| format!(" ({v})"))
        .unwrap_or_default();
    Some(format!(
        "Found by {}{version}, rule `{rule}`.",
        e.outside_tool.as_deref().unwrap_or_default()
    ))
}

/// Whether no outside tool ran at all this time, as in a plain `sv report`: the section is then a sentence, not a
/// table of the same "did not run" (backlog 0379).
pub fn no_outside_tool_ran(rows: &[ToolRow]) -> bool {
    rows.iter().all(|r| r.version.is_none() && r.took.is_none())
}

/// What the "Outside tools" section says above its table.
pub const OUTSIDE_TOOLS_SECTION: &str = "The security tools each language already has, run beside StackVet's own \
     checks with every `sv report` at a terminal unless `--no-tools` is given. Their findings are among the things to fix above, each marked with the tool's \
     rule. A tool's finding on a line that holds a worse one is listed under that one, and counted here all the same. When \
     a tool found the very problem another check did, it is counted as agreeing instead.";

/// What the section of comments that tell a scanner to look away says first (backlog 0400).
pub const LOOK_AWAY_SECTION: &str = "Each of these comments in the app's code, or entries in a scanner's own ignore \
     file, tells a security scanner to skip a line or a warning. An AI coding tool asked to make a finding go away may \
     add one rather than fix the problem. Where a scanner StackVet runs can be told to look anyway, it is, so a finding \
     a comment tried to hide is still among the things to fix when the scanner found it. Nothing here counts toward \
     any requirement or credits anything. If you did not mean something to be hidden, take the comment out.";

/// The name of the bill of materials beside the report (backlog 0382).
pub const SBOM_FILE: &str = "sbom.cdx.json";

/// The app's software bill of materials, written beside the report as CycloneDX JSON (backlog 0382).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SbomFile {
    /// The document, as `sv sbom` prints it.
    pub json: String,
    /// How many packages it lists.
    pub components: usize,
    /// Whether every package manifest and lockfile was read.
    pub complete: bool,
    /// The package lists that could not be read, and the packages listed at the version asked for rather than the
    /// one installed, for want of a lockfile: why it is not complete, said as it is (backlog 0579).
    pub unread_lists: usize,
    pub at_asked_versions: usize,
}

/// Why `sbom.cdx.json` holds no packages when the report was made without a bill of materials, in the file and on the
/// page alike (backlog 0449).
pub const SBOM_NOT_MADE: &str = "no bill of materials was made with this report, so this file lists no packages and \
     says nothing about which ones the app ships";

/// `sbom.cdx.json`: the bill of materials, as `sv sbom` prints it (backlog 0382). For a report made without one, an
/// empty CycloneDX document that says so where `sv sbom` puts its caveats: not complete, and why (backlog 0449). An
/// empty list alone would read as an app that ships nothing.
pub fn sbom_document(report: &Report) -> String {
    match &report.sbom {
        Some(s) => s.json.clone(),
        None => {
            let document = serde_json::json!({
                "bomFormat": "CycloneDX",
                "specVersion": "1.5",
                "version": 1,
                "metadata": {
                    "tools": [{"vendor": "StackVet", "name": "sv"}],
                    "properties": [
                        {"name": "securevibe:complete", "value": "false"},
                        {"name": "securevibe:not-made", "value": SBOM_NOT_MADE},
                    ],
                },
                "components": [],
            });
            format!(
                "{}\n",
                serde_json::to_string_pretty(&document).unwrap_or_default()
            )
        }
    }
}

/// The name of the findings as SARIF beside the report.
pub const SARIF_FILE: &str = "stackvet.sarif";

/// The line near the top of the report saying what the SARIF file beside it is, and what it holds (backlog 0408): its
/// name reads to a person as "problems with the app" even when it holds none, so the page says how many findings it
/// holds and how many notes on what was not examined, counted from the file itself.
/// The line naming `report.pdf` beside the report (ADR-116): the same report as one file, and the paper it is on.
pub fn pdf_line(report: &Report) -> String {
    format!(
        "{} beside this report is the same report as one file to read or print, on {} paper{}.",
        pdf::FILE,
        report.paper.name(),
        match report.paper {
            pdf::Paper::Letter =>
                " (`report-paper = \"a4\"` under `[app]` in stackvet.toml makes it A4)",
            pdf::Paper::A4 => ", as stackvet.toml asks",
        }
    )
}

pub fn sarif_line(report: &Report) -> String {
    let document: serde_json::Value =
        serde_json::from_str(&crate::sarif::render(report)).unwrap_or_default();
    let run = &document["runs"][0];
    let findings = run["results"].as_array().map_or(0, Vec::len);
    let notes = run["invocations"][0]["toolExecutionNotifications"]
        .as_array()
        .map_or(0, Vec::len);
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "{SARIF_FILE} beside this report is for code editors and GitHub's code scanning, not for reading: it holds {}, \
         and {} on what was not examined.",
        plural(findings, "finding", "findings"),
        plural(notes, "note", "notes"),
    )
}

/// The line near the top of the report naming the bill of materials beside it (backlog 0382): how many packages it
/// lists, and whether it is complete. Without one, the file is still written, so the line says it holds no bill
/// (backlog 0449).
pub fn sbom_line(report: &Report) -> String {
    let Some(s) = report.sbom.as_ref() else {
        return format!(
            "{SBOM_FILE} beside this report holds no software bill of materials: {SBOM_NOT_MADE}."
        );
    };
    if s.components == 0 && s.complete {
        // An app on its language's own library alone: "0 packages, from every package list the app has" read as if it
        // had lists that were empty, when most often it has none.
        return format!(
            "The app's software bill of materials is in {SBOM_FILE} beside this report. It lists no packages: the app \
             declares none, in a package list or a lockfile."
        );
    }
    format!(
        "The app's software bill of materials, every package it ships, is in {SBOM_FILE} beside this report: {} \
         package{}, {}.",
        s.components,
        if s.components == 1 { "" } else { "s" },
        if s.complete {
            "from every package list and lockfile the app has".to_owned()
        } else {
            incomplete_because(s)
        }
    )
}

/// Why the bill of materials is not complete, as it is: a list that could not be read, packages listed at the
/// version asked for because no lockfile says which is installed, or both (backlog 0579). A lockfile missing is not
/// a list unread, and the line said so for both until then.
fn incomplete_because(s: &SbomFile) -> String {
    let unread = (s.unread_lists > 0).then(|| {
        format!(
            "{} of the app's package lists could not be read, and the report says which",
            if s.unread_lists == 1 { "one" } else { "some" }
        )
    });
    let asked = (s.at_asked_versions > 0).then(|| {
        format!(
            "{} {} listed at the version asked for, since no lockfile says which version is installed",
            s.at_asked_versions,
            if s.at_asked_versions == 1 { "is" } else { "are" }
        )
    });
    match (unread, asked) {
        (Some(u), Some(a)) => format!("not complete: {u}, and {a}"),
        (Some(u), None) => format!("not complete: {u}"),
        (None, Some(a)) => format!("not complete: {a}"),
        (None, None) => "not complete".to_owned(),
    }
}

/// The lines of the app's code a finding is on, with the one before and after, as `sv` kept them redacted (backlog
/// 0378, part 2); `None` for a finding that is not on a line of code, or whose file could not be read.
pub fn code_of<'a>(report: &'a Report, f: &sv_check::Finding) -> Option<&'a [(usize, String)]> {
    report
        .code_lines
        .get(&(f.location.file.clone(), f.location.line))
        .map(Vec::as_slice)
        .filter(|lines| !lines.is_empty())
}

/// How many of a finding's exchanges "What StackVet saw" quotes before it counts the rest.
pub const SAW_SHOWN: usize = 3;

/// How much of a reply's visible text "What StackVet saw" quotes.
const SAW_CHARS: usize = 140;

/// What a finding rests on, from what `sv` kept of the running app (`seen.json`), a line each (backlog 0378): the
/// request and what came back for an exchange, what the container was doing for a reading. At most `SAW_SHOWN`, then
/// how many more, then where all of them are. Empty when the finding names nothing that was kept.
///
/// Only a reply's visible words are quoted, never its markup: a hidden field's value, where a form's token lives, is
/// an attribute, so it cannot reach the report this way, and the record itself is redacted when it is made.
pub fn what_was_seen(report: &Report, f: &sv_check::Finding) -> Vec<String> {
    let Some(seen) = &report.seen else {
        return Vec::new();
    };
    let lines: Vec<String> = f
        .evidence
        .iter()
        .filter_map(|id| {
            if let Some(e) = seen
                .exchanges
                .iter()
                .chain(&seen.signed_in)
                .find(|e| &e.id == id)
            {
                return Some(exchange_line(e));
            }
            seen.liveness.iter().find(|r| &r.id == id).map(reading_line)
        })
        .collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let more = lines.len().saturating_sub(SAW_SHOWN);
    let mut out: Vec<String> = lines.into_iter().take(SAW_SHOWN).collect();
    out.push(match more {
        0 => format!("Each is in full in {}, beside this report.", seen::FILE),
        1 => format!(
            "And 1 more like them. All are in full in {}, beside this report.",
            seen::FILE
        ),
        n => format!(
            "And {n} more like them. All are in full in {}, beside this report.",
            seen::FILE
        ),
    });
    out
}

fn exchange_line(e: &seen::Exchange) -> String {
    let to = if (300..400).contains(&e.status) {
        e.headers
            .iter()
            .find(|(name, _)| name == "location")
            .map(|(_, at)| format!(", sending the browser to {at}"))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let words = sv_check::text::visible_words(&e.body);
    let said = if words.is_empty() {
        String::new()
    } else if words.chars().count() > SAW_CHARS {
        let head: String = words.chars().take(SAW_CHARS).collect();
        format!(": \"{}…\"", head.trim_end())
    } else {
        format!(": \"{words}\"")
    };
    match &e.prompt {
        // What `sv` asked, as it was sent and with what a reader cannot see written out, so an injection is read as
        // text (backlog 0623).
        Some(prompt) => format!(
            "StackVet sent \"{}\" to {} {}, which answered {}{to}{said}",
            sv_check::text::invisible_written_out(prompt),
            e.method,
            e.path,
            e.status
        ),
        None => format!("{} {} answered {}{to}{said}", e.method, e.path, e.status),
    }
}

fn reading_line(r: &seen::Reading) -> String {
    let mut state = if r.status.is_empty() {
        "could not be read".to_owned()
    } else {
        format!("was {}", r.status)
    };
    if r.restarts > 0 {
        state.push_str(&format!(
            ", restarted {} time{}",
            r.restarts,
            if r.restarts == 1 { "" } else { "s" }
        ));
    }
    if r.out_of_memory {
        state.push_str(", out of memory");
    }
    if let Some(why) = &r.not_asked {
        return format!(
            "The app's container, {}: it {state}, and its health path could not be asked: {why}",
            r.after
        );
    }
    format!(
        "The app's container, {}: it {state}, and {} its health path{}",
        r.after,
        if r.answered || r.answered_with.is_some() {
            "answered"
        } else {
            "did not answer"
        },
        r.answered_with.map_or(String::new(), |status| format!(
            " with {status}, not a page"
        ))
    )
}

#[cfg(test)]
mod listens_in_container_tests;
#[cfg(test)]
mod read_only_tests;
#[cfg(test)]
mod what_was_seen_tests;

/// What the reports say above the notes worth knowing.
pub const NOTES_SECTION: &str = "Not things to fix. Each says something about how the app is built that is worth \
     knowing, and asks for nothing unless you decide it matters; if you do, its \"What to do\" says how.";

#[cfg(test)]
#[path = "low_groups_tests.rs"]
mod low_groups_tests;

/// The file beside the report that holds every low-severity finding in full (ADR-095).
pub const LOW_FINDINGS_FILE: &str = "low-findings.md";

/// Whether a finding is shown grouped by rule rather than in full: low severity, not about a key, and in the app's own
/// list, not one of those listed apart (test code, a bundled library, worth a look, outranked) (ADR-095).
pub fn is_grouped_low(f: &sv_check::Finding) -> bool {
    f.severity == sv_check::Severity::Low && !about_a_secret(f) && !f.apart()
}

/// One rule's low-severity findings, as the reports show them in one line (ADR-095).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowGroup {
    pub rule: String,
    pub count: usize,
    /// The files it fired in, each once, in order.
    pub files: Vec<String>,
    /// How many of them the baseline holds: they were there before (`baseline_note`).
    pub in_baseline: usize,
}

/// Whether a finding is about a key or password. Those are never grouped, whatever their severity: the note on each
/// says whether it reads like a real key, and a line per rule would hide it (ADR-095).
fn about_a_secret(f: &sv_check::Finding) -> bool {
    f.secret.is_some()
        || f.rule_id.starts_with("secrets.")
        || f.also_reported_by.iter().any(|r| r.starts_with("secrets."))
}

/// Splits out the low-severity findings and groups them by rule, most first, then by rule name; the rest are
/// returned as they were, in their order (ADR-095). Nothing is dropped: every low one is in a group, and in full in
/// `LOW_FINDINGS_FILE`.
pub fn split_low<'a>(
    report: &Report,
    findings: Vec<&'a sv_check::Finding>,
) -> (Vec<&'a sv_check::Finding>, Vec<LowGroup>) {
    let (low, rest): (Vec<_>, Vec<_>) = findings.into_iter().partition(|f| is_grouped_low(f));
    let mut groups: Vec<LowGroup> = Vec::new();
    for f in low {
        match groups.iter_mut().find(|g| g.rule == f.rule_id) {
            Some(g) => {
                g.count += 1;
                g.in_baseline += usize::from(report.in_baseline(f));
                if !g.files.contains(&f.location.file) {
                    g.files.push(f.location.file.clone());
                }
            }
            None => groups.push(LowGroup {
                rule: f.rule_id.clone(),
                count: 1,
                files: vec![f.location.file.clone()],
                in_baseline: usize::from(report.in_baseline(f)),
            }),
        }
    }
    for g in &mut groups {
        g.files.sort();
    }
    groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.rule.cmp(&b.rule)));
    (rest, groups)
}

/// What the reports say beside a finding, besides the finding itself: how sure `sv` is, whether it
/// is in test code, and which other tools reported the same thing. One wording for every report, so
/// the owner and the AI coding tool read the same caution. None of it lowers or hides the finding.
pub fn finding_notes(f: &sv_check::Finding) -> Vec<String> {
    finding_notes_said(f).iter().map(Said::to_string).collect()
}

/// The same, each in the pieces it is made of, for an AI coding tool's answer (backlog 0924): the names the app's code
/// logs, the library a comment in the app's file says it is a copy of, the title and the fix of another finding on the
/// line, and an outside tool's rule are not `sv`'s words.
pub fn finding_notes_said(f: &sv_check::Finding) -> Vec<Said> {
    use sv_check::finding::Outranked;
    let rule = |id: &str| Part::Rule(id.to_owned());
    let shipped = |text: &str| Part::Shipped(text.to_owned());
    let mut notes = vec![said![match f.certainty() {
        "confirmed" => "How sure: confirmed.",
        "likely" => "How sure: likely. Rules like this one are usually right, not always.",
        _ =>
            "How sure: possible. Rules like this one often misfire, so read the code before \
              changing anything; if it is not a problem, it is a false alarm and the code can stay.",
    }]];
    if f.in_test_code() {
        notes.push(said![
            "In test or sample code, not the app itself. It still counts: test code can hold a \
             real key, and sample code gets copied."
        ]);
    }
    match &f.outranked {
        Some(Outranked::CheckedWhileRunning { check }) => notes.push(said![
            "Worth a look: an outside tool's finding about what `sv`'s own check of the running app (",
            shipped(check),
            ") verified in this run, so it is listed apart and does not count against it. Read \
             the code before changing anything; if it is not a problem, it is a false alarm.",
        ]),
        Some(Outranked::NotHeldTo) => notes.push(said![
            "About a requirement this app is not held to (above its level, or not applying to it), \
             so it is listed apart and decides nothing in the tables. Change the code for it only \
             if you mean to meet that requirement too."
        ]),
        Some(Outranked::OtherFramework { framework }) => notes.push(said![
            "From a rule written for ",
            shipped(framework),
            ", and this app's package lists do not name ",
            shipped(framework),
            ", so it is listed apart and decides nothing in the tables. If the app does use ",
            shipped(framework),
            ", add it to its package list and run `sv` again.",
        ]),
        Some(Outranked::OtherLanguage { languages }) => {
            let mut note = said!["From a rule written for "];
            say_and(&mut note, languages.iter().map(|l| vec![language_name(l)]));
            note.push(Part::Ours(
                ", in a file of another language, so it is listed apart and decides nothing \
                 in the tables. The rule matches its text wherever it is, a comment included.",
            ));
            notes.push(note);
        }
        Some(Outranked::ListensInContainer) => notes.push(said![
            "Worth a look: stackvet.toml runs this app in a container, where it must listen on every address to be \
             reached, as `sv preflight` says, so it is listed apart from the things to fix. It still counts. Outside a \
             container the same line puts the app on the local network: run it there behind a firewall, or listen \
             on 127.0.0.1 when it is not in a container."
        ]),
        Some(Outranked::LogsOnlyIds { names }) => {
            let mut note = said![
                "The rule fires when a log message mentions a password, token, secret, or key, whatever is logged. \
                 `sv` read the line: it logs only ",
            ];
            let quoted = |name: &String| vec!["`".into(), name.clone().into(), "`".into()];
            say_and(&mut note, names.iter().map(quoted));
            note.add(said![
                if names.len() == 1 {
                    ", which is an id"
                } else {
                    ", which are each an id"
                },
                ", and nothing named for a secret, so it is listed \
                 apart and decides nothing in the tables. If one of those does hold a secret, it is a real finding: \
                 take it out of the log.",
            ]);
            notes.push(note);
        }
        None => {}
    }
    if f.worth_a_look() && f.path_not_from_request() {
        notes.push(said![
            "Worth a look: the path is built from a value, and StackVet did not see it come from a request's input in \
             the same function, so it is listed apart from the things to fix. It still counts. Read where the value \
             comes from: if a person outside can choose it, through a helper, a stored value, or a file, this is a \
             thing to fix; if it is the app's own, it is a false alarm and the code can stay."
        ]);
    } else if f.worth_a_look() {
        notes.push(said![
            "Worth a look: the rule that found it was wrong 279 times in 280 when measured on real \
             apps, so it is listed apart. It still counts, and the one in 280 was real, so read the \
             code; if it is not a problem, it is a false alarm and the code can stay."
        ]);
    }
    if let Some(library) = &f.bundled_library {
        notes.push(said![
            "In a copy of ",
            library.clone(),
            " kept in the app, not the app's own code. It still counts: an old \
             copy carries that library's own problems. The fix is a newer copy, or loading it from its \
             package, never an edit to the copy.",
        ]);
    }
    if !f.fingerprint.is_empty() {
        let live = f
            .fingerprint
            .starts_with(sv_check::review::LIVE_FINGERPRINT);
        notes.push(said![
            "Fingerprint: `",
            Part::Fingerprint(f.fingerprint.clone()),
            "`. A person who has looked and found it a false alarm, or a risk to \
             live with for now, can set it aside under `[[finding-review]]` in stackvet.toml.",
            if live {
                " `cv live` reads that file only with `--app <folder>`."
            } else {
                ""
            },
        ]);
    }
    for other in &f.also_on_this_line {
        // `sv`'s own words for each other problem on the line; an outside tool's rule is named
        // instead of quoted, since its text can carry the value it found.
        let own = sv_check::finding::is_svs_own(&other.rule_id);
        let mut note = said![
            "Also on this line, a problem of its own: `",
            rule(&other.rule_id),
            "`, ",
            other.severity.name(),
            " and ",
            other.certainty(),
        ];
        if own {
            note.add(said![": ", other.title.clone()]);
        }
        for (n, id) in other.requirement_ids.iter().enumerate() {
            note.add(said![if n > 0 { ", " } else { ", about " }, shipped(id)]);
        }
        note.push(Part::Ours("."));
        if own && !other.fix.is_empty() {
            note.add(said![" Fix: ", other.fix.clone()]);
        }
        note.add(said![
            " Fingerprint: `",
            Part::Fingerprint(other.fingerprint.clone()),
            "`, to set it aside on its own.",
        ]);
        notes.push(note);
    }
    if !f.also_reported_by.is_empty() {
        let mut note = said!["Also reported by: "];
        for (n, id) in f.also_reported_by.iter().enumerate() {
            note.add(said![if n > 0 { ", `" } else { "`" }, rule(id), "`"]);
        }
        note.push(Part::Ours(
            ". One problem, found more than once, so it is listed once.",
        ));
        notes.push(note);
    }
    notes
}

/// The older report a run was compared with, and which of its findings that report holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BaselineNote {
    /// The folder, as it was given.
    pub folder: String,
    /// The fingerprints of this run's findings that the baseline holds.
    pub held: Vec<String>,
}

/// A language as a person writes it, from `sv`'s name for it (`javascript` is JavaScript).
fn language_name(language: &str) -> Part {
    Part::Ours(match language {
        "javascript" => "JavaScript",
        "typescript" => "TypeScript",
        "csharp" => "C#",
        "cpp" => "C++",
        "php" => "PHP",
        "html" => "HTML",
        other => return Part::App(other[..1].to_uppercase() + &other[1..]),
    })
}

/// "a", "a and b", "a, b, and c".
fn list_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// Adds the same to a sentence that is kept, each item a few pieces.
fn say_and(said: &mut Said, items: impl ExactSizeIterator<Item = Vec<Part>>) {
    let count = items.len();
    for (n, item) in items.enumerate() {
        said.push(Part::Ours(match (n, count) {
            (0, _) => "",
            (1, 2) => " and ",
            _ if n + 1 == count => ", and ",
            _ => ", ",
        }));
        item.into_iter().for_each(|part| said.push(part));
    }
}

/// How long one part of a run took: a stage, or an outside tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Timing {
    pub what: String,
    pub took_ms: u64,
}

/// "The slowest parts of this run: …", naming the five that took longest, for the top of a page, or
/// `None` when the report has no timings.
pub fn slowest_line(report: &Report) -> Option<String> {
    slowest_of(&report.timings)
}

/// `slowest_line`, from the timings alone.
fn slowest_of(timings: &[Timing]) -> Option<String> {
    let mut slowest: Vec<&Timing> = timings
        .iter()
        .filter(|t| !t.what.starts_with(REQUEST_TIMING) && !t.what.starts_with(CHECK_TIMING))
        .collect();
    slowest.sort_by_key(|a| std::cmp::Reverse(a.took_ms));
    let named: Vec<String> = slowest
        .iter()
        .take(5)
        .map(|t| format!("{} ({:.1} s)", t.what, t.took_ms as f64 / 1000.0))
        .collect();
    if named.is_empty() {
        return None;
    }
    let total: u64 = timings
        .iter()
        .filter(|t| {
            !t.what.starts_with(TOOL_TIMING)
                && !t.what.starts_with(SUITE_TIMING)
                && !t.what.starts_with(REQUEST_TIMING)
                && !t.what.starts_with(CHECK_TIMING)
        })
        .map(|t| t.took_ms)
        .sum();
    let mut line = format!(
        "This run took {:.1} s. The slowest parts: {}.",
        total as f64 / 1000.0,
        named.join(", ")
    );
    // Inside the suites (backlog 0526): the checks and the waiting for a limiter that took a second or more, the
    // longest three, so a slow suite says where its time went.
    let mut inside: Vec<&Timing> = timings
        .iter()
        .filter(|t| t.what.starts_with(CHECK_TIMING) && t.took_ms >= 1000)
        .collect();
    inside.sort_by_key(|a| std::cmp::Reverse(a.took_ms));
    if !inside.is_empty() {
        let named: Vec<String> = inside
            .iter()
            .take(3)
            .map(|t| {
                format!(
                    "{} ({:.1} s)",
                    &t.what[CHECK_TIMING.len()..],
                    t.took_ms as f64 / 1000.0
                )
            })
            .collect();
        line.push_str(&format!(" Inside them, the longest: {}.", named.join(", ")));
    }
    Some(line)
}

/// How an outside tool's timing is named, so the total counts each moment once: a tool runs
/// inside its stage, whose time already holds it.
pub const TOOL_TIMING: &str = "the outside tool ";

/// How a suite of questions to the running app is named in the timings, for the same reason: it
/// runs inside the stage that runs the app (backlog 226, part 2, item 13).
pub const SUITE_TIMING: &str = "the running app, ";

/// How one request to the running app is named in the timings (backlog 226, part 2, item 13). It
/// runs inside its suite, so it is counted in no total, and it is left out of the slowest parts,
/// which would otherwise name a request beside the suite that holds it.
pub const REQUEST_TIMING: &str = "the request ";

/// How a check inside a suite, or the suite's waiting for the app's limit on requests, is named in the timings
/// (backlog 0526). Inside its suite, so counted in no total and not among the slowest parts; named after them, so a
/// slow check, or a limiter waited out, is told from a slow app.
pub const CHECK_TIMING: &str = "inside the suites, ";

impl Report {
    /// Whether the baseline holds `f`. Always false without a baseline.
    pub fn in_baseline(&self, f: &sv_check::Finding) -> bool {
        self.baseline
            .as_ref()
            .is_some_and(|b| !f.fingerprint.is_empty() && b.held.contains(&f.fingerprint))
    }
}

/// The line beside a finding the baseline holds. `None` for any other, and without a baseline.
pub fn baseline_note(report: &Report, f: &sv_check::Finding) -> Option<String> {
    let b = report.baseline.as_ref()?;
    report.in_baseline(f).then(|| {
        format!(
            "Also in the baseline ({}): it was there before. It still counts and still needs \
             attention; only `--fail-on` leaves it out.",
            b.folder
        )
    })
}

/// One line saying what the baseline changed, for the top of the report. `None` without one.
pub fn baseline_line(report: &Report) -> Option<String> {
    let b = report.baseline.as_ref()?;
    let held = report
        .findings
        .iter()
        .filter(|f| report.in_baseline(f))
        .count();
    let new = report.findings.len() - held;
    Some(format!(
        "Compared with the baseline in {}: {new} finding{} new since then, {held} already there. \
         Every finding is listed and counted below either way.",
        b.folder,
        if new == 1 { " is" } else { "s are" }
    ))
}

#[cfg(test)]
mod mark_tests;
#[cfg(test)]
#[path = "next_step_tests.rs"]
mod next_step_tests;
/// The line beside a finding a person accepted as a risk: who, when, and why. `None` for any other.
#[cfg(test)]
#[path = "outside_sv_tests.rs"]
mod outside_sv_tests;
#[cfg(test)]
#[path = "outside_tools_counted_tests.rs"]
mod outside_tools_counted_tests;

#[cfg(test)]
#[path = "checklist_tests.rs"]
mod checklist_tests;

#[cfg(test)]
#[path = "token_audience_tests.rs"]
mod token_audience_tests;

#[cfg(test)]
#[path = "pages_tests.rs"]
mod pages_tests;

#[cfg(test)]
#[path = "tool_behavior_counted_tests.rs"]
mod tool_behavior_counted_tests;
#[cfg(test)]
#[path = "tool_behavior_tests.rs"]
mod tool_behavior_tests;

#[cfg(test)]
#[path = "prompt_shown_tests.rs"]
mod prompt_shown_tests;

#[cfg(test)]
#[path = "hook_tests.rs"]
mod hook_tests;

#[cfg(test)]
#[path = "hook_before_tests.rs"]
mod hook_before_tests;

#[cfg(test)]
#[path = "hook_claims_tests.rs"]
mod hook_claims_tests;

#[cfg(test)]
#[path = "hook_kinds_tests.rs"]
mod hook_kinds_tests;

#[cfg(test)]
#[path = "hook_cannot_tell_tests.rs"]
mod hook_cannot_tell_tests;
#[cfg(test)]
#[path = "hook_left_running_tests.rs"]
mod hook_left_running_tests;
#[cfg(test)]
#[path = "hook_no_end_tests.rs"]
mod hook_no_end_tests;

#[cfg(test)]
#[path = "hook_helper_tests.rs"]
mod hook_helper_tests;

#[cfg(test)]
#[path = "hook_disagree_tests.rs"]
mod hook_disagree_tests;

#[cfg(test)]
#[path = "hook_said_tests.rs"]
mod hook_said_tests;

#[cfg(test)]
#[path = "build_loop_tail_tests.rs"]
mod build_loop_tail_tests;

#[cfg(test)]
#[path = "outranked_in_part_tests.rs"]
mod outranked_in_part_tests;

#[cfg(test)]
#[path = "sbom_incomplete_line_tests.rs"]
mod sbom_incomplete_line_tests;
#[cfg(test)]
#[path = "sbom_not_made_tests.rs"]
mod sbom_not_made_tests;

#[cfg(test)]
#[path = "went_same_tests.rs"]
mod went_same_tests;

/// The next step for a finding no review answers for (ADR-098): fix it, or, if it is a false alarm, give it an entry and
/// confirm it with `sv review`; of a fetched project, weigh it. `None` for an accepted risk, which a person has answered already, and for a note worth
/// knowing, which asks for nothing.
pub fn next_step(report: &Report, f: &sv_check::Finding) -> Option<String> {
    // A note worth knowing asks for nothing, so it is not told to be fixed (ADR-110, Later).
    if is_note(f) {
        return None;
    }
    // Of a fetched project, fixing is the author's to do, and a review the reader wrote would speak only for their copy
    // (backlog 0676, part 2).
    if report.fetched.is_some() {
        return accepted_note(report, f).is_none().then(|| {
            "A risk to weigh, not yours to fix: read the code it names, and decide whether it matters for how you would \
             use the project. Fixing it is the project's author's to do."
                .to_owned()
        });
    }
    accepted_note(report, f).is_none().then(|| {
        "Fix it in the code and check again. If it is a false alarm, write a `[[finding-review]]` entry for it, \
         naming its rule, file and fingerprint, and confirm it with `sv review` in your own terminal; until then it \
         counts."
            .to_owned()
    })
}

pub fn accepted_note(report: &Report, f: &sv_check::Finding) -> Option<String> {
    accepted_among(&report.set_aside, f)
}

/// The same, among the findings any report of StackVet's says a person set aside (`cv`'s too: backlog 0903).
fn accepted_among(
    set_aside: &[sv_check::review::SetAside],
    f: &sv_check::Finding,
) -> Option<String> {
    set_aside
        .iter()
        .find(|s| {
            s.verdict == sv_check::review::ACCEPTED_RISK
                && s.finding.fingerprint == f.fingerprint
                && s.finding.rule_id == f.rule_id
        })
        .map(|s| {
            format!(
                "Known and accepted as a risk for now. {}: \"{}\". It still needs attention; the \
                 acceptance lapses after 90 days.",
                recorded(s, "accepted it"),
                s.why
            )
        })
}

/// Who recorded a finding set aside, and what the seal on it shows, as one sentence: "Recorded
/// through `sv review` on this computer: the owner set it aside as a false alarm on 2026-10-04".
fn recorded(s: &sv_check::review::SetAside, did: &str) -> String {
    let who = sv_check::review::who_said(&s.by);
    match &s.sealed {
        sv_check::seal::Sealed::Here => format!(
            "Recorded through `sv review` on this computer: {who} {did} on {}",
            s.on
        ),
        sv_check::seal::Sealed::Signed { key, from, lock } => format!(
            "Recorded through `sv review` and {}: {who} {did} on {}",
            sv_check::seal::signed_with(key, *from, *lock),
            s.on
        ),
    }
}

/// What `sv review`'s seal shows and does not, said once above the false alarms set aside.
pub const SEALED_WHY: &str = "`sv review` runs only in a terminal a person is typing in, and signs \
    what it records with a key kept outside the app's folder, so an entry the AI coding tool wrote \
    into the file does not count. A signature counts only where a list of trusted keys names its key \
    for this app, and each entry says which key and which list. It shows how an entry was recorded \
    and that it has not changed since; it cannot show who was at the keyboard, unless the key has a \
    passphrase, nor that a trusted key is yours, since whoever can change the list can add one. Read \
    each reason before relying on it.";

/// Why each false alarm carries a link, said once under the list.
pub const FALSE_ALARM_WHY: &str = "A false alarm set aside here is usually a rule that will misfire \
    in the next app too. Each link opens a report against the rule in sv's repository, with only the \
    rule's name filled in: it asks what kind of code matched and why it is fine, in words, and shows \
    your code only if you choose to. Reported rules get narrowed, with a test, instead of being set \
    aside app after app.";

/// What the AI coding tool is told about the links: offer them, never file one, never paste code.
pub const FALSE_ALARM_TOOL_NOTE: &str = "A false alarm is usually a rule that will misfire in the \
    next app too: offer the person the link beside each, which reports it against the rule with only \
    the rule's name filled in. Filing it is their choice, in public, so never file it yourself, and \
    never paste their code or a key into it.";

/// Where a false alarm is reported against its rule: the issue form in `sv`'s repository.
pub const FALSE_ALARM_FORM: &str =
    "https://github.com/abbyshade111/StackVet/issues/new?template=false_alarm.yml";

/// The issue form for a false alarm, with the rule's id and title filled in, the only two things
/// about it that are `sv`'s own and already public. Never the file, the line, the code, or the
/// owner's reason: the form asks for those in words, and the code only if the owner chooses.
pub fn false_alarm_issue_url(rule_id: &str, title: &str) -> String {
    fn encode(text: &str) -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    }
    // `title` is the issue's own title, which GitHub reads from the address; `rule` and `finding`
    // are the form's fields of those ids, which it fills in the same way.
    format!(
        "{FALSE_ALARM_FORM}&title={}&rule={}&finding={}",
        encode(&format!("False alarm: {rule_id}")),
        encode(rule_id),
        encode(title)
    )
}

/// The false alarms a person set aside, one line each, with the link that reports each against
/// its rule. A false alarm set aside in one app is usually a rule that will misfire in the next.
pub fn false_alarm_entries(report: &Report) -> Vec<(String, String)> {
    report
        .set_aside
        .iter()
        .filter(|s| s.verdict == sv_check::review::FALSE_ALARM)
        .zip(false_alarm_lines(report))
        .map(|(s, line)| {
            (
                line,
                false_alarm_issue_url(&s.finding.rule_id, &s.finding.title),
            )
        })
        .collect()
}

/// The false alarms a person set aside, one line each, for every report.
pub fn false_alarm_lines(report: &Report) -> Vec<String> {
    false_alarms_said(&report.set_aside)
}

/// The same, for any report of StackVet's that holds findings a person set aside (`cv`'s too: backlog 0903).
pub fn false_alarms_said(set_aside: &[sv_check::review::SetAside]) -> Vec<String> {
    set_aside
        .iter()
        .filter(|s| s.verdict == sv_check::review::FALSE_ALARM)
        .map(|s| {
            format!(
                "[{}] {} ({}, line {}; `{}`). {}: \"{}\"",
                s.finding.severity.name(),
                s.finding.title,
                s.finding.location.file,
                s.finding.location.line,
                s.finding.rule_id,
                recorded(s, "set it aside as a false alarm"),
                s.why
            )
        })
        .collect()
}

/// Everything the renderers need, gathered from the crates that produced it.
pub struct Inputs<'a> {
    pub app_name: &'a str,
    /// Whether stackvet.toml says the app will be on the internet, which is when the report lists
    /// what only its live site can answer (`live`).
    pub on_the_internet: bool,
    /// What the AI coding tool's own files in the folder let it do (ADR-049): its own section of
    /// the report, never counted toward the app's grade.
    pub ai_tool: sv_check::ai_tool::AiToolFiles,
    /// See `Report::look_away`.
    pub look_away: sv_check::look_away::LookAway,
    pub target_level: u8,
    pub generated: Option<String>,
    /// See `Report::sv`.
    pub made_by: MadeBy,
    pub run_note: Option<String>,
    /// One entry per thing the checks did while the app ran. See `Report::run_steps`.
    pub run_steps: Vec<String>,
    /// See `Report::test_output`.
    pub test_output: Option<sv_check::suite::FailingOutput>,
    /// See `Report::run_status`.
    pub run_status: Option<RunStatus>,
    /// The Appendix C requirements cited by the coding rules given to this app's AI coding tool.
    pub coding_rules_cited: BTreeSet<String>,
    pub frameworks: &'a Frameworks,
    pub buckets: &'a Buckets,
    pub claims: &'a [ResolvedClaim],
    pub findings: Vec<Finding>,
    /// What a person set aside, and the entries that did not count. See `Report::set_aside`.
    pub set_aside: Vec<sv_check::review::SetAside>,
    /// Test-code information, not counted. See `Report::test_information`.
    pub test_information: Vec<Finding>,
    pub reviews_not_counted: Vec<String>,
    /// Everything that ran, looked at what it needed to, and found nothing wrong.
    ///
    /// Every credit, whatever it rests on: a check of `sv`'s own, the app's tests, or a person's
    /// word (`sv_check::Tier`). Until 8 October 2026 a person's word came in four lists of its own,
    /// "because this is a person's written decision and everything in `verified` is a machine
    /// reading the app", and a credit landed in a tier by which list it was in. Each credit says
    /// now, and `status_of` reads it; folding a person's word into *checked* is still the one
    /// mistake the tiers exist to prevent, and is still impossible: nothing here changes a tier.
    pub verified: &'a [sv_check::Verified],
    /// What was not examined, and why — from every checker that knows it fell short.
    pub gaps: Vec<Gap>,
    /// Requirements no check can settle: design review, answered by a person. A satisfied check
    /// about one of these is supporting evidence, never "checked".
    pub manual_only: BTreeSet<String>,
    /// Requirement ids written into the app's test files, whether or not the tests ran.
    pub named_in_tests: BTreeSet<String>,
    /// Requirements an application's own tests cannot show: ones that ask for documentation, a
    /// deployment setting, or a development process. Left out of the tests to write, and counted.
    pub not_for_tests: BTreeSet<String>,
    /// The three catalogs of what a person can do about a requirement no check settles. Absent
    /// leaves the checklist out of the report.
    pub human: Option<(
        &'a sv_check::notes::Catalog,
        &'a sv_check::design::Questions,
        &'a sv_check::human::HumanChecks,
    )>,
    /// The threat rules, and what is known about the app's conditions, for the threat model. Either
    /// absent leaves the section out of the report and says why.
    pub threats: Option<(
        &'a threats::ThreatRules,
        &'a sv_frameworks::ConditionContext,
    )>,
}

/// Marks each finding the report lists apart for what it outranks or is outranked by (the owner's
/// decision of 6 October 2026; ADR-023, Later): one about requirements the app is not held to, and an
/// outside tool's finding whose applicable requirements `sv`'s own check of the running app verified in
/// the same run. A finding `sv` itself made, or that shares its line or its report with one, is never
/// outranked by `sv`'s run: `sv` does not overrule itself.
pub fn mark_outranked(
    findings: &mut [Finding],
    applicable: &[String],
    verified: &[sv_check::Verified],
    manual_only: &BTreeSet<String>,
) {
    use sv_check::finding::{Outranked, is_svs_own};
    // Set when the outside tools ran, from stackvet.toml's `[stack.run]` (backlog 0658): put back below on a finding
    // nothing else here sets apart, since being about a requirement not held to, or one checked while running, says more.
    let in_container: Vec<bool> = findings
        .iter()
        .map(|f| matches!(f.outranked, Some(Outranked::ListensInContainer)))
        .collect();
    for f in findings.iter_mut() {
        // Set when the outside tools ran, from the app's package lists, which are not here to read again.
        if matches!(
            f.outranked,
            Some(
                Outranked::OtherFramework { .. }
                    | Outranked::OtherLanguage { .. }
                    | Outranked::LogsOnlyIds { .. }
            )
        ) {
            continue;
        }
        f.outranked = None;
        let applies: Vec<&String> = f
            .requirement_ids
            .iter()
            .filter(|r| applicable.contains(r))
            .collect();
        if !f.requirement_ids.is_empty() && applies.is_empty() {
            f.outranked = Some(Outranked::NotHeldTo);
            continue;
        }
        let outside = !is_svs_own(&f.rule_id)
            && f.also_reported_by.iter().all(|r| !is_svs_own(r))
            && f.also_on_this_line.iter().all(|o| !is_svs_own(&o.rule_id));
        if !outside || applies.is_empty() {
            continue;
        }
        // Only a credit that verified the requirement whole: one in part rests, by its own words, on
        // one sample, and says nothing of the route or file the tool's finding is about (backlog 0303).
        let run_check = |r: &String| {
            verified.iter().find(|v| {
                v.check_id.starts_with("probe.")
                    && !v.in_part
                    && !manual_only.contains(r.as_str())
                    && v.requirement_ids.iter().any(|id| id == r)
            })
        };
        if applies.iter().all(|r| run_check(r).is_some()) {
            let check = run_check(applies[0])
                .map(|v| v.check_id.clone())
                .unwrap_or_default();
            f.outranked = Some(Outranked::CheckedWhileRunning { check });
        }
    }
    for (f, was) in findings.iter_mut().zip(in_container) {
        if was && f.outranked.is_none() {
            f.outranked = Some(Outranked::ListensInContainer);
        }
    }
}

/// What a requirement's evidence comes to, worst first. A finding beats every credit: one check
/// being happy says nothing about what another one found, and the report must never let the
/// happier of two answers hide the other. Then the credits by tier (`sv_check::Tier`), the strongest
/// that is there: a check of `sv`'s own (*checked*, or *checked in part* when every check behind it
/// tried only part of what the requirement asks, ADR-053), the app's own tests, a person's written
/// answer, a check by hand, the owner's `yes`, the tool's `yes`. A finding set aside as a false
/// alarm (`set_aside_here`) stops counting and says nothing for the requirement either: the rule saw
/// something there, and a person's word that it was wrong does not show the protection is in place,
/// so no check's clean run and no test can make it *checked* or *tested*; a person's word still can
/// be what it is.
pub fn status_of(
    has_findings: bool,
    set_aside_here: bool,
    credits: &[(sv_check::Tier, bool)],
) -> Status {
    use sv_check::Tier;
    let of = |tier: Tier| credits.iter().filter(move |(t, _)| *t == tier);
    if has_findings {
        Status::NeedsAttention
    } else if of(Tier::Checked).count() > 0 && !set_aside_here {
        if of(Tier::Checked).all(|(_, in_part)| *in_part) {
            Status::CheckedInPart
        } else {
            Status::Checked
        }
    } else if of(Tier::AppTested).count() > 0 && !set_aside_here {
        Status::AppTested
    } else if of(Tier::Documented).count() > 0 {
        Status::Documented
    } else if of(Tier::ByHand).count() > 0 {
        Status::ByHand
    } else if of(Tier::Attested).count() > 0 {
        Status::Attested
    } else if of(Tier::Stated).count() > 0 {
        Status::Stated
    } else {
        Status::NotVerified
    }
}

/// Where each requirement is named among `items`: for each id, the place of every item that names it, once each, in
/// the items' order.
fn about_each<'a, T>(
    items: &'a [T],
    ids: impl Fn(&'a T) -> &'a Vec<String>,
) -> HashMap<&'a str, Vec<usize>> {
    let mut about: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, item) in items.iter().enumerate() {
        for id in ids(item) {
            let places = about.entry(id.as_str()).or_default();
            if places.last() != Some(&at) {
                places.push(at);
            }
        }
    }
    about
}

/// The items `about_each` found naming `id`.
fn about<'a, T>(
    about: &'a HashMap<&str, Vec<usize>>,
    id: &str,
    items: &'a [T],
) -> impl Iterator<Item = &'a T> {
    about.get(id).into_iter().flatten().map(|&at| &items[at])
}

pub fn build(inputs: Inputs<'_>) -> Report {
    // A machine's reading of the app and a person's word, apart: the first is what the checks,
    // the counterparts, and the requirements set aside are read from; the second is read by tier.
    let (checks, by_word): (Vec<sv_check::Verified>, Vec<sv_check::Verified>) = inputs
        .verified
        .iter()
        .cloned()
        .partition(|v| v.tier.is_a_check());
    let checks = checks.as_slice();
    let mut inputs = inputs;
    mark_outranked(
        &mut inputs.findings,
        &inputs.buckets.applicable,
        checks,
        &inputs.manual_only,
    );
    let describe = |id: &str| {
        inputs
            .frameworks
            .requirements
            .get(id)
            .map(|r| (r.description.clone(), r.chapter_name.clone()))
            .unwrap_or_else(|| (String::new(), String::new()))
    };

    // The findings, checks and a person's word about each requirement, found once here rather than by a scan of
    // every one of them for each requirement (backlog 0367). Each list keeps its own order.
    let findings_about = about_each(&inputs.findings, |f| &f.requirement_ids);
    let checks_about = about_each(checks, |v| &v.requirement_ids);
    let word_about = about_each(&by_word, |v| &v.requirement_ids);

    let mut requirements = Vec::new();
    for id in &inputs.buckets.applicable {
        // A finding whose own text says it leaves the credit alone is shown beside the status, not
        // made into it (BACKLOG, family-hub item 6). Every other finding still decides it.
        let (findings, information): (Vec<&Finding>, Vec<&Finding>) =
            about(&findings_about, id, &inputs.findings).partition(|f| f.withholds_credit());
        let finding_fingerprints: Vec<String> =
            findings.iter().map(|f| f.fingerprint.clone()).collect();
        let findings: Vec<String> = findings.iter().map(|f| f.rule_id.clone()).collect();
        let mut information: Vec<String> = information.iter().map(|f| f.rule_id.clone()).collect();
        information.sort();
        information.dedup();
        // The app's own tests are kept apart from `sv`'s checks (ADR-050): written by the AI coding
        // tool, they are a tier of their own, never *checked*.
        let as_checked_by = |v: &sv_check::Verified| CheckedBy {
            check_id: v.check_id.clone(),
            scope: v.scope.clone(),
            in_part: v.in_part,
            whose: None,
            word: None,
        };
        let tested: Vec<CheckedBy> = about(&checks_about, id, checks)
            .filter(|v| v.tier == sv_check::Tier::AppTested)
            .map(as_checked_by)
            .collect();
        let satisfied: Vec<CheckedBy> = about(&checks_about, id, checks)
            .filter(|v| v.tier == sv_check::Tier::Checked)
            .map(as_checked_by)
            .collect();
        let (checked_by, mut supported_by) = if inputs.manual_only.contains(id) {
            (Vec::new(), satisfied)
        } else {
            (satisfied, Vec::new())
        };
        // A requirement a test cannot show (documentation, a deployment setting, a process, or one
        // only a person can settle) is never credited by a test that names it: supporting only.
        let tested_by = if inputs.manual_only.contains(id) || inputs.not_for_tests.contains(id) {
            supported_by.extend(tested);
            Vec::new()
        } else {
            tested
        };
        // Evidence about a requirement the crosswalk says asks the same thing. Supporting only,
        // whatever this requirement's class: it is evidence about the counterpart, and at most part
        // of what this one asks.
        let counterparts = inputs
            .frameworks
            .get(id)
            .map(|r| r.counterparts.as_slice())
            .unwrap_or_default();
        // Only the checks about a counterpart, in the checks' own order.
        let mut about_counterparts: Vec<usize> = counterparts
            .iter()
            .flat_map(|c| checks_about.get(c.as_str()).into_iter().flatten().copied())
            .collect();
        about_counterparts.sort_unstable();
        about_counterparts.dedup();
        for v in about_counterparts.into_iter().map(|i| &checks[i]) {
            for counterpart in counterparts {
                if v.requirement_ids.iter().any(|r| r == counterpart)
                    && !supported_by.iter().any(|c| c.check_id == v.check_id)
                    && !checked_by.iter().any(|c| c.check_id == v.check_id)
                    && !tested_by.iter().any(|c| c.check_id == v.check_id)
                {
                    supported_by.push(CheckedBy {
                        check_id: v.check_id.clone(),
                        scope: format!("{}, as evidence about {counterpart}", v.scope),
                        in_part: false,
                        whose: None,
                        word: None,
                    });
                }
            }
        }
        // A person's word about this requirement, by the tier each credit says it rests on.
        let word = |tiers: &[sv_check::Tier]| -> Vec<(sv_check::Tier, CheckedBy)> {
            about(&word_about, id, &by_word)
                .filter(|v| tiers.contains(&v.tier))
                .map(|v| {
                    (
                        v.tier,
                        CheckedBy {
                            check_id: v.check_id.clone(),
                            scope: v.scope.clone(),
                            in_part: false,
                            whose: Some(credit_from_whom(v.tier, &v.check_id)),
                            word: v.word.clone(),
                        },
                    )
                })
                .collect()
        };
        let by_hand: Vec<CheckedBy> = word(&[sv_check::Tier::ByHand])
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        let attested: Vec<(sv_check::Tier, CheckedBy)> =
            word(&[sv_check::Tier::Attested, sv_check::Tier::Stated]);
        let documented_by: Vec<CheckedBy> = word(&[sv_check::Tier::Documented])
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        // A finding set aside as a false alarm stops counting, and says nothing for the requirement
        // either (`status_of`). The exception is a finding that never withheld the credit: a
        // person's word that the test does match its requirement is the advice that finding gives,
        // and following it must not cost the credit the finding said it left alone.
        let set_aside_here = inputs.set_aside.iter().any(|s| {
            s.verdict == sv_check::review::FALSE_ALARM
                && s.finding.withholds_credit()
                && s.finding.requirement_ids.iter().any(|r| r == id)
        });
        let credits: Vec<(sv_check::Tier, bool)> = checked_by
            .iter()
            .map(|c| (sv_check::Tier::Checked, c.in_part))
            .chain(tested_by.iter().map(|_| (sv_check::Tier::AppTested, false)))
            .chain(
                documented_by
                    .iter()
                    .map(|_| (sv_check::Tier::Documented, false)),
            )
            .chain(by_hand.iter().map(|_| (sv_check::Tier::ByHand, false)))
            .chain(attested.iter().map(|(tier, _)| (*tier, false)))
            .collect();
        let status = status_of(!findings.is_empty(), set_aside_here, &credits);
        // Which false alarms set aside here kept a check or a test from counting, so the row can say
        // why it is not *checked* (backlog 226, part 2, item 17). Only when one did: a set-aside that
        // changed nothing is not a reason for anything.
        let withheld_by: Vec<String> = if findings.is_empty()
            && credits.iter().any(|(tier, _)| {
                matches!(tier, sv_check::Tier::Checked | sv_check::Tier::AppTested)
            }) {
            let mut rules: Vec<String> = inputs
                .set_aside
                .iter()
                .filter(|s| {
                    s.verdict == sv_check::review::FALSE_ALARM
                        && s.finding.withholds_credit()
                        && s.finding.requirement_ids.iter().any(|r| r == id)
                })
                .map(|s| s.finding.rule_id.clone())
                .collect();
            rules.sort();
            rules.dedup();
            rules
        } else {
            Vec::new()
        };
        let attested_by: Vec<CheckedBy> = attested.into_iter().map(|(_, c)| c).collect();
        let (description, chapter) = describe(id);
        requirements.push(RequirementLine {
            id: id.clone(),
            description,
            chapter,
            level: inputs
                .frameworks
                .requirements
                .get(id)
                .map(|r| r.level)
                .unwrap_or(0),
            status,
            findings,
            finding_fingerprints,
            information,
            checked_by,
            tested_by,
            supported_by,
            documented_by,
            attested_by,
            by_hand,
            withheld_by,
            whose_word: None,
        });
        let line = requirements.last_mut().expect("just pushed");
        line.whose_word = line.rests_on_whom();
    }
    requirements.sort_by(|a, b| a.status.cmp(&b.status).then_with(|| a.id.cmp(&b.id)));

    // What a test could still answer: nothing produced evidence, and a person is not the only one
    // who can. Design review is left out; a test cannot settle how a system was designed.
    let mut tests_to_write = Vec::new();
    let mut named_not_credited = Vec::new();
    let mut not_for_tests = 0;
    for line in &requirements {
        // Attested stays on this list beside not-verified, and that is the honest half of the tier.
        // An attestation is the owner's word that a control exists; a test naming the requirement is
        // how it would be shown. Letting the word retire the test is how "attested" would quietly
        // become "checked" without anyone deciding to make it so.
        if !matches!(
            line.status,
            Status::NotVerified | Status::Attested | Status::Stated | Status::ByHand
        ) {
            continue;
        }
        if inputs.manual_only.contains(&line.id) || inputs.not_for_tests.contains(&line.id) {
            not_for_tests += 1;
            continue;
        }
        if inputs.named_in_tests.contains(&line.id) {
            named_not_credited.push(line.id.clone());
            continue;
        }
        tests_to_write.push(TestToWrite {
            id: line.id.clone(),
            level: inputs.frameworks.get(&line.id).map_or(0, |r| r.level),
            description: line.description.clone(),
        });
    }
    let natural = |id: &str| -> Vec<u32> {
        id.split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    // ASVS before AISVS at the same level: the web application's own requirements first.
    let framework = |id: &str| u8::from(!id.starts_with('V'));
    tests_to_write.sort_by(|a, b| {
        a.level
            .cmp(&b.level)
            .then_with(|| framework(&a.id).cmp(&framework(&b.id)))
            .then_with(|| natural(&a.id).cmp(&natural(&b.id)))
    });

    let excluded: Vec<ExcludedRequirement> = inputs
        .buckets
        .not_applicable
        .iter()
        .map(|na| {
            let (description, chapter) = describe(&na.id);
            ExcludedRequirement {
                id: na.id.clone(),
                description,
                chapter,
                reason: na.reason.clone(),
                condition: na.condition.name().to_owned(),
                rests_on: match na.source {
                    Source::Claim => "claim",
                    Source::Derived => "derived",
                },
            }
        })
        .collect();

    let undecided: Vec<UndecidedRequirement> = inputs
        .buckets
        .not_assessed
        .iter()
        .map(|na| {
            let (description, chapter) = describe(&na.id);
            UndecidedRequirement {
                id: na.id.clone(),
                description,
                chapter,
                blocked_on: na
                    .blocked_on
                    .iter()
                    .map(|c| question_for(*c).to_owned())
                    .collect(),
            }
        })
        .collect();

    let claims = inputs.claims.iter().map(claim_line).collect();

    let counts = Counts {
        applicable: requirements.len(),
        needs_attention: count(&requirements, Status::NeedsAttention),
        checked: count(&requirements, Status::Checked),
        checked_in_part: count(&requirements, Status::CheckedInPart),
        app_tested: count(&requirements, Status::AppTested),
        documented: count(&requirements, Status::Documented),
        attested: count(&requirements, Status::Attested),
        stated: count(&requirements, Status::Stated),
        by_hand: count(&requirements, Status::ByHand),
        not_verified: count(&requirements, Status::NotVerified),
        not_applicable: excluded.len(),
        not_assessed: undecided.len(),
        out_of_level: inputs.buckets.out_of_level.len(),
        ai_process: 0,
    };

    // Anything a check pointed at that the buckets did not place under "applies".
    let mut out_of_scope = Vec::new();
    for finding in &inputs.findings {
        for requirement_id in &finding.requirement_ids {
            if inputs
                .buckets
                .applicable
                .iter()
                .any(|a| a == requirement_id)
            {
                continue;
            }
            out_of_scope.push(OutOfScopeFinding {
                rule_id: finding.rule_id.clone(),
                requirement_id: requirement_id.clone(),
                landed_in: where_it_landed(inputs.buckets, inputs.frameworks, requirement_id),
            });
        }
    }
    out_of_scope.sort_by(|a, b| {
        a.requirement_id
            .cmp(&b.requirement_id)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });

    let satisfied_elsewhere: Vec<SatisfiedElsewhere> = checks
        .iter()
        .filter(|v| {
            !v.requirement_ids
                .iter()
                .any(|id| inputs.buckets.applicable.iter().any(|a| a == id))
        })
        .map(|v| SatisfiedElsewhere {
            check_id: v.check_id.clone(),
            scope: v.scope.clone(),
            why: if v.requirement_ids.is_empty() {
                "it names no requirement in any loaded framework".to_owned()
            } else {
                // Grouped by where each one landed, not by where the first one did. A check that
                // names three requirements can easily have them in three different buckets, and
                // reporting the first one's fate as though it were all of theirs is the kind of
                // small untruth a reader has no way to catch.
                let mut by_place: Vec<(String, Vec<&str>)> = Vec::new();
                for id in &v.requirement_ids {
                    let place = where_it_landed(inputs.buckets, inputs.frameworks, id);
                    match by_place.iter_mut().find(|(p, _)| *p == place) {
                        Some((_, ids)) => ids.push(id),
                        None => by_place.push((place, vec![id])),
                    }
                }
                by_place
                    .into_iter()
                    .map(|(place, ids)| format!("{} — {place}", ids.join(", ")))
                    .collect::<Vec<_>>()
                    .join("; ")
            },
        })
        .collect();

    let mut findings = inputs.findings;
    findings.sort_by(|a, b| {
        a.severity
            .cmp(&b.severity)
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });

    let checklist_above_level: Vec<ChecklistAboveLevel> = inputs
        .buckets
        .out_of_level
        .iter()
        .filter_map(|id| {
            let r = inputs.frameworks.get(id)?;
            Some(ChecklistAboveLevel {
                id: id.clone(),
                description: r.description.clone(),
                basis: r.level_basis.as_deref()?.to_owned(),
            })
        })
        .collect();

    let threat_atlas_release = inputs
        .threats
        .and_then(|(rules, _)| rules.atlas.as_ref())
        .map(|a| a.release.clone());
    let (threats, threat_parts) = match inputs.threats {
        Some((rules, ctx)) => (
            threats::evaluate(rules, ctx, &requirements),
            threats::parts(rules, ctx),
        ),
        None => (Vec::new(), Vec::new()),
    };

    // The checklist: every applicable requirement nothing has settled and no test would, with what
    // doing something about it involves. Membership is exactly the set the short version counts, so
    // the number at the top and the list below it cannot disagree.
    let a_test_could: BTreeSet<&str> = tests_to_write.iter().map(|t| t.id.as_str()).collect();
    let only_a_person: BTreeSet<String> = requirements
        .iter()
        .filter(|r| r.status == Status::NotVerified && !a_test_could.contains(r.id.as_str()))
        .map(|r| r.id.clone())
        .collect();
    let (only_you_can_check, no_instructions_yet) = match inputs.human {
        Some((notes, design, human)) => (
            sv_check::human::checklist(notes, design, human, &only_a_person),
            sv_check::human::without_instructions(notes, design, human, &only_a_person).len(),
        ),
        None => (Vec::new(), 0),
    };
    // What the AI coding tool is given to ask. The owner's own answer outranks the tool's, so a
    // question only the tool has answered is asked again, to be confirmed or corrected.
    let open_to_a_person: BTreeSet<String> = requirements
        .iter()
        .filter(|r| matches!(r.status, Status::NotVerified | Status::Stated))
        .map(|r| r.id.clone())
        .collect();
    let mut questions_for_you = match inputs.human {
        Some((notes, design, human)) => {
            sv_check::human::checklist(notes, design, human, &open_to_a_person)
        }
        None => Vec::new(),
    };
    // Most at stake first, because the person may stop at any point and what is left is asked next
    // time: on the Flask example the interview held fifty-five questions. Level 1 is the baseline
    // every app needs, so it comes first; within a level, a question nobody has answered comes
    // before one only the AI coding tool has, which needs confirming rather than answering. The
    // sort is stable, so the catalogs' own order holds inside each group.
    questions_for_you.sort_by_key(|item| {
        let line = requirements.iter().find(|r| r.id == item.id);
        (
            stake(line.map_or(0, |r| r.level)),
            line.is_some_and(|r| r.status == Status::Stated),
        )
    });

    // Appendix C apart, now that everything that reads the full list (the threats, the checklist,
    // the questions) has read it: an Appendix C requirement nothing has reached leaves the app's
    // own requirements and the counts, and is listed by what happens to it instead. One with any
    // finding or evidence stays where it is.
    let asked: BTreeSet<&str> = questions_for_you.iter().map(|q| q.id.as_str()).collect();
    let (process, requirements): (Vec<RequirementLine>, Vec<RequirementLine>) = requirements
        .into_iter()
        .partition(|r| r.id.starts_with(APPENDIX_C) && r.status == Status::NotVerified);
    let mut counts = counts;
    counts.applicable -= process.len();
    counts.not_verified -= process.len();
    counts.ai_process = process.len();
    let mut process_lines: Vec<AiProcessLine> = process
        .into_iter()
        .map(|r| AiProcessLine {
            route: if asked.contains(r.id.as_str()) {
                "your-decision"
            } else if inputs.coding_rules_cited.contains(&r.id) {
                "rules-given"
            } else {
                "nothing-reaches-it"
            },
            id: r.id,
            level: r.level,
            description: r.description,
        })
        .collect();
    process_lines.sort_by_key(|a| natural(&a.id));
    let ai_process = AiProcess {
        lines: process_lines,
        not_applicable: excluded
            .iter()
            .filter(|e| e.id.starts_with(APPENDIX_C))
            .count(),
        not_assessed: undecided
            .iter()
            .filter(|u| u.id.starts_with(APPENDIX_C))
            .count(),
    };

    // Before `requirements` moves into the report.
    let before_going_live = if inputs.on_the_internet {
        live::before_going_live(&requirements)
    } else {
        Vec::new()
    };
    Report {
        level_why: None,
        baseline: None,
        build_loop: None,
        timings: Vec::new(),
        seen: None,
        code_lines: Default::default(),
        sbom: None,
        app_name: inputs.app_name.to_owned(),
        target_level: inputs.target_level,
        generated: inputs.generated,
        sv: inputs.made_by,
        run_record: None,
        manifest_file: default_manifest_file(),
        run_note: inputs.run_note,
        run_steps: inputs.run_steps,
        test_output: inputs.test_output,
        run_status: inputs.run_status,
        counts,
        requirements,
        ai_process,
        excluded,
        undecided,
        claims,
        findings,
        lapses: lapses::of(
            &inputs.set_aside,
            inputs.verified,
            sv_check::advisories::Day::today(),
        ),
        set_aside: inputs.set_aside,
        test_information: inputs.test_information,
        reviews_not_counted: inputs.reviews_not_counted,
        out_of_scope,
        satisfied_elsewhere,
        checklist_above_level,
        tests_to_write,
        before_going_live,
        on_the_internet: inputs.on_the_internet,
        declared: None,
        hook_record: None,
        tool_behavior: None,
        unasked_routes: None,
        checklist_done: std::collections::BTreeMap::new(),
        ai_tool: inputs.ai_tool,
        look_away: inputs.look_away,
        only_you_can_check,
        no_instructions_yet,
        questions_for_you,
        named_not_credited,
        not_for_tests,
        threats,
        threat_parts,
        threat_atlas_release,
        // Each is one line of a list or a table, whatever a file's name in it holds (backlog 0879).
        gaps: inputs
            .gaps
            .into_iter()
            .map(|gap| Gap {
                what: sv_check::finding::breaks_written_out(&gap.what),
                why: sv_check::finding::breaks_written_out(&gap.why),
                ..gap
            })
            .collect(),
        examined: Vec::new(),
        could_not_run: Vec::new(),
        partly_read: Vec::new(),
        not_run_this_time: None,
        could_settle: Default::default(),
        plain: Default::default(),
        paper: Default::default(),
        fetched: None,
    }
}

/// Which bucket a requirement ended up in, for saying so beside a claim about it.
fn where_it_landed(buckets: &Buckets, frameworks: &Frameworks, requirement_id: &str) -> String {
    if buckets
        .not_applicable
        .iter()
        .any(|na| na.id == requirement_id)
    {
        "excluded as not applicable".to_owned()
    } else if buckets
        .not_assessed
        .iter()
        .any(|na| na.id == requirement_id)
    {
        "not assessed — nobody answered the question that places it".to_owned()
    } else if buckets.out_of_level.iter().any(|o| o == requirement_id) {
        // A checklist control's level is not an ASVS level, and saying "above the ASVS level" about
        // one put a number on it that ASVS never gave. Its basis says where the number came from.
        match frameworks
            .get(requirement_id)
            .and_then(|r| r.level_basis.as_deref())
        {
            Some(basis) => format!("above this app's target level ({basis})"),
            None => "above this app's target level".to_owned(),
        }
    } else {
        "not a requirement in any loaded framework".to_owned()
    }
}

fn count(lines: &[RequirementLine], status: Status) -> usize {
    lines.iter().filter(|l| l.status == status).count()
}

impl PartialOrd for Status {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Status {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        fn rank(s: Status) -> u8 {
            match s {
                Status::NeedsAttention => 0,
                Status::NotVerified => 1,
                Status::Stated => 2,
                Status::Attested => 3,
                Status::ByHand => 4,
                Status::Documented => 5,
                Status::AppTested => 6,
                Status::CheckedInPart => 7,
                Status::Checked => 8,
            }
        }
        rank(*self).cmp(&rank(*other))
    }
}

fn claim_line(claim: &ResolvedClaim) -> ClaimLine {
    let note = match claim.state {
        // Said of the run and never of the code, when the code showed nothing (backlog 0963).
        ClaimState::Contradicted if claim.shown_by_run && claim.found_in_code != Some(true) => {
            "The running app did this when `sv` ran it, so the requirements this would have switched off are \
             switched on. The run asked none of their questions, since stackvet.toml said they did not apply, so \
             they show as not assessed. The finding from the run says what it saw."
        }
        ClaimState::Contradicted => {
            "The code names something that usually means the app does this, so the requirements \
             this would have switched off are switched on. If the app does not do this, leave the \
             code as it is and tell the person; the requirements stay switched on."
        }
        ClaimState::Unsupported => {
            "Claimed, and nothing in the code shows it. The requirements still apply — a claim is \
             never weakened by failing to corroborate it."
        }
        ClaimState::Unverifiable => {
            "Taken on the manifest's word. `sv` looked and found nothing, which for this is not the \
             same as finding it absent."
        }
        ClaimState::Unanswered => {
            "Nobody has said. Requirements that turn on this are not assessed rather than excluded."
        }
        ClaimState::Confirmed => "The manifest and the code agree.",
    };
    ClaimLine {
        name: claim.condition.name().to_owned(),
        claimed: claim.claimed,
        found_in_code: claim.found_in_code,
        state: format!("{:?}", claim.state).to_lowercase(),
        note: note.to_owned(),
        by: claim.claimed.map(|_| "ai-tool"),
    }
}

/// The question a condition really asks, for a reader who has never seen its name. The condition's
/// reason is written as the exclusion ("This app has no sign-in, so…"), the wrong voice for a list of
/// open questions; each condition carries its question beside its reason, so the two cannot drift.
fn question_for(condition: Condition) -> &'static str {
    condition.question()
}

/// Where a requirement's level puts its question in the interview: level 1, the baseline every app
/// needs, first, and everything else after. The catalogs hold only levels 1 and 2 (16 and 51
/// questions on 27 September 2026), so a finer order would have nothing to sort.
fn stake(level: u8) -> u8 {
    u8::from(level != 1)
}

#[cfg(test)]
mod timing_tests;

#[cfg(test)]
mod resting_on_a_no_tests;

#[cfg(test)]
mod confirmed_claims_tests;
#[cfg(test)]
mod timing_inside_tests;
#[cfg(test)]
mod whose_word_tests;

// The lines a trial could change without one test noticing, each held here now (backlog 1065).
#[cfg(test)]
mod build_lines_tests;
#[cfg(test)]
mod said_exactly_tests;
#[cfg(test)]
mod set_aside_and_baseline_tests;

#[cfg(test)]
#[path = "status_of_tests.rs"]
mod status_of_tests;

#[cfg(test)]
#[path = "examined_tests.rs"]
mod examined_tests;

#[cfg(test)]
#[path = "one_line_tests.rs"]
mod one_line_tests;

#[cfg(test)]
#[path = "utc_tests.rs"]
mod utc_tests;

// What could settle each row left not verified, as the report says it beside the row (backlog 0426).
#[cfg(test)]
mod could_settle_tests;

// The plain-language line beside a requirement's own words (backlog 0372).
#[cfg(test)]
mod plain_tests;

#[cfg(test)]
mod claim_line_run_tests;
