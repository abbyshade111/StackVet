//! The check rendered for the AI coding tool: its sections, in pages, and the structured result.

use super::*;
use crate::parts::{Item, Section};
use sv_frameworks::said;
use sv_report::fence::Fence;
use sv_report::told::{App, Fingerprint, Piece, Rule, Said, Shipped, Time, Words};

/// The report as a model should read it: what was not examined first, then what needs attention.
///
/// Every piece of the app's own text, and every line of the report that can quote it (a gap, a
/// finding's title and fix, a claim, a threat, an entry in stackvet.toml), is fenced as data
/// (`sv_report::fence`): an app's name opened this result as if `sv` had said it (deep review R9).
/// What `sv` itself tells the tool to do stays outside every fence. Nothing here can leave one of them out of the
/// fence by mistake: the answer is made of pieces, and a string is not one (`sv_report::told`; backlog 0924).
pub(super) fn write_summary(out: &mut Words, report: &sv_report::Report, questions_whole: bool) {
    write_since(out, report, questions_whole, None);
}

/// The same, with the findings shown before in this session as one line each when `delta` is given.
pub(super) fn write_since(
    out: &mut Words,
    report: &sv_report::Report,
    questions_whole: bool,
    delta: Option<&Delta>,
) {
    for section in sections_since(report, out.fence(), questions_whole, delta) {
        section.write(out);
    }
}

/// The names of the check's sections, in the order of the whole answer, for `stackvet_check`'s `section`.
pub(super) const CHECK_SECTIONS: &[&str] = &[
    "summary",
    "not-examined",
    "questions",
    "contradicted",
    "threats",
    "tests",
    "findings",
    "set-aside",
    "not-counted",
    "claims",
    "undecided",
];

/// The sections a check's first answer starts with: what was not examined before anything else, as the
/// instructions say, then what the tool must not do with the findings set aside, then the findings, before the
/// longer lists.
pub(super) const CHECK_FIRST: &[&str] = &[
    "summary",
    "not-examined",
    "contradicted",
    "set-aside",
    "not-counted",
    "findings",
];

/// The check in its sections, each line with the item of the structured result it shows (`crate::parts`):
/// the whole answer is these joined. The last two are in the structured result only, as they always were.
///
/// `questions_whole` gives the questions only the person can answer in full, a page at a time, as
/// `stackvet_questions` gave them before it was folded in here (backlog 0187, part 10). Without it the
/// section only counts them and says how to ask for them: in full they are long enough to make a short
/// check come in parts, so the whole answer keeps the count, and the parts carry the questions.
/// The line every check ends its summary with, for the AI coding tool to act on (backlog 0401): `sv` cannot see what
/// the tool told the person, so it asks the tool to tell them.
pub(super) const TELL_THE_PERSON: &str = "Before your next step, tell the person in plain words what you changed in \
the app since the last check, and why: each file, each setting in stackvet.toml, anything you deleted, and any \
finding you changed code to make go away rather than fixed. Ask them before you delete anything or silence a \
finding. sv cannot see what you tell them.\n";

pub(super) fn check_sections<'f>(
    report: &sv_report::Report,
    fence: &'f Fence,
    questions_whole: bool,
) -> Vec<Section<'f>> {
    sections_since(report, fence, questions_whole, None)
}

fn sections_since<'f>(
    report: &sv_report::Report,
    fence: &'f Fence,
    questions_whole: bool,
    delta: Option<&Delta>,
) -> Vec<Section<'f>> {
    let words = |pieces: &[&dyn Piece]| Words::of(fence, pieces);
    let c = &report.counts;

    let needs_attention: Vec<&String> = report
        .requirements
        .iter()
        .filter(|l| l.status == sv_report::Status::NeedsAttention)
        .map(|l| &l.id)
        .collect();
    let mut summary = Section::new(
        fence,
        "summary",
        said![
            "The counts, and the requirements that need attention (",
            needs_attention.len(),
            ")"
        ],
        &["needsAttention"],
    );
    // Every status, so the numbers add up to what applies (deep review R5); the four that rest on
    // somebody's word say whose, so the tool reading this cannot take them for checks.
    summary.lead.say(&[
        &App(&report.app_name),
        &": ",
        &c.applicable,
        &" requirements apply at ASVS level ",
        &report.target_level,
        &". ",
        &c.needs_attention,
        &" need attention, ",
        &c.checked,
        &" were checked by an automated check, ",
        &c.checked_in_part,
        &" were checked in part (an automated check tried some of what each asks), ",
        &c.app_tested,
        &" were tested only by the app's own tests (written by the AI coding tool, not a \
         check of sv's), ",
        &c.documented,
        &" the owner answered in the security notes, ",
        &c.by_hand,
        &" the owner checked by hand, ",
        &c.attested,
        &" the owner answered yes to in stackvet.toml, ",
        &c.stated,
        &" the AI coding tool answered yes to (those four are somebody's word, not a check), ",
        &c.not_verified,
        &" were not verified by anything. ",
        &c.not_assessed,
        &" more could not be placed because nobody has answered the question that decides them. \
         Nothing here says a requirement passed.\n",
    ]);
    if !report.ai_process.lines.is_empty() {
        summary.lead.say(&[&report.ai_process.summary(), &"\n"]);
    }
    // In the Antigravity trial the AI coding tool fixed findings on its own, silenced two, committed a change and
    // deleted the report folder, and said only that the findings were "resolved" (backlog 0401). Said on every check.
    summary.lead.say(&[&TELL_THE_PERSON]);
    for id in needs_attention {
        summary
            .items
            .push(Item::with(words(&[]), "needsAttention", json!(id)));
    }

    let mut gaps = Section::new(
        fence,
        "not-examined",
        said!["What was not examined (", report.gaps.len(), ")"],
        &["notExamined"],
    );
    if !report.gaps.is_empty() {
        gaps.lead
            .say(&[&"\nNOT EXAMINED — read these before anything below:\n"]);
    }
    for gap in &report.gaps {
        let line = format!("{}: {}", gap.what, gap.why);
        gaps.items.push(Item::with(
            words(&[&"- ", &App(&line), &"\n"]),
            "notExamined",
            json!(gap),
        ));
    }

    let mut questions = Section::new(
        fence,
        "questions",
        said![
            "The ",
            report.questions_for_you.len(),
            " questions only the person can answer, to ask them one at a time",
        ],
        &["questions"],
    );
    if questions_whole {
        let (lead, parts) = sv_report::interview::parts(report, fence);
        questions.lead = lead;
        questions.items = parts
            .into_iter()
            .map(|(question, text)| match question {
                Some(question) => Item::with(text, "questions", json!(question)),
                None => Item::text(text),
            })
            .collect();
    } else if !report.questions_for_you.is_empty() {
        questions.lead.say(&[
            &"\nQUESTIONS FOR THE OWNER — ",
            &report.questions_for_you.len(),
            &" that only a person can answer (how the app is built, \
             the rules it follows, what to check by hand). Call stackvet_check again with section \
             \"questions\" for them, and ask the person them one at a time; `sv notes` and \
             `sv questions` in the lines above are the terminal's way to the same thing.\n",
        ]);
    }

    let contradicted: Vec<&sv_report::ClaimLine> = report
        .claims
        .iter()
        .filter(|c| c.state == "contradicted")
        .collect();
    let mut contradictions = Section::new(
        fence,
        "contradicted",
        said![
            "What stackvet.toml says that the code contradicts (",
            contradicted.len(),
            ")"
        ],
        &["contradicted"],
    );
    if !contradicted.is_empty() {
        contradictions.lead.say(&[
            &"\nThe code names something that usually means the app does what stackvet.toml says it does \
             not, so those requirements are switched on. Do not change the code to make one of these go \
             away: if the app does not do it, leave the code as it is and tell the person; the \
             requirements stay switched on.\n",
        ]);
    }
    for claim in contradicted {
        let line = format!("{}: {}", claim.name, claim.note);
        contradictions.items.push(Item::with(
            words(&[&"- ", &App(&line), &"\n"]),
            "contradicted",
            json!(claim),
        ));
    }

    let mut threats = Section::new(
        fence,
        "threats",
        said!["The threats (", report.threats.len(), ")"],
        &["threats"],
    );
    if !report.threats.is_empty() {
        use sv_report::threats::ThreatStatus;
        threats.lead.say(&[
            &"\nTHREATS — ",
            &sv_report::threats::count_line(&report.threats),
            &" None is handled: a threat is only as settled as the requirements \
             that answer it.\n",
        ]);
        let with = |status: ThreatStatus| report.threats.iter().filter(move |t| t.status == status);
        for t in with(ThreatStatus::Found) {
            let text = words(&[
                &"- found: ",
                &Shipped(&t.id),
                &" ",
                &Shipped(&t.element_name),
                &": ",
                &Shipped(&t.description),
                &" (",
                &App(&t.found.join(", ")),
                &")\n",
            ]);
            threats
                .items
                .push(Item::with(text, "threats", threat_json(t)));
        }
        for t in with(ThreatStatus::NotVerified) {
            let text = words(&[
                &"- not verified: ",
                &Shipped(&t.id),
                &" ",
                &Shipped(&t.element_name),
                &": ",
                &Shipped(&t.description),
                &"\n",
            ]);
            threats
                .items
                .push(Item::with(text, "threats", threat_json(t)));
        }
    }

    let to_write = report.tests_to_write.len();
    let mut tests = Section::new(
        fence,
        "tests",
        said![
            "The tests to write (",
            to_write,
            ", the first ",
            to_write.min(TESTS_SHOWN),
            " listed)"
        ],
        &["tests"],
    );
    if to_write > 0 {
        tests.lead.say(&[
            &"\nTESTS TO WRITE — ",
            &to_write,
            &" applicable requirements have no evidence and no test naming \
             them. A test that really checks one, with its id in the test's name, is how it gets \
             evidence. Lowest level first:\n",
        ]);
        for t in report.tests_to_write.iter().take(TESTS_SHOWN) {
            let text = words(&[
                &"- ",
                &Shipped(&t.id),
                &" (level ",
                &t.level,
                &"): ",
                &Shipped(&t.description),
                &"\n",
            ]);
            tests.items.push(Item::with(
                text,
                "tests",
                json!({ "id": t.id, "level": t.level }),
            ));
        }
        if to_write > TESTS_SHOWN {
            tests.items.push(Item::text(words(&[
                &"- and ",
                &(to_write - TESTS_SHOWN),
                &" more, in compliance.md\n",
            ])));
        }
    }

    let mut findings = Section::new(
        fence,
        "findings",
        said![
            "The findings, each with its file, line, and fix (",
            report.findings.len(),
            ")"
        ],
        &["findings"],
    );
    let gone = |findings: &mut Section<'f>, delta: &Delta| {
        for s in &delta.gone {
            let mut text = words(&[]);
            s.write(&mut text);
            text.say(&[&delta.still_said(s), &"\n"]);
            findings.items.push(Item::text(text));
        }
    };
    if report.findings.is_empty() {
        findings
            .lead
            .say(&[&"\nNo findings. That is not the same as secure: see what was not examined.\n"]);
        if let Some(delta) = delta.filter(|d| !d.gone.is_empty()) {
            findings.lead.say(&[
                &"GONE since your check at ",
                &Time(&delta.since),
                &": ",
                &delta.gone.len(),
                &"\n",
            ]);
            gone(&mut findings, delta);
        }
    } else {
        let (app, in_tests) = sv_report::app_then_tests(report);
        let all = report.findings.len();
        if let Some(delta) = delta {
            let unchanged = report
                .findings
                .iter()
                .filter(|f| delta.unchanged(f))
                .count();
            findings.lead.say(&[
                &"\n",
                &all,
                &" FINDINGS: ",
                &(all - unchanged),
                &" new since your check at ",
                &Time(&delta.since),
                &", in full below; ",
                &unchanged,
                &" unchanged since then, one line each after them; ",
                &delta.gone.len(),
                &" gone since then. Unchanged means the same \
                 fingerprint, not the same code: a finding you changed the code around can keep \
                 its fingerprint, so look again at any you worked on. Call stackvet_check with \
                 section \"all\" for every finding in full.\n",
            ]);
        } else {
            findings.lead.say(&[&"\n", &all, &" FINDINGS:\n"]);
        }
        if !in_tests.is_empty() {
            findings.lead.say(&[
                &"(",
                &app.len(),
                &" in the app itself first, then ",
                &in_tests.len(),
                &" ",
                &sv_report::apart_named(&in_tests),
                &". Those still count; fix a key or a copied \
                 pattern there as you would in the app, a library by a newer copy, not an edit, and \
                 read one only worth a look before changing anything.)\n",
            ]);
        }
        let mut known = Vec::new();
        for f in app.into_iter().chain(in_tests) {
            if delta.is_some_and(|d| d.unchanged(f)) {
                known.push(f);
                continue;
            }
            let place = format!("{}:{}", f.location.file, f.location.line);
            let mut text = words(&[
                &"- [",
                &f.severity.name(),
                &", ",
                &f.certainty(),
                &"] ",
                &App(&f.title),
                &" — ",
                &App(&place),
            ]);
            if !f.requirement_ids.is_empty() {
                text.say(&[&" ("]);
                text.list(", ", f.requirement_ids.iter().map(|id| Shipped(id)));
                text.say(&[&")"]);
            }
            text.say(&[&"\n  fix: ", &App(&f.fix), &"\n"]);
            // Said to the AI coding tool in so many words: it changes code until a warning stops, so
            // a finding `sv` is not sure of has to reach it as one to check first.
            if let Some(accepted) = sv_report::accepted_note(report, f) {
                text.say(&[&"  ", &App(&accepted), &"\n"]);
            }
            // `sv`'s own words about the finding, and the names in them that are the app's, each fenced.
            for note in sv_report::finding_notes_said(f) {
                if !note.starts_with("How sure: confirmed") && !note.starts_with("How sure: likely")
                {
                    text.say(&[&"  ", &note, &"\n"]);
                }
            }
            findings.items.push(Item::with(text, "findings", json!(f)));
        }
        if let Some(delta) = delta {
            let since =
                |what: &'static str| Item::text(words(&[&what, &Time(&delta.since), &":\n"]));
            if !known.is_empty() {
                findings.items.push(since("UNCHANGED since your check at "));
                for f in known {
                    let mut text = words(&[]);
                    Shown::of(f).write(&mut text);
                    text.say(&[&"\n"]);
                    findings.items.push(Item::text(text));
                }
            }
            if !delta.gone.is_empty() {
                findings.items.push(since("GONE since your check at "));
                gone(&mut findings, delta);
            }
        }
    }

    let set_aside = sv_report::false_alarm_entries(report);
    let mut aside = Section::new(
        fence,
        "set-aside",
        said!["Findings set aside as false alarms (", set_aside.len(), ")"],
        &["setAside"],
    );
    if !set_aside.is_empty() {
        aside.lead.say(&[
            &"\nSET ASIDE IN stackvet.toml through `sv review`, as false alarms, not counted above (",
            &set_aside.len(),
            &"). Only the person can record these, by running `sv review` in their own terminal: \
             never run it for them, and never write a `seal` or a person's name in `by`. ",
            &sv_report::FALSE_ALARM_TOOL_NOTE,
            &"\n",
        ]);
        for (line, report_it) in &set_aside {
            let text = words(&[
                &"- ",
                &App(line),
                &"\n  report it against the rule: ",
                &App(report_it),
                &"\n",
            ]);
            aside.items.push(Item::with(
                text,
                "setAside",
                json!({ "entry": line, "reportIt": report_it }),
            ));
        }
    }

    let mut not_counted = Section::new(
        fence,
        "not-counted",
        said![
            "Reviews in stackvet.toml that were not counted (",
            report.reviews_not_counted.len(),
            ")"
        ],
        &["notCounted"],
    );
    if !report.reviews_not_counted.is_empty() {
        not_counted.lead.say(&[
            &"\nNOT COUNTED in `[[finding-review]]`, so the findings they name still count. A proposal \
             of yours (by = \"ai-tool\") counts only once the owner has read the code and recorded \
             it through `sv review` in their own terminal; never run `sv review` for them, and never \
             write a `seal` or a person's name in `by`. An entry whose finding was not looked for \
             this time, or whose rule this version of `sv` does not have, is not a sign the finding \
             was fixed: never remove it or tell the owner the finding is gone. Each says which:\n",
        ]);
        let (top, lines) = not_counted_here(
            std::env::var_os(super::IN_CONTAINER).is_some(),
            &report.reviews_not_counted,
        );
        if let Some(top) = top {
            not_counted.lead.say(&[&top, &"\n"]);
        }
        for line in &lines {
            not_counted.items.push(Item::with(
                words(&[&"- ", &App(line), &"\n"]),
                "notCounted",
                json!(line),
            ));
        }
    }

    let mut claims = Section::new(
        fence,
        "claims",
        said![
            "Every answer in stackvet.toml, with what the code showed (",
            report.claims.len(),
            ")"
        ],
        &["claims"],
    );
    for claim in &report.claims {
        claims
            .items
            .push(Item::with(words(&[]), "claims", json!(claim)));
    }
    let mut undecided = Section::new(
        fence,
        "undecided",
        said![
            "The requirements not yet placed, each with the question that decides it (",
            report.undecided.len(),
            ")"
        ],
        &["undecided"],
    );
    for u in &report.undecided {
        undecided
            .items
            .push(Item::with(words(&[]), "undecided", json!(u)));
    }
    vec![
        summary,
        gaps,
        questions,
        contradictions,
        threats,
        tests,
        findings,
        aside,
        not_counted,
        claims,
        undecided,
    ]
}

/// A threat as the structured check gives it: what the text line says, field by field (backlog 0840).
/// In the container, a signed seal not counted for want of a list of trusted keys is for want of `--keys`: running
/// `sv review` there, or setting a variable the container is not given, cannot help. So the container says once, before
/// the entries, why and how to connect it so that they count, and each such entry points there instead of repeating
/// advice that does not fit (backlog 0831). Elsewhere the lines stand as written.
pub(super) fn not_counted_here(
    in_container: bool,
    lines: &[String],
) -> (Option<&'static str>, Vec<String>) {
    let unchecked = |line: &String| line.contains(sv_check::seal::UNCHECKED_SIGNATURE);
    if !in_container || !lines.iter().any(unchecked) {
        return (None, lines.to_vec());
    }
    let top = "This server runs in a container that was started without your list of trusted keys (`sv connect` \
               without `--keys`), so it cannot check the seals you made with `sv review` at your own terminal, and \
               those reviews are not counted here though your own `sv report` counts them. To count them here, \
               connect it again with your key folder, which it reads the list of trusted keys from, read-only: `sv \
               connect <tool> --docker <where docker is> --keys \"$HOME/.config/stackvet\"`. Never tell the owner a \
               review of theirs is missing or unsealed for this reason.";
    let lines = lines
        .iter()
        .map(|line| {
            if unchecked(line) {
                line.replace(
                    sv_check::seal::UNCHECKED_SIGNATURE_ADVICE,
                    "Why it cannot be checked here, and how to change that, is said above",
                )
            } else {
                line.clone()
            }
        })
        .collect();
    (Some(top), lines)
}

fn threat_json(t: &sv_report::threats::ThreatLine) -> Value {
    json!({
        "id": t.id,
        "element": t.element_name,
        "description": t.description,
        "status": t.status,
        "found": t.found,
    })
}

/// How many of the tests to write the check lists; the rest are in compliance.md. In the structured result each is
/// its id and level alone: the requirement's words are in the text and in `stackvet_spec`, and with them the whole
/// check of a small app no longer fitted one answer (backlog 0840).
pub(super) const TESTS_SHOWN: usize = 30;

/// The fields of the structured check every part of it carries (`crate::parts`).
pub(super) fn check_always(report: &sv_report::Report) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    out.insert("app".to_owned(), json!(report.app_name));
    out.insert("targetLevel".to_owned(), json!(report.target_level));
    out.insert("counts".to_owned(), json!(report.counts));
    out
}

/// A finding as a check named it, for telling a later check which findings it gave before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    pub fingerprint: String,
    pub rule: String,
    pub file: String,
    pub line: usize,
}

impl Shown {
    pub fn of(f: &sv_check::Finding) -> Shown {
        Shown {
            fingerprint: f.fingerprint.clone(),
            rule: f.rule_id.clone(),
            file: f.location.file.clone(),
            line: f.location.line,
        }
    }

    /// The finding on one line: its fingerprint, its rule, and where it is.
    fn write(&self, out: &mut Words) {
        out.say(&[
            &"- ",
            &Fingerprint(&self.fingerprint),
            &" ",
            &Rule(&self.rule),
            &" ",
            &App(&format!("{}:{}", self.file, self.line)),
        ]);
    }

    fn to_json(&self) -> Value {
        json!({
            "fingerprint": self.fingerprint,
            "ruleId": self.rule,
            "file": self.file,
            "line": self.line,
        })
    }
}

/// The findings a check in this session found, and when, from an answer asked for with no section
/// or as `all` (backlog 0336).
#[derive(Debug, Clone)]
pub(super) struct Seen {
    pub at: String,
    pub findings: Vec<Shown>,
}

/// What a check has in common with the last one in this session that gave its findings: which it
/// found then and still finds, by fingerprint, and which it found then and no longer finds.
pub(super) struct Delta {
    pub since: String,
    before: std::collections::HashSet<String>,
    pub gone: Vec<Shown>,
    /// Of `gone`, by fingerprint, those whose line still reads as it did when it was given (backlog 0401).
    pub still: std::collections::BTreeMap<String, (usize, sv_check::review::StillReads)>,
}

/// The most findings that went a check looks for again in the app's code (backlog 0401).
const MOST_LOOKED_AGAIN: usize = 50;

impl Delta {
    pub fn of(report: &sv_report::Report, seen: &Seen, app_dir: &std::path::Path) -> Delta {
        let now: std::collections::HashSet<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint.as_str())
            .collect();
        Delta {
            since: seen.at.clone(),
            before: seen
                .findings
                .iter()
                .filter(|s| !s.fingerprint.is_empty())
                .map(|s| s.fingerprint.clone())
                .collect(),
            gone: seen
                .findings
                .iter()
                .filter(|s| !now.contains(s.fingerprint.as_str()))
                .cloned()
                .collect(),
            still: std::collections::BTreeMap::new(),
        }
        .looked_again(app_dir, &now)
    }

    /// Each finding that went, looked for again in the app's code: whether its line still reads as it did, as written
    /// or but for a comment that tells a scanner to look away (backlog 0401).
    fn looked_again(
        mut self,
        app_dir: &std::path::Path,
        now: &std::collections::HashSet<&str>,
    ) -> Delta {
        for s in self.gone.iter().take(MOST_LOOKED_AGAIN) {
            let Some(found) =
                sv_check::review::still_reads(app_dir, &s.rule, &s.file, &s.fingerprint)
            else {
                continue;
            };
            // Still found on that line, under the fingerprint its words have now: it did not go.
            if sv_check::review::fingerprint_now(app_dir, &s.rule, &s.file, found.0)
                .is_some_and(|f| now.contains(f.as_str()))
            {
                continue;
            }
            self.still.insert(s.fingerprint.clone(), found);
        }
        self
    }

    /// What follows a finding that went in the check's text: nothing, or that its line still reads as it did.
    pub fn still_said(&self, s: &Shown) -> Said {
        use sv_check::review::StillReads;
        match self.still.get(&s.fingerprint) {
            None => said![],
            Some((line, StillReads::Unchanged)) => said![
                " (its line, now line ",
                *line,
                ", still reads as it did: the check stopped finding it without the code \
                 changing; tell the person, and why)",
            ],
            Some((line, StillReads::LookAway { scanner })) => said![
                " (its line, now line ",
                *line,
                ", reads as it did but for a comment telling ",
                sv_check::look_away::named(scanner.clone()),
                " to look away: that hides it, it does not fix it; tell the person)",
            ],
        }
    }

    /// Whether `f` was in the answer before, by its fingerprint. One without a fingerprint is
    /// always new.
    pub fn unchanged(&self, f: &sv_check::Finding) -> bool {
        !f.fingerprint.is_empty() && self.before.contains(&f.fingerprint)
    }
}

/// The structured check with the findings given before in this session named, not repeated:
/// `findings` holds the new ones in full, `unchanged` and `gone` name the rest, and `since` says
/// when they were given.
pub(super) fn structured_since(report: &sv_report::Report, delta: &Delta) -> Value {
    let mut out = structured(report);
    let (known, new): (Vec<&sv_check::Finding>, Vec<&sv_check::Finding>) =
        report.findings.iter().partition(|f| delta.unchanged(f));
    out["findings"] = json!(new);
    out["unchanged"] = json!(
        known
            .iter()
            .map(|f| Shown::of(f).to_json())
            .collect::<Vec<_>>()
    );
    out["gone"] = json!(
        delta
            .gone
            .iter()
            .map(|s| {
                let mut gone = s.to_json();
                if let Some((line, how)) = delta.still.get(&s.fingerprint) {
                    let mut still = json!(how);
                    still["line"] = json!(line);
                    gone["stillReads"] = still;
                }
                gone
            })
            .collect::<Vec<_>>()
    );
    out["since"] = json!(delta.since);
    out
}

/// The same, as data, for a client that reads structured results.
pub(super) fn structured(report: &sv_report::Report) -> Value {
    let mut out = json!({
        "app": report.app_name,
        "targetLevel": report.target_level,
        "counts": report.counts,
        "notExamined": report.gaps,
        "findings": report.findings,
        "needsAttention": report
            .requirements
            .iter()
            .filter(|l| l.status == sv_report::Status::NeedsAttention)
            .map(|l| &l.id)
            .collect::<Vec<_>>(),
        "claims": report.claims,
        "undecided": report.undecided,
    });
    // The lists that were text alone until backlog 0840, as their sections give them. The whole answer gives every
    // list, empty or not, as it gives `claims`; a part leaves out a list it holds none of (`crate::parts`).
    use sv_report::threats::ThreatStatus;
    let threat = |status: ThreatStatus| {
        report
            .threats
            .iter()
            .filter(move |t| t.status == status)
            .map(threat_json)
    };
    let lists: [(&str, Vec<Value>); 5] = [
        (
            "contradicted",
            report
                .claims
                .iter()
                .filter(|c| c.state == "contradicted")
                .map(|c| json!(c))
                .collect(),
        ),
        (
            "threats",
            threat(ThreatStatus::Found)
                .chain(threat(ThreatStatus::NotVerified))
                .collect(),
        ),
        (
            "tests",
            report
                .tests_to_write
                .iter()
                .take(TESTS_SHOWN)
                .map(|t| json!({ "id": t.id, "level": t.level }))
                .collect(),
        ),
        (
            "setAside",
            sv_report::false_alarm_entries(report)
                .iter()
                .map(|(line, report_it)| json!({ "entry": line, "reportIt": report_it }))
                .collect(),
        ),
        (
            "notCounted",
            report
                .reviews_not_counted
                .iter()
                .map(|l| json!(l))
                .collect(),
        ),
    ];
    for (field, items) in lists {
        out[field] = Value::Array(items);
    }
    out
}

/// The questions only the person can answer, in the order the interview asks them (how the app is
/// built, then the written decisions, then the checks to make by hand), which is the order the
/// check's parts give them in.
pub(super) fn questions_in_order(report: &sv_report::Report) -> Value {
    use sv_check::human::Route;
    let rank = |route: &Route| match route {
        Route::AnswerInTheManifest => 0,
        Route::WriteItDown => 1,
        Route::GoAndLook => 2,
    };
    let mut questions: Vec<_> = report.questions_for_you.iter().collect();
    questions.sort_by_key(|q| rank(&q.route));
    json!(questions)
}

#[cfg(test)]
#[path = "shown_line_tests.rs"]
mod shown_line_tests;
