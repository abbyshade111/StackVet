//! A Markdown report as the sections `sv` wrote (backlog 0864).
//!
//! The short pages (`pages`) each hold some sections of the long reports. They were found by reading the finished
//! report for lines that begin `## `, so a line of the app's text that began that way could end a section early or be
//! one. A failing test of the app's could print a section into a page that way, since its output is quoted as it is. Here a section exists because a writer began it, and says what it is; no text put in it can do either.

use crate::pages::{DECISIONS, FIX_NOW, INFORMATION, NOT_EXAMINED, Page};

/// What a section of `security.md` or `compliance.md` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    ShortVersion,
    ToFix,
    NothingFound,
    WorthKnowing,
    /// Findings that count, listed apart from the app's own: in test code, in a copied library, or worth a look.
    ListedApart,
    TestInformation,
    SetAside,
    /// Entries a person signed that stop counting soon.
    AboutToLapse,
    HowMade,
    NotExamined,
    OutsideTools,
    UnaskedRoutes,
    LookAway,
    Requirements,
    AiProcess,
    Threats,
    OnlyYou,
    BeforeGoingLive,
    HookRecord,
    ToolBehavior,
    AiToolFiles,
    TestsToWrite,
    OutOfScope,
    SatisfiedElsewhere,
    AboveLevel,
    Claims,
    /// Every low-severity finding in full, in the PDF alone.
    EveryLow,
    Appendix,
}

impl Section {
    /// The short page it is on, or `None` when it is only in the long reports. Every kind is named, so one that is added
    /// is given a page or kept off them on purpose.
    pub(crate) fn page(self) -> Option<&'static Page> {
        match self {
            Section::ToFix | Section::NothingFound => Some(&FIX_NOW),
            Section::OnlyYou | Section::AboutToLapse => Some(&DECISIONS),
            Section::NotExamined
            | Section::OutsideTools
            | Section::UnaskedRoutes
            | Section::LookAway => Some(&NOT_EXAMINED),
            Section::WorthKnowing
            | Section::ListedApart
            | Section::TestInformation
            | Section::AiProcess
            | Section::HookRecord
            | Section::ToolBehavior
            | Section::AiToolFiles
            | Section::OutOfScope
            | Section::SatisfiedElsewhere
            | Section::AboveLevel
            | Section::Claims
            | Section::Appendix => Some(&INFORMATION),
            // The reference, and what other files hold: `before-going-live.md` is a page of its own, and the low-severity
            // findings have `low-findings.md`.
            Section::ShortVersion
            | Section::SetAside
            | Section::HowMade
            | Section::Requirements
            | Section::Threats
            | Section::BeforeGoingLive
            | Section::TestsToWrite
            | Section::EveryLow => None,
        }
    }
}

/// A report being written. It reads as the text of the section last begun, or of what comes before the first, so a
/// writer adds to it as to a `String`.
#[derive(Debug, Default)]
pub(crate) struct Written {
    before: String,
    sections: Vec<(Section, String)>,
}

impl Written {
    /// Begins a section under `heading`, which is `sv`'s own words. What is written next is in it.
    pub(crate) fn begin(&mut self, section: Section, heading: &str) {
        self.sections.push((section, format!("## {heading}\n\n")));
    }

    /// The whole report.
    pub(crate) fn text(self) -> String {
        let mut out = self.before;
        for (_, body) in &self.sections {
            out.push_str(body);
        }
        out
    }

    /// The sections that go on `page`, in their order here.
    pub(crate) fn on(self, page: &Page) -> Vec<String> {
        self.sections
            .into_iter()
            .filter(|(section, _)| section.page().is_some_and(|p| p.file == page.file))
            .map(|(_, body)| body)
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn begun(&self) -> Vec<Section> {
        self.sections.iter().map(|(section, _)| *section).collect()
    }
}

impl std::ops::Deref for Written {
    type Target = String;
    fn deref(&self) -> &String {
        self.sections.last().map_or(&self.before, |(_, body)| body)
    }
}

impl std::ops::DerefMut for Written {
    fn deref_mut(&mut self) -> &mut String {
        self.sections
            .last_mut()
            .map_or(&mut self.before, |(_, body)| body)
    }
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
