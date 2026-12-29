//! The short version: what this app's report says, before any of the explaining.
//!
//! The report used to open by explaining its own epistemology — what *checked* means, what it does
//! not mean, why nothing here is a pass — and only then, several hundred words later, get to what
//! was actually found. That order is right for a careful reader and wrong for everybody else. The
//! owner's question is "what should I do about my app", and the answer was on the third screen.
//!
//! # This is the most dangerous section in the report
//!
//! It is also the only one most people will read, which is exactly why it needs the most care. Every
//! honesty rule this project has is easiest to break here, in a summary, where a number sits without
//! the sentence that qualifies it. Three rules hold it:
//!
//! - **No total that reads as a score.** "32 of 218" invites the reader to compute 15% and call it a
//!   grade. The counts are given as a list of what was *done* — something looked, nothing looked —
//!   not as a fraction of an ideal.
//! - **The unexamined majority is stated first among the counts**, because on nearly every real app
//!   it is the largest number and the most important fact. A summary that leads with what was
//!   checked buries it.
//! - **Never the word pass, and never a claim about the app's security.** The report says what was
//!   found and what nobody looked at. `the_short_version_never_says_the_app_is_secure` pins it.
//!
//! # What it is for
//!
//! Three things, in the order somebody would do them: fix what was found, answer what only a person
//! can answer, write tests for the rest. Each names where in the report to go.

use crate::{Report, Status};
use sv_check::Severity;

/// How many findings the short version names one by one before it starts counting.
const NAMED_FINDINGS: usize = 5;

/// One thing to do, in the order a person would do it.
pub struct NextStep {
    /// The imperative, in the owner's language.
    pub what: String,
    /// Where in the report it is set out.
    pub where_to_look: String,
}

/// The findings worth naming at the top, most serious first, and how many of the same kind were left out: the app's
/// own things to fix, which the headline counts (backlog 0635), or, when its own code has none, what the report lists
/// apart, which the headline then names.
pub fn worst_findings(report: &Report) -> (Vec<&sv_check::Finding>, usize) {
    // A note worth knowing is never among the worst (ADR-110, Later).
    let (own, apart): (Vec<&sv_check::Finding>, Vec<&sv_check::Finding>) = report
        .findings
        .iter()
        .filter(|f| !crate::is_note(f))
        .partition(|f| !f.apart());
    let mut findings = if own.is_empty() { apart } else { own };
    findings.sort_by_key(|f| severity_rank(f.severity));
    let shown = findings.len().min(NAMED_FINDINGS);
    let rest = findings.len() - shown;
    (findings.into_iter().take(shown).collect(), rest)
}

/// The words beside the list of the findings named at the top: its order, said where the list is (backlog 0635).
pub const WORST_LEAD: &str = "Most serious first:";

/// The last line of that list, when there are more than it names.
pub fn more_line(rest: usize, place: &str) -> String {
    format!("… and {rest} more, {place}")
}

fn severity_rank(s: Severity) -> u8 {
    match s {
        Severity::Critical => 0,
        Severity::High => 1,
        Severity::Medium => 2,
        Severity::Low => 3,
        Severity::Info => 4,
    }
}

/// The one-sentence headline: what was found, or that nothing was.
///
/// The "nothing was found" wording is the careful one. An app with no findings has not passed
/// anything, and the sentence has to carry that without the reader having to read on.
pub fn headline(report: &Report) -> String {
    // Somebody else's project: risks to weigh, not things to fix (backlog 0670, ADR-154).
    if report.fetched.is_some() {
        return crate::fetched::headline(report);
    }
    // Counted over the findings, not over `needs_attention`, because the bullets under this line
    // are findings and the two numbers legitimately differ: a finding can name a requirement this
    // app is not being assessed against, which is reported and does not make a requirement need
    // attention. The first version of this line said "1 requirement needs attention" above a list
    // of two, which is the kind of small contradiction a reader notices and cannot resolve.
    // The notes worth knowing are said apart, and not counted as found (ADR-110, Later).
    let notes = report.findings.iter().filter(|f| crate::is_note(f)).count();
    let n = report.findings.len() - notes;
    let notes_said = match notes {
        0 => String::new(),
        1 => " 1 more is a note worth knowing, not a thing to fix, under \"Worth knowing\"."
            .to_owned(),
        k => format!(
            " {k} more are notes worth knowing, not things to fix, under \"Worth knowing\"."
        ),
    };
    // False alarms left `findings` when they were set aside, so they are counted here or the
    // headline would say nothing was found when something was (deep review R2). Who set them aside
    // is only what stackvet.toml says, so the sentence says where, not who.
    let set_aside = report
        .set_aside
        .iter()
        .filter(|s| s.verdict == sv_check::review::FALSE_ALARM)
        .count();
    // Information in test code is not a finding and is not counted (ADR-091). Said here so a reader knows the test
    // files have something to review with `sv review`; the rules that found it are named in information.md, not
    // here, where their ids would mean nothing to the person reading (backlog 0635).
    let information_said = match report.test_information.len() {
        0 => String::new(),
        1 => " 1 thing in test code is information, not a finding: information.md lists it. Review it with \
              `sv review`."
            .to_owned(),
        k => format!(
            " {k} things in test code are information, not findings: information.md lists them. Review them with \
             `sv review`."
        ),
    };
    let set_aside_said = match set_aside {
        0 => String::new(),
        1 => " 1 more was found and set aside as a false alarm in stackvet.toml; it is listed \
              under \"Set aside in stackvet.toml\"."
            .to_owned(),
        k => format!(
            " {k} more were found and set aside as false alarms in stackvet.toml; they are \
             listed under \"Set aside in stackvet.toml\"."
        ),
    };
    if n == 0 && set_aside > 0 {
        return format!(
            "Nothing found is still open, but {} found and set aside as {} in stackvet.toml, \
             listed under \"Set aside in stackvet.toml\". That is not the same as this app being \
             sound: {} of the {} requirements that apply have had nothing look at them at all.",
            if set_aside == 1 {
                "1 thing was".to_owned()
            } else {
                format!("{set_aside} things were")
            },
            if set_aside == 1 {
                "a false alarm"
            } else {
                "false alarms"
            },
            report.counts.not_verified,
            report.counts.applicable
        ) + &notes_said;
    }
    if n == 0 {
        return format!(
            "Nothing here found a problem. That is not the same as this app being sound: {} of \
             the {} requirements that apply have had nothing look at them at all.{notes_said}",
            report.counts.not_verified, report.counts.applicable
        );
    }
    let listed_apart: Vec<&sv_check::Finding> =
        report.findings.iter().filter(|f| f.apart()).collect();
    let named = crate::apart_named(&listed_apart);
    // The headline counts what the report calls things to fix, the app's own, so the number is the one "What to do
    // next" and the section of things to fix give; what the report lists apart is a sentence of its own, and the
    // order of the list is said beside the list, not here (backlog 0635).
    let m = listed_apart.len();
    if m == n {
        return format!(
            "{n} thing{} {} found, {} {named}, not the app's own code.{set_aside_said}{notes_said}{information_said}",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
            if n == 1 { "and it is" } else { "and all are" }
        );
    }
    let fix = n - m;
    let apart = match m {
        0 => String::new(),
        1 => format!(" 1 more is {named}, listed after the app's own."),
        m => format!(" {m} more are {named}, listed after the app's own."),
    };
    format!(
        "{fix} thing{} to fix {} found in the app's own code.{apart}{set_aside_said}{notes_said}{information_said}",
        if fix == 1 { "" } else { "s" },
        if fix == 1 { "was" } else { "were" }
    )
}

/// What was done, as a list of activities rather than a score.
///
/// Deliberately not a fraction. "32 of 218" is read as a grade, and there is no grade here.
///
/// Ordered strongest evidence first — a problem was found, then a check ran, then the owner's own
/// word, then nothing at all — at the owner's request, and it reads as the severity order somebody
/// expects. The earlier order put the unexamined majority first so it could not be buried, and that
/// job now belongs entirely to the headline above, which names the number in a sentence rather than
/// a row: `a_clean_run_is_never_reported_as_the_app_being_sound` is what holds it there.
pub fn counted(report: &Report) -> Vec<(String, usize)> {
    // Every status, from `Counts::by_status`, so the rows add up to what applies (deep review R5).
    // The four that rest on somebody's word are shown only when there are any.
    report
        .counts
        .by_status()
        .into_iter()
        .filter(|(status, n)| {
            *n > 0
                || matches!(
                    status,
                    Status::NeedsAttention | Status::Checked | Status::NotVerified
                )
        })
        .map(|(status, n)| {
            let label = match status {
                Status::NeedsAttention => "something found a problem",
                Status::Checked => "an automated check looked and found nothing wrong",
                Status::CheckedInPart => {
                    "an automated check tried part of what each asks and found nothing wrong there"
                }
                Status::AppTested => {
                    "your app's own tests, written by your AI coding tool, ran without failing (not a check of sv's)"
                }
                Status::Documented => "you answered the question in the security notes",
                Status::ByHand => "you checked by hand and wrote down what you saw",
                Status::Attested => "you answered yes about how the app is built",
                Status::Stated => "your AI coding tool answered yes about how the app is built",
                Status::NotVerified => "nothing has looked at these at all",
            };
            (label.to_owned(), n)
        })
        .collect()
}

/// Which level the app was held to, and what is not in the numbers because of it (gap analysis
/// 6.2): a level 1 app with a clean run can otherwise read as fully checked.
pub fn held_to(report: &Report) -> String {
    let level = report.target_level;
    let mut left_out = Vec::new();
    let above = report.counts.out_of_level;
    if above > 0 {
        left_out.push(format!(
            "{above} more requirements at {}",
            match level {
                1 => "levels 2 and 3",
                _ => "level 3",
            }
        ));
    }
    let unplaced = report.counts.not_assessed;
    if unplaced > 0 {
        left_out.push(format!(
            "{unplaced} not yet placed because nobody has answered the question that decides them"
        ));
    }
    let held = match left_out.len() {
        0 => format!("Held to ASVS level {level}."),
        _ => format!(
            "Held to ASVS level {level}. Not in these numbers: {}.",
            left_out.join(", and ")
        ),
    };
    match &report.level_why {
        Some(why) => format!("{held} {}", level_why_sentence(report, level, why)),
        None => held,
    }
}

/// Why the app is held to its level, and on whose word (the gap analysis of 7 October 2026,
/// finding 17): the answers that decide it are the AI coding tool's until somebody confirms them,
/// and at level 1 the report says what level 2 would bring, so a level resting on an unconfirmed
/// "only I use it" does not read as settled.
///
/// Of a fetched project, the answers are its author's or nobody's, never the reader's to check and confirm (backlog
/// 0676, part 1).
fn level_why_sentence(report: &Report, level: u8, why: &crate::LevelWhy) -> String {
    if let Some(fetched) = &report.fetched {
        return match fetched.answers {
            crate::fetched::Answers::Nobody => format!(
                "Level {level} because nobody has said who uses this project or what information it holds about \
                 people, and sv holds an app to this level when that is not said: those answers are its author's to \
                 give, so the level is not a judgment of the project."
            ),
            crate::fetched::Answers::Author => format!(
                "Level {level} because {}: answers in the project's own stackvet.toml, its author's word, which sv \
                 did not check.",
                why.because
            ),
            crate::fetched::Answers::Changed => format!(
                "Level {level} because {}: answers in a stackvet.toml changed since the project was fetched, the \
                 word of whoever changed it, not the author's.",
                why.because
            ),
        };
    }
    let whose = match &why.confirmed {
        None => {
            "answers in stackvet.toml, which your AI coding tool usually writes and nobody has \
                 confirmed, so check them, and confirm them with `sv review`."
                .to_owned()
        }
        Some(crate::ScopeConfirmed::Confirmed { by, on, sealed }) => format!(
            "answers in stackvet.toml that {} confirmed through `sv review` on {on}{sealed}.",
            sv_check::review::who_said(by)
        ),
        Some(crate::ScopeConfirmed::Changed { by, on }) => format!(
            "answers in stackvet.toml that have changed since {} confirmed them on {on}, so they \
             are unconfirmed again: check them, and confirm them with `sv review`.",
            sv_check::review::who_said(by)
        ),
        Some(crate::ScopeConfirmed::NotCounted { why }) => format!(
            "answers in stackvet.toml whose confirmation does not count here: {why}. Check them."
        ),
    };
    let mut said = format!("Level {level} because {}: {whose}", why.because);
    if level == 1 && why.level_two_more > 0 {
        said.push_str(&format!(
            " At level 2, {} more requirement{} would apply.",
            why.level_two_more,
            if why.level_two_more == 1 { "" } else { "s" }
        ));
    }
    if level == 1
        && let Some(question) = sv_check::level_hints::question(&why.hints)
    {
        said.push(' ');
        said.push_str(&question);
    }
    said
}

/// What kind of run this was, said by what did not run (gap analysis 6.1), or `None` when every
/// kind did or nobody recorded it.
pub fn not_run_line(report: &Report) -> Option<String> {
    let not_run = report.not_run_this_time.as_ref()?;
    let kinds = match not_run.kinds.as_slice() {
        [] => return None,
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first}, and {}", rest.join(", and ")),
    };
    let n = not_run.only_they_reach;
    Some(format!(
        "Not run this time: {kinds}. {}",
        match n {
            0 => "None of the requirements that apply depends on them alone.".to_owned(),
            1 => "1 of the requirements that apply can only be checked that way.".to_owned(),
            _ => format!("{n} of the requirements that apply can only be checked that way."),
        }
    ))
}

/// How many applicable requirements no check can ever settle, so only a person can.
pub fn only_a_person_can(report: &Report) -> usize {
    only_a_person_can_counts(report).0
}

/// The same, and how many of them are at ASVS level 1 — the part worth starting on.
pub fn only_a_person_can_counts(report: &Report) -> (usize, usize) {
    let a_test_could: std::collections::BTreeSet<&str> = report
        .tests_to_write
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    let theirs: Vec<&crate::RequirementLine> = report
        .requirements
        .iter()
        .filter(|r| r.status == Status::NotVerified && !a_test_could.contains(r.id.as_str()))
        .collect();
    let level_one = theirs.iter().filter(|r| r.level == 1).count();
    (theirs.len(), level_one)
}

/// What to do, in the order a person would do it. Only steps there is actually work for.
pub fn next_steps(report: &Report) -> Vec<NextStep> {
    // The reader of somebody else's project has none of the owner's work to do (backlog 0670, ADR-154).
    if report.fetched.is_some() {
        return crate::fetched::next_steps(report);
    }
    let mut steps = Vec::new();
    let c = &report.counts;
    // The things to fix in the app's own code, counted as the section below them counts them (ADR-110, Later): the
    // requirements that need attention are a different number, and the two side by side read as a contradiction.
    let (app, _) = crate::app_then_tests(report);
    let (fix, _) = crate::fix_then_notes(app);
    if !fix.is_empty() {
        steps.push(NextStep {
            what: format!(
                "Fix the {} {}.",
                fix.len(),
                if fix.len() == 1 {
                    "thing that was found"
                } else {
                    "things that were found"
                }
            ),
            where_to_look: "each is below, and in security.md with what to do".to_owned(),
        });
    }
    let (person, person_level_one) = only_a_person_can_counts(report);
    if person > 0 {
        // The level-1 subset leads, because the whole number is daunting and most of it is the
        // Secure by Design checklist, which is design review rather than anything to go and do
        // this afternoon. "98 things" stops a reader; "7 to start with" does not.
        steps.push(NextStep {
            what: if person_level_one > 0 {
                format!(
                    "Answer the {person_level_one} question{} at level 1 that no tool can settle — \
                     what your rules are, who may do what, how the app is built. {person} in all, \
                     most of them design review at higher levels.",
                    if person_level_one == 1 { "" } else { "s" }
                )
            } else {
                format!(
                    "Answer the {person} requirement{} no tool can settle — what your rules are, \
                     who may do what, how the app is built.",
                    if person == 1 { "" } else { "s" }
                )
            },
            where_to_look: "ask your AI coding tool to ask you them one at a time (it calls \
                            stackvet_check with section \"questions\" and records your answers); at \
                            a terminal, `sv questions` prints them"
                .to_owned(),
        });
    }
    if !report.tests_to_write.is_empty() {
        let level_one = report
            .tests_to_write
            .iter()
            .filter(|t| t.level == 1)
            .count();
        steps.push(NextStep {
            what: format!(
                "Ask your AI coding tool to write tests for the {} requirement{} a test could settle{}.",
                report.tests_to_write.len(),
                if report.tests_to_write.len() == 1 {
                    ""
                } else {
                    "s"
                },
                if level_one > 0 {
                    format!(", starting with the {level_one} at level 1")
                } else {
                    String::new()
                }
            ),
            where_to_look: "\"Tests to write\", lowest level first".to_owned(),
        });
    }
    // Answers that rest on the AI coding tool's word alone count for less than the person's own until the person
    // records them, which only they can do (ADR-022): the report shows them, and until 14 October 2026 no step said
    // how (backlog 0424).
    if c.stated > 0 {
        steps.push(NextStep {
            what: format!(
                "Record the answers that are yours: {} requirement{} rest{} on your AI coding tool's word \
                 alone.",
                c.stated,
                if c.stated == 1 { "" } else { "s" },
                if c.stated == 1 { "s" } else { "" }
            ),
            where_to_look: "`sv review` in a terminal in the app's folder; the AI coding tool cannot do \
                            this for you (the getting-started guide's step 5 says how)"
                .to_owned(),
        });
    }
    // The requirements only a run that did not happen can reach, and the run that reaches them (backlog 0424).
    if let Some(not_run) = &report.not_run_this_time
        && not_run.only_they_reach > 0
    {
        let n = not_run.only_they_reach;
        steps.push(NextStep {
            what: format!(
                "Run the full report, which starts the app behind sv's network fence and runs the outside \
                 tools: {n} requirement{} can only be checked that way.",
                if n == 1 { "" } else { "s" }
            ),
            where_to_look: match &report.run_status {
                // The words the run was not asked with name the command, with the app's own folder in it when
                // the MCP server wrote this report (`at_a_terminal`).
                Some(crate::RunStatus::NotAsked { why }) => why.clone(),
                _ => "`sv report --run` in a terminal in the app's folder".to_owned(),
            },
        });
    }
    if c.not_assessed > 0 {
        steps.push(NextStep {
            what: format!(
                "Answer the questions in stackvet.toml that would place {} more requirements, \
                 which are in none of the numbers above until then.",
                c.not_assessed
            ),
            where_to_look: "\"Requirements nobody has placed\" names the question for each"
                .to_owned(),
        });
    }
    steps
}

// The steps that send the person to their AI coding tool, to `sv review`, and to the full run (backlog 0424).
#[cfg(test)]
mod next_steps_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::Counts;

    pub(crate) fn report(counts: Counts) -> Report {
        Report {
            level_why: None,
            baseline: None,
            build_loop: None,
            seen: None,
            code_lines: Default::default(),
            sbom: None,
            timings: Vec::new(),
            app_name: "Test".into(),
            target_level: 1,
            generated: None,
            sv: Default::default(),
            run_record: None,
            manifest_file: crate::default_manifest_file(),
            run_note: None,
            run_steps: Vec::new(),
            test_output: None,
            run_status: None,
            ai_process: Default::default(),
            counts,
            requirements: Vec::new(),
            excluded: Vec::new(),
            undecided: Vec::new(),
            claims: Vec::new(),
            findings: Vec::new(),
            set_aside: Vec::new(),
            lapses: Vec::new(),
            test_information: Vec::new(),
            reviews_not_counted: Vec::new(),
            out_of_scope: Vec::new(),
            satisfied_elsewhere: Vec::new(),
            checklist_above_level: Vec::new(),
            tests_to_write: Vec::new(),
            only_you_can_check: Vec::new(),
            before_going_live: Vec::new(),
            on_the_internet: false,
            declared: None,
            hook_record: None,
            tool_behavior: None,
            unasked_routes: None,
            checklist_done: Default::default(),
            ai_tool: Default::default(),
            look_away: Default::default(),
            questions_for_you: Vec::new(),
            no_instructions_yet: 0,
            named_not_credited: Vec::new(),
            not_for_tests: 0,
            threats: Vec::new(),
            threat_parts: Vec::new(),
            threat_atlas_release: None,
            gaps: Vec::new(),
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

    #[test]
    fn a_clean_run_is_never_reported_as_the_app_being_sound() {
        // The sentence somebody will screenshot. An app that nothing found a problem with has not
        // passed anything, and the headline has to carry that without being read on from.
        let r = report(Counts {
            applicable: 200,
            not_verified: 190,
            checked: 10,
            ..Counts::default()
        });
        let line = headline(&r);
        assert!(
            line.contains("190"),
            "the unexamined count must be in it: {line}"
        );
        let lowered = line.to_lowercase();
        for word in ["pass", "secure", "compliant", "safe"] {
            assert!(!lowered.contains(word), "{word:?} must not appear: {line}");
        }
    }

    #[test]
    fn no_part_of_the_short_version_says_pass_or_secure() {
        // Gap analysis 6.3: the banned words were held to the headline alone, and the next steps
        // said "neither excluded nor passed". Every sentence the short version can print, on a
        // report where each of them is printed: a finding, every count, questions not answered,
        // requirements above the level, and kinds of run that did not happen.
        let mut r = report(Counts {
            applicable: 200,
            needs_attention: 2,
            checked: 10,
            app_tested: 3,
            documented: 4,
            by_hand: 5,
            attested: 6,
            stated: 7,
            not_verified: 163,
            not_assessed: 12,
            out_of_level: 30,
            ..Counts::default()
        });
        r.findings = vec![a_finding("ast.sql")];
        r.not_run_this_time = Some(crate::NotRunThisTime {
            kinds: vec!["the running app".into(), "outside tools".into()],
            only_they_reach: 40,
        });
        let mut said = vec![headline(&r), held_to(&r)];
        said.extend(not_run_line(&r));
        said.extend(counted(&r).into_iter().map(|(label, _)| label));
        let steps = next_steps(&r);
        assert!(
            steps
                .iter()
                .any(|s| s.what.contains("12 more requirements")),
            "the setup must print the step about questions not answered"
        );
        said.extend(steps.into_iter().flat_map(|s| [s.what, s.where_to_look]));
        assert!(said.len() > 10, "{said:?}");
        let banned = [
            "pass",
            "passed",
            "passes",
            "passing",
            "secure",
            "secured",
            "compliant",
            "safe",
        ];
        for sentence in &said {
            let words = sentence
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .map(str::to_owned)
                .collect::<Vec<_>>();
            for word in banned {
                assert!(
                    !words.iter().any(|w| w == word),
                    "{word:?} must not appear: {sentence}"
                );
            }
        }
    }

    fn set_aside(rule: &str, verdict: &str) -> sv_check::review::SetAside {
        sv_check::review::SetAside {
            finding: a_finding(rule),
            verdict: verdict.into(),
            why: "the value is a placeholder read from the environment at start-up".into(),
            by: "owner".into(),
            on: "2026-10-04".into(),
            sealed: sv_check::seal::Sealed::Here,
        }
    }

    #[test]
    fn a_finding_set_aside_is_never_headlined_as_nothing_found() {
        // Deep review R2: the only finding set aside as a false alarm, and the headline said
        // "Nothing here found a problem".
        let mut r = report(Counts {
            applicable: 200,
            not_verified: 190,
            ..Counts::default()
        });
        r.set_aside = vec![set_aside(
            "secrets.generic-assignment",
            sv_check::review::FALSE_ALARM,
        )];
        let line = headline(&r);
        assert!(!line.contains("Nothing here found a problem"), "{line}");
        assert!(
            line.contains("1 thing was found and set aside as a false alarm"),
            "{line}"
        );
        assert!(
            line.contains("Set aside in stackvet.toml") && line.contains("190"),
            "{line}"
        );
        // It says where the setting aside is recorded, not that a person did it: sv cannot tell.
        assert!(line.contains("in stackvet.toml"), "{line}");

        r.set_aside
            .push(set_aside("ast.eval", sv_check::review::FALSE_ALARM));
        let line = headline(&r);
        assert!(
            line.contains("2 things were found and set aside as false alarms"),
            "{line}"
        );

        // Beside open findings, they are still counted.
        r.findings = vec![a_finding("probe.private-page-anonymous")];
        let line = headline(&r);
        assert!(
            line.starts_with("1 thing to fix was found in the app's own code."),
            "{line}"
        );
        assert!(
            line.contains("2 more were found and set aside as false alarms"),
            "{line}"
        );
    }

    #[test]
    fn an_accepted_risk_is_not_counted_twice() {
        // An accepted risk stays among the findings, so the headline already counts it once.
        let mut r = report(Counts::default());
        let risk = set_aside("ast.eval", sv_check::review::ACCEPTED_RISK);
        r.findings = vec![risk.finding.clone()];
        r.set_aside = vec![risk];
        let line = headline(&r);
        assert_eq!(line, "1 thing to fix was found in the app's own code.");
    }

    pub(crate) fn a_finding(rule: &str) -> sv_check::Finding {
        sv_check::Finding {
            evidence: Vec::new(),
            also_reported_by: Vec::new(),
            fingerprint: String::new(),
            earlier_fingerprints: Vec::new(),
            marked_test_code: false,
            bundled_library: None,
            outranked: None,
            also_on_this_line: Vec::new(),
            vulnerability: None,
            help_uri: None,
            rule_id: rule.into(),
            title: "Something".into(),
            severity: Severity::High,
            confidence: sv_check::Confidence::High,
            location: sv_check::Location {
                file: "app.py".into(),
                line: 1,
            },
            secret: None,
            requirement_ids: vec!["V6.3.1".into()],
            cwe: Vec::new(),
            description: String::new(),
            impact: String::new(),
            fix: String::new(),
        }
    }

    #[test]
    fn the_headline_counts_the_findings_listed_under_it() {
        // The bug this pins: the headline counted `needs_attention`, which is requirements, while
        // the bullets under it are findings. A finding naming a requirement this app is not being
        // assessed against is reported and moves no requirement, so the real report said
        // "1 requirement needs attention" above a list of two. The reader cannot resolve that.
        let mut r = report(Counts {
            applicable: 200,
            needs_attention: 1,
            not_verified: 190,
            ..Counts::default()
        });
        r.findings = vec![a_finding("probe.one"), a_finding("config.two")];
        let line = headline(&r);
        assert!(line.starts_with("2 things to fix were found"), "got {line}");
        assert_eq!(worst_findings(&r).0.len(), 2, "and both are listed");
    }

    #[test]
    fn one_count_of_things_to_fix_from_the_headline_to_what_to_do_next() {
        // The owner's reading of 22 October 2026 (backlog 0635): "19 things were found, worst first" above a list
        // ending "… and 14 more", a step "Fix the 10 things", and a section "10 things to fix". The headline counted
        // findings the report lists apart, and the list's "more" counted them too.
        let mut r = report(Counts {
            applicable: 30,
            needs_attention: 3,
            not_verified: 27,
            ..Counts::default()
        });
        let in_tests = |rule: &str| {
            let mut f = a_finding(rule);
            f.location.file = "tests/test_app.py".into();
            f.marked_test_code = true;
            f
        };
        r.findings = (0..7)
            .map(|i| a_finding(&format!("app.{i}")))
            .chain((0..4).map(|i| in_tests(&format!("test.{i}"))))
            .collect();
        assert_eq!(
            r.findings.iter().filter(|f| f.apart()).count(),
            4,
            "the setup: four listed apart"
        );
        let line = headline(&r);
        assert!(
            line.starts_with("7 things to fix were found in the app's own code. 4 more are "),
            "{line}"
        );
        assert!(
            !line.contains("worst first"),
            "the list's order is said beside the list: {line}"
        );
        let (shown, rest) = worst_findings(&r);
        assert_eq!(
            shown.len() + rest,
            7,
            "the list counts what the headline counts"
        );
        assert!(shown.iter().all(|f| !f.apart()));
        let fix = &next_steps(&r)[0].what;
        assert_eq!(fix, "Fix the 7 things that were found.");
    }

    #[test]
    fn the_headline_names_no_rule_for_information_in_test_code() {
        let mut r = report(Counts::default());
        r.findings = vec![a_finding("probe.one")];
        let mut info = a_finding("bandit.B101");
        info.severity = Severity::Info;
        info.location.file = "tests/test_app.py".into();
        r.test_information = vec![info.clone(), info];
        let line = headline(&r);
        assert!(
            line.contains(
                "2 things in test code are information, not findings: information.md lists them."
            ),
            "{line}"
        );
        assert!(!line.contains("bandit.B101"), "{line}");
    }

    #[test]
    fn the_worst_finding_comes_first_and_the_rest_are_counted() {
        let mut r = report(Counts {
            applicable: 10,
            not_verified: 10,
            ..Counts::default()
        });
        // Three, in an order that is neither sorted nor the reverse of sorted. Two findings
        // given worst-last cannot tell a sort from a `reverse()`: both put the worst first, and
        // replacing the sort with a reverse was caught by nothing until this fixture had three.
        let mut medium = a_finding("medium.one");
        medium.severity = Severity::Medium;
        let mut critical = a_finding("critical.one");
        critical.severity = Severity::Critical;
        let mut low = a_finding("low.one");
        low.severity = Severity::Low;
        r.findings = vec![medium, critical, low];
        let (shown, rest) = worst_findings(&r);
        let order: Vec<&str> = shown.iter().map(|f| f.rule_id.as_str()).collect();
        assert_eq!(
            order,
            ["critical.one", "medium.one", "low.one"],
            "worst first"
        );
        assert_eq!(rest, 0);

        r.findings = (0..9).map(|i| a_finding(&format!("r{i}"))).collect();
        let (shown, rest) = worst_findings(&r);
        assert_eq!(shown.len(), NAMED_FINDINGS, "the top of the list is named");
        assert_eq!(
            rest,
            9 - NAMED_FINDINGS,
            "and the rest are counted, not dropped"
        );
    }

    #[test]
    fn the_person_step_leads_with_the_level_one_subset() {
        // "98 things" stops a reader. Most of that number is the Secure by Design checklist, which
        // is design review rather than work to start this afternoon.
        let mut r = report(Counts {
            applicable: 100,
            not_verified: 100,
            ..Counts::default()
        });
        let mut high = unverified("SBD-AC-01");
        high.level = 0;
        r.requirements = vec![unverified("V2.1.1"), high];
        let step = next_steps(&r)
            .into_iter()
            .find(|s| s.what.contains("no tool can settle"))
            .expect("the step exists");
        assert!(
            step.what.starts_with("Answer the 1 question at level 1"),
            "got {}",
            step.what
        );
        assert!(step.what.contains("2 in all"), "got {}", step.what);
    }

    #[test]
    fn the_counts_run_from_strongest_evidence_to_none() {
        // The owner's order: a problem found, then a check that ran, then their own word, then
        // nothing. It reads as the severity order somebody expects.
        let r = report(Counts {
            applicable: 200,
            checked: 10,
            not_verified: 189,
            needs_attention: 1,
            ..Counts::default()
        });
        let rows = counted(&r);
        let labels: Vec<&str> = rows.iter().map(|(l, _)| l.as_str()).collect();
        assert!(labels[0].contains("found a problem"), "{labels:?}");
        assert!(labels[1].contains("automated check"), "{labels:?}");
        assert!(
            labels
                .last()
                .is_some_and(|l| l.contains("nothing has looked")),
            "{labels:?}"
        );
    }

    #[test]
    fn the_unexamined_majority_is_still_impossible_to_miss() {
        // It used to be the first row, so that a reader skimming the tally met it first. It is now
        // the last one, which is the whole risk of the owner's order — so the headline has to carry
        // it, and this is the test that says the headline is now the only thing that does.
        let r = report(Counts {
            applicable: 200,
            checked: 10,
            not_verified: 189,
            needs_attention: 1,
            ..Counts::default()
        });
        let rows = counted(&r);
        assert!(
            rows.last()
                .is_some_and(|(l, _)| l.contains("nothing has looked")),
            "the premise of this test has changed: {rows:?}"
        );
        // With a finding present the headline is about findings, so the clean-run headline is the
        // one that must name the number. Both are checked, because either can be what a reader sees.
        let clean = report(Counts {
            applicable: 200,
            checked: 10,
            not_verified: 190,
            ..Counts::default()
        });
        assert!(
            headline(&clean).contains("190"),
            "a clean run must name the unexamined count in the headline: {}",
            headline(&clean)
        );
    }

    #[test]
    fn the_owner_tiers_are_shown_only_when_there_are_any() {
        let none = counted(&report(Counts {
            applicable: 10,
            not_verified: 10,
            ..Counts::default()
        }));
        assert!(!none.iter().any(|(label, _)| label.contains("you answered")));
        let some = counted(&report(Counts {
            applicable: 10,
            not_verified: 8,
            documented: 1,
            attested: 1,
            ..Counts::default()
        }));
        assert_eq!(
            some.iter()
                .filter(|(label, _)| label.contains("you answered"))
                .count(),
            2
        );
    }

    #[test]
    fn nothing_to_do_produces_no_steps_rather_than_an_empty_instruction() {
        let r = report(Counts {
            applicable: 10,
            checked: 10,
            ..Counts::default()
        });
        assert!(next_steps(&r).is_empty(), "{:?}", next_steps(&r).len());
    }

    /// A requirement line nothing has looked at, which is what `only_a_person_can` counts.
    pub(crate) fn unverified(id: &str) -> crate::RequirementLine {
        crate::RequirementLine {
            id: id.into(),
            description: String::new(),
            chapter: String::new(),
            level: 1,
            status: Status::NotVerified,
            findings: Vec::new(),
            information: Vec::new(),
            finding_fingerprints: Vec::new(),
            checked_by: Vec::new(),
            tested_by: Vec::new(),
            supported_by: Vec::new(),
            documented_by: Vec::new(),
            attested_by: Vec::new(),
            by_hand: Vec::new(),
            withheld_by: Vec::new(),
            whose_word: None,
        }
    }

    #[test]
    fn only_a_person_can_counts_what_no_test_would_settle() {
        let mut r = report(Counts {
            applicable: 2,
            not_verified: 2,
            ..Counts::default()
        });
        r.requirements = vec![unverified("V2.1.1"), unverified("V1.2.4")];
        r.tests_to_write = vec![crate::TestToWrite {
            id: "V1.2.4".into(),
            level: 1,
            description: String::new(),
        }];
        assert_eq!(
            only_a_person_can(&r),
            1,
            "only the one no test could settle counts"
        );
    }

    #[test]
    fn the_steps_are_in_the_order_somebody_would_do_them() {
        let mut r = report(Counts {
            applicable: 200,
            needs_attention: 2,
            not_verified: 190,
            not_assessed: 40,
            ..Counts::default()
        });
        r.requirements = vec![unverified("V2.1.1"), unverified("V1.2.4")];
        // The step counts the things to fix, as their section does (ADR-110, Later), not `needs_attention`.
        r.findings = vec![a_finding("ast.sql"), a_finding("ast.shell")];
        r.tests_to_write = vec![crate::TestToWrite {
            id: "V1.2.4".into(),
            level: 1,
            description: String::new(),
        }];
        let steps: Vec<String> = next_steps(&r).into_iter().map(|s| s.what).collect();
        assert!(steps[0].starts_with("Fix the 2"), "{steps:?}");
        assert!(steps[1].contains("no tool can settle"), "{steps:?}");
        assert!(steps[2].contains("write tests"), "{steps:?}");
        assert!(steps[3].contains("stackvet.toml"), "{steps:?}");
    }

    #[test]
    fn every_step_says_where_to_go() {
        // A next step with nowhere to go is a reproach, not an instruction.
        let mut r = report(Counts {
            applicable: 200,
            needs_attention: 2,
            not_verified: 190,
            not_assessed: 40,
            ..Counts::default()
        });
        r.requirements = vec![unverified("V2.1.1")];
        r.tests_to_write = vec![crate::TestToWrite {
            id: "V1.2.4".into(),
            level: 1,
            description: String::new(),
        }];
        for step in next_steps(&r) {
            assert!(
                step.where_to_look.len() > 10,
                "{:?} says nowhere to look",
                step.what
            );
        }
    }
}
