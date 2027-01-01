//! Prompts the owner gives their AI coding tool, from `data/prompts.json`, and the design-time ones
//! from the Secure by Design checklist in `data/design-prompts.json`, which have the same shape.
//!
//! Each prompt asks the tool for something `sv` checks, names the requirements it targets, and names
//! the rules whose result shows whether it worked. A prompt is *shown to work* only once an app built
//! with it passed that check and the same app built without it failed (the owner's decision of 3
//! October 2026). The others are offered too, at the owner's asking on 4 October 2026, and every copy
//! of one says whether it was tried and not shown to work, or not tried yet.
//!
//! That a prompt's requirements are the ones its rules cite is held by `tools/coverage.py`, which a
//! test runs, beside every other citation.
//!
//! # What it is worth
//!
//! Nothing, as evidence. Handing the tool a prompt says nothing about what it then wrote, so no
//! requirement changes status because a prompt was given or read.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use sv_frameworks::told::{App, Part, Piece, Said, Shipped, Words, told};

/// The statuses in a report that no check and no document gave evidence for: a finding, nothing
/// seen either way, or only the owner's or the AI coding tool's word (`sv_report::Status`). These
/// are what a prompt can help with. `checked`, `app-tested`, `by-hand`, and `documented` are left
/// out: each is evidence of some kind already (`app-tested`, a passing test of the app's own, since
/// ADR-050).
pub const UNPROVEN: [&str; 4] = ["needs-attention", "not-verified", "attested", "stated"];

/// What a status means, in the words the offer uses.
fn status_words(status: &str) -> &'static str {
    match status {
        "needs-attention" => "a finding",
        "not-verified" => "nothing shown yet",
        "attested" => "only your word",
        "stated" => "only the AI tool's word",
        _ => "not shown",
    }
}

/// The requirements an app's report (`report.json`) shows with no evidence: each id with its
/// status. A report with no `requirements` list is refused, since nothing could be read from it.
pub fn gaps_in_report(report: &serde_json::Value) -> Result<BTreeMap<String, String>> {
    let requirements = report["requirements"]
        .as_array()
        .context("the report has no list of requirements")?;
    Ok(requirements
        .iter()
        .filter_map(|r| Some((r["id"].as_str()?, r["status"].as_str()?)))
        .filter(|(_, status)| UNPROVEN.contains(status))
        .map(|(id, status)| (id.to_owned(), status.to_owned()))
        .collect())
}

/// Whether a prompt has been shown to work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    /// The build with it passed its check, and the build without it failed.
    Shown,
    /// Tried, and the test could not show the prompt made the difference; `tested` says why.
    NotShown,
    /// Not tried yet.
    Untested,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Shown => "shown",
            Status::NotShown => "not-shown",
            Status::Untested => "untested",
        }
    }
}

/// What the check behind a prompt is, and what its result means.
#[derive(Debug, Clone, Deserialize)]
pub struct Check {
    pub kind: String,
    pub how: String,
    #[serde(default)]
    pub rules: Vec<String>,
    pub passes_when: String,
    pub fails_when: String,
}

/// How many builds a prompt's status was decided on: with the prompt, and without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Builds {
    pub with: u32,
    pub without: u32,
}

impl Builds {
    /// "on 10 builds with it and 10 without".
    pub fn words(self) -> String {
        Said::of(self.parts()).to_string()
    }

    fn parts(self) -> [Part; 6] {
        [
            Part::Ours("on "),
            Part::Number(self.with as usize),
            Part::Ours(if self.with == 1 { " build" } else { " builds" }),
            Part::Ours(" with it and "),
            Part::Number(self.without as usize),
            Part::Ours(" without"),
        ]
    }
}

/// Which of the two trials of `sv` giving the prompts itself a reading comes from
/// (`docs/prompts/library-trial/`, `<trial>-verdicts.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trial {
    /// `start.md`: the shown prompts given in full at the start of every build.
    Start,
    /// `delivery.md`: the shown prompts given in the feature briefs and the guidance (ADR-044).
    Delivery,
}

impl Trial {
    fn words(self) -> &'static str {
        match self {
            Trial::Start => "at the start of a build",
            Trial::Delivery => "in its briefs and guidance",
        }
    }
}

/// What a trial's rule said of a prompt that `sv` gave: removed the problem, did not, or could not tell
/// (fewer than half the builds without it had the problem).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Works,
    NotShown,
    NoReading,
}

impl Verdict {
    fn words(self) -> &'static str {
        match self {
            Verdict::Works => "shown to work",
            Verdict::NotShown => "not shown to work",
            Verdict::NoReading => "no reading",
        }
    }
}

/// How a prompt did when `sv` gave it to the AI tool, rather than its being pasted into the request
/// (`docs/GAP-ANALYSIS.md`, 4.6): one reading for each trial and model.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivered {
    pub trial: Trial,
    pub model: String,
    pub verdict: Verdict,
}

/// How a prompt was tried.
#[derive(Debug, Clone, Deserialize)]
pub struct Tested {
    pub date: String,
    /// The builds its status was decided on, so a prompt shown on one pair does not read the same as
    /// one shown on ten (`docs/GAP-ANALYSIS.md`, 4.6). Every prompt shown to work has it.
    #[serde(default)]
    pub builds: Option<Builds>,
    /// How it did when `sv` gave it rather than the request: a prompt shown to work when pasted in
    /// may not work when `sv` gives it, and the two read the same without this.
    #[serde(default)]
    pub delivered: Vec<Delivered>,
    pub brief: String,
    pub builder: String,
    pub result: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub title: String,
    pub prompt: String,
    pub requirements: Vec<String>,
    /// The Secure by Design controls a design-time prompt helps a person answer. It never meets one:
    /// every control is answered by a person.
    #[serde(default)]
    pub sbd_controls: Vec<String>,
    pub check: Check,
    pub inspired_by: String,
    pub tested: Option<Tested>,
    pub status: Status,
}

impl Prompt {
    /// Its status in words, as every copy of it says it: "Shown to work, on 10 builds with it and 10
    /// without.", "Tried, not shown to work.", or "Not tried yet.".
    pub fn status_sentence(&self) -> Said {
        let mut said = Said::default();
        self.say_status(&mut said, false);
        said
    }

    /// The same as the middle of a line: no capital to start it and no full stop to end it.
    pub fn status_in_a_line(&self) -> Said {
        let mut said = Said::default();
        self.say_status(&mut said, true);
        said
    }

    fn say_status(&self, said: &mut Said, in_a_line: bool) {
        said.push(Part::Ours(match (self.status, in_a_line) {
            (Status::Shown, false) => "Shown to work",
            (Status::Shown, true) => "shown to work",
            (Status::NotShown, false) => "Tried, not shown to work",
            (Status::NotShown, true) => "tried, not shown to work",
            (Status::Untested, false) => "Not tried yet",
            (Status::Untested, true) => "not tried yet",
        }));
        if self.status == Status::Shown
            && let Some(builds) = self.tested.as_ref().and_then(|t| t.builds)
        {
            said.push(Part::Ours(", "));
            builds.parts().into_iter().for_each(|p| said.push(p));
        }
        let more = self.delivered();
        if !more.is_empty() {
            said.push(Part::Ours(". "));
            more.into_iter().for_each(|p| said.push(p));
        }
        if !in_a_line {
            said.push(Part::Ours("."));
        }
    }

    /// How it did when `sv` gave it: "Given by `sv` rather than pasted into the request: at the start
    /// of a build, shown to work with Sonnet, no reading with Haiku; in its briefs and guidance, not
    /// shown to work with Sonnet and Haiku." A prompt shown to work with no such reading says it was
    /// not tried that way; any other says nothing more.
    /// Without its full stop, and nothing when there is nothing to say.
    fn delivered(&self) -> Vec<Part> {
        let readings = self
            .tested
            .as_ref()
            .map(|t| t.delivered.as_slice())
            .unwrap_or(&[]);
        if readings.is_empty() {
            return if self.status == Status::Shown {
                vec![Part::Ours(
                    "Given by `sv` rather than pasted into the request, it has not been tried",
                )]
            } else {
                Vec::new()
            };
        }
        let mut trials: Vec<Trial> = readings.iter().map(|r| r.trial).collect();
        trials.sort();
        trials.dedup();
        let mut parts = vec![Part::Ours(
            "Given by `sv` rather than pasted into the request: ",
        )];
        for (n, trial) in trials.into_iter().enumerate() {
            let mut verdicts: Vec<Verdict> = readings
                .iter()
                .filter(|r| r.trial == trial)
                .map(|r| r.verdict)
                .collect();
            verdicts.sort();
            verdicts.dedup();
            if n > 0 {
                parts.push(Part::Ours("; "));
            }
            parts.push(Part::Ours(trial.words()));
            for verdict in verdicts {
                parts.extend([
                    Part::Ours(", "),
                    Part::Ours(verdict.words()),
                    Part::Ours(" with "),
                ]);
                let models = readings
                    .iter()
                    .filter(|r| r.trial == trial && r.verdict == verdict);
                for (n, reading) in models.enumerate() {
                    if n > 0 {
                        parts.push(Part::Ours(" and "));
                    }
                    parts.push(Part::Shipped(reading.model.clone()));
                }
            }
        }
        parts
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Prompts {
    /// Where the prompts came from, said with every copy: one paragraph per file read. Missing from a
    /// file, it is refused by `load_all` with a message that says so, rather than as a parse error.
    #[serde(default)]
    pub credit: String,
    pub prompts: Vec<Prompt>,
}

/// What stands between the credits of two files.
const CREDITS_APART: &str = "\n\n";

impl Prompts {
    pub fn load(path: &Path) -> Result<Prompts> {
        let prompts: Prompts = sv_frameworks::data::read_json(path)?;
        anyhow::ensure!(
            !prompts.prompts.is_empty(),
            "{} holds no prompts",
            path.display()
        );
        for (i, p) in prompts.prompts.iter().enumerate() {
            anyhow::ensure!(
                !prompts.prompts[..i].iter().any(|q| q.id == p.id),
                "{}: the id {} is used twice",
                path.display(),
                p.id
            );
            // A prompt said to be tried has to say what happened, or "not shown" and "shown" read
            // the same to the person choosing one.
            let says_what_happened = p
                .tested
                .as_ref()
                .is_some_and(|t| !t.result.trim().is_empty());
            anyhow::ensure!(
                says_what_happened == (p.status != Status::Untested),
                "{}: prompt {} is {} and {} what happened when it was tried",
                path.display(),
                p.id,
                p.status.as_str(),
                if says_what_happened {
                    "says"
                } else {
                    "does not say"
                }
            );
        }
        Ok(prompts)
    }

    /// Every file's prompts as one library, each file's credit kept. An id used in two files is
    /// refused, so `--requirement` and the tool never answer with two prompts under one name.
    pub fn load_all(paths: &[&Path]) -> Result<Prompts> {
        let mut all = Prompts {
            credit: String::new(),
            prompts: Vec::new(),
        };
        for path in paths {
            let one = Prompts::load(path)?;
            for p in &one.prompts {
                anyhow::ensure!(
                    !all.prompts.iter().any(|q| q.id == p.id),
                    "{}: the id {} is already used by another file of prompts",
                    path.display(),
                    p.id
                );
            }
            anyhow::ensure!(
                !one.credit.trim().is_empty(),
                "{} does not say where its prompts came from (`credit`)",
                path.display()
            );
            if !all.credit.is_empty() {
                all.credit.push_str(CREDITS_APART);
            }
            all.credit.push_str(one.credit.trim());
            all.prompts.extend(one.prompts);
        }
        Ok(all)
    }

    /// The prompts for one requirement or Secure by Design control, or every prompt when
    /// `requirement` is `None`; the ones shown to work first, then the rest, each group in the
    /// files' order.
    pub fn select(&self, requirement: Option<&str>) -> Vec<&Prompt> {
        let mut chosen: Vec<&Prompt> = self
            .prompts
            .iter()
            .filter(|p| {
                requirement
                    .is_none_or(|q| p.requirements.iter().chain(&p.sbd_controls).any(|r| r == q))
            })
            .collect();
        chosen.sort_by_key(|p| p.status != Status::Shown);
        chosen
    }

    /// Each file's credit, which ends every copy of its prompts.
    pub fn write_credit(&self, out: &mut Words) {
        out.say(&[&"\n"]);
        out.joined(&self.credit, CREDITS_APART);
        out.say(&[&"\n"]);
    }

    /// The prompts as Markdown, each saying whether it has been shown to work, ending with the credit.
    pub fn markdown(&self, chosen: &[&Prompt]) -> String {
        told(|out| self.write(out, chosen)).to_string()
    }

    /// The same, into an answer for an AI coding tool.
    pub fn write(&self, out: &mut Words, chosen: &[&Prompt]) {
        out.say(&[
            &"## Prompts for the AI coding tool\n\n",
            &"Each asks the AI coding tool for something StackVet checks. A prompt is shown to work \
             only when an app built with it passed its check and the same app built without it \
             failed; every other one says whether it was tried and not shown to work, or not tried yet. A prompt is an instruction, not \
             evidence: check the app afterwards, whichever you use.\n",
        ]);
        for p in chosen {
            out.say(&[
                &"\n### ",
                &Shipped(&p.title),
                &"\n\n**",
                &p.status_sentence(),
                &"**",
            ]);
            if p.status != Status::Untested {
                let result = p.tested.as_ref().map(|t| t.result.as_str()).unwrap_or("");
                out.say(&[&" ", &Shipped(result)]);
            }
            out.say(&[&"\n\n"]);
            quoted(out, &p.prompt);
            if !p.requirements.is_empty() {
                out.say(&[&"\nRequirements: "]);
                out.list(", ", p.requirements.iter().map(|id| Shipped(id)));
                out.say(&[&".\n"]);
            }
            if !p.sbd_controls.is_empty() {
                out.say(&[
                    &"\nSecure by Design controls it helps you answer (you still answer each): ",
                ]);
                out.list(", ", p.sbd_controls.iter().map(|id| Shipped(id)));
                out.say(&[&".\n"]);
            }
        }
        self.write_credit(out);
    }

    /// The prompts for the requirements an app's report shows with no evidence, those shown to work
    /// first, each with the gaps it is for. A prompt for none of them is not offered.
    pub fn for_gaps<'a>(
        &'a self,
        gaps: &BTreeMap<String, String>,
    ) -> Vec<(&'a Prompt, Vec<String>)> {
        self.select(None)
            .into_iter()
            .filter_map(|p| {
                let mut ids: Vec<String> = p
                    .requirements
                    .iter()
                    .chain(&p.sbd_controls)
                    .filter(|r| gaps.contains_key(*r))
                    .cloned()
                    .collect();
                ids.dedup();
                (!ids.is_empty()).then_some((p, ids))
            })
            .collect()
    }

    /// The offer as Markdown: which report it was read from, then each prompt with the requirements
    /// it is for and what the report says of each.
    pub fn gaps_markdown(
        &self,
        offered: &[(&Prompt, Vec<String>)],
        gaps: &BTreeMap<String, String>,
        report: &str,
    ) -> String {
        told(|out| self.write_gaps(out, offered, gaps, &App(report))).to_string()
    }

    /// The same, into an answer for an AI coding tool.
    pub fn write_gaps(
        &self,
        out: &mut Words,
        offered: &[(&Prompt, Vec<String>)],
        gaps: &BTreeMap<String, String>,
        report: &dyn Piece,
    ) {
        out.say(&[
            &"## Prompts for what the app has not yet shown\n\nRead from ",
            report,
            &": ",
            &gaps.len(),
            &" of the app's requirements have no evidence yet (a finding, \
             nothing shown, or only someone's word). Each prompt below asks the AI coding tool for \
             one or more of them. A prompt is an instruction, not evidence: make a new report \
             afterwards, and only what it then shows counts.\n",
        ]);
        if offered.is_empty() {
            out.say(&[
                &"\nNo prompt in the library targets any of them yet. `sv prompts` lists every prompt.\n",
            ]);
            return;
        }
        for (p, ids) in offered {
            out.say(&[
                &"\n### ",
                &Shipped(&p.title),
                &"\n\n**",
                &p.status_sentence(),
                &"**\n\nFor: ",
            ]);
            for (n, id) in ids.iter().enumerate() {
                out.say(&[
                    &if n > 0 { ", " } else { "" },
                    &Shipped(id),
                    &" (",
                    &status_words(gaps.get(id).map(String::as_str).unwrap_or("")),
                    &")",
                ]);
            }
            out.say(&[&".\n\n"]);
            quoted(out, &p.prompt);
        }
        self.write_credit(out);
    }
}

/// A prompt's text, each line of it quoted as Markdown quotes.
pub fn quoted(out: &mut Words, prompt: &str) {
    for line in prompt.lines() {
        out.say(&[&"> ", &Shipped(line), &"\n"]);
    }
}
