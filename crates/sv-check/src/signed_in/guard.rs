//! How one check of the signed-in suite is run: whether this run asks it at all, how long it took, and that a check
//! which asked the app something says what it found.
//!
//! Every check goes through [`Check::ask`], so none of the three can be forgotten for one: until 29 December 2026 each
//! call was wrapped by hand, and a test read the source as text to see that it was (backlog 0868).

use super::suite::Run;
use super::*;

/// The connection the checks are handed, counting what is asked of the app through it: requests,
/// requests sent together, and pages a browser opens. What a mock provider or the mailbox is asked
/// is not counted, since neither is the app.
pub(super) struct Counted<'a> {
    pub(super) inner: &'a mut dyn Http,
    pub(super) asked: usize,
}

impl Http for Counted<'_> {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.asked += 1;
        self.inner.send(request)
    }

    fn send_together(&mut self, requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        self.asked += requests.len();
        self.inner.send_together(requests)
    }

    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.inner.mail(to, at_least)
    }

    fn now(&mut self) -> u64 {
        self.inner.now()
    }

    fn wait(&mut self, seconds: u64) {
        self.inner.wait(seconds)
    }

    fn say(&mut self, line: &str) {
        self.inner.say(line)
    }

    fn prompt(&mut self, id: &str, prompt: &str) {
        self.inner.prompt(id, prompt)
    }

    fn provider(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.inner.provider(request)
    }

    fn browser(&mut self, job: &crate::browser::Job) -> Option<Vec<serde_json::Value>> {
        self.asked += 1;
        self.inner.browser(job)
    }

    fn model(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.inner.model(request)
    }

    fn model_address(&mut self) -> Option<String> {
        self.inner.model_address()
    }
}

/// What `out` held before a check ran, and what had been asked of the app: where each list ended.
pub(super) struct Said {
    asked: usize,
    findings: usize,
    verified: usize,
    not_assessed: usize,
}

impl Said {
    pub(super) fn mark(out: &Outcome, asked: usize) -> Self {
        Said {
            asked,
            findings: out.findings.len(),
            verified: out.verified.len(),
            not_assessed: out.not_assessed.len(),
        }
    }

    /// The requirement ids the check named since `self`: found, credited, or not assessed.
    fn since(&self, out: &Outcome) -> std::collections::BTreeSet<String> {
        let mut ids = std::collections::BTreeSet::new();
        for f in &out.findings[self.findings..] {
            ids.extend(f.requirement_ids.iter().cloned());
        }
        for v in &out.verified[self.verified..] {
            ids.extend(v.requirement_ids.iter().cloned());
        }
        for (list, _) in &out.not_assessed[self.not_assessed..] {
            ids.extend(list.split(',').map(|id| id.trim().to_owned()));
        }
        ids.retain(|id| !id.is_empty());
        ids
    }

    /// Holds a check that speaks once it has asked: when it asked the app anything and named none
    /// of `speaks_to`, those are not assessed, "asked and never answered", rather than left out of
    /// the report; and sv-check's own tests stop there, so the check is fixed rather than
    /// covered for.
    pub(super) fn held(&self, out: &mut Outcome, check: &str, speaks_to: &[&str], asked: usize) {
        if asked == self.asked {
            return;
        }
        let named = self.since(out);
        if speaks_to.iter().any(|id| named.contains(*id)) {
            return;
        }
        // sv-check's own tests stop here, against the fake app, where every check's every path is
        // known. Not any debug build: `sv` built for the workspace's tests runs real apps in
        // Docker, and there a silent check is said in the report rather than ending the run.
        if cfg!(test) {
            panic!(
                "`{check}` asked the app {} time(s) and returned without naming any of \
                 {speaks_to:?}: a finding, a credit, or a not-assessed entry with its reason",
                asked - self.asked
            );
        }
        out.not_assessed.push((
            speaks_to.join(", "),
            format!(
                "A check asked the app about this and returned without saying what it found \
                 (`{check}`), so nothing about it is known from this run."
            ),
        ));
    }
}

/// Whether a check that asked the app something may come back without a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Silence {
    /// No: it names one of the requirements it speaks to, whatever it found (`Said::held`): the architecture
    /// assessment of 8 October 2026, item 8, which found four checks that returned without a word.
    IsAFault,
    /// Yes, as its answer: its rules are findings only (`tools/coverage.py`, the findings-only list), or it credits
    /// only what it can show, so saying nothing means nothing was found and nothing shown.
    IsAnAnswer,
}

/// Whether a check is asked of an app that a proxy signs people in for, which stackvet.toml says with
/// `identity-header` (ADR-171, point 6).
#[derive(Debug, Clone, Copy)]
pub(super) enum ByHeader {
    /// Asked there too.
    Asked,
    /// Left out: it tries a password, a sign-in form, or a session of the app's own, and such an app has none. What it
    /// speaks to is named in the one line that says so (`proxy_header::left_out`).
    LeftOut,
    /// Left out, and these of its requirements are asked by another check on such a run.
    LeftOutBut(&'static [&'static str]),
}

/// One check of the suite: what it is called, what it speaks to, and when it is asked.
#[derive(Clone, Copy)]
pub(super) struct Check {
    pub(super) name: &'static str,
    /// Every requirement it names, as a finding, a credit, or not assessed. For a check whose silence is an answer,
    /// only what is to be said when it is left out, which is often nothing.
    pub(super) speaks_to: &'static [&'static str],
    pub(super) silence: Silence,
    pub(super) by_header: ByHeader,
    /// Whether this run asks it, besides `by_header`. One it does not ask is not timed and not named.
    when: fn(&Run<'_>) -> bool,
    run: fn(&mut Counted<'_>, &mut Run<'_>, &mut Outcome),
}

type Asks = fn(&mut Counted<'_>, &mut Run<'_>, &mut Outcome);

/// A check that says what it found whenever it asked the app something.
pub(super) const fn speaks(
    name: &'static str,
    speaks_to: &'static [&'static str],
    by_header: ByHeader,
    run: Asks,
) -> Check {
    Check {
        name,
        speaks_to,
        silence: Silence::IsAFault,
        by_header,
        when: |_| true,
        run,
    }
}

/// A check whose silence is an answer. `speaks_to` is what is named when a proxy's header leaves it out.
pub(super) const fn may_say_nothing(
    name: &'static str,
    speaks_to: &'static [&'static str],
    by_header: ByHeader,
    run: Asks,
) -> Check {
    Check {
        silence: Silence::IsAnAnswer,
        ..speaks(name, speaks_to, by_header, run)
    }
}

impl Check {
    /// The same check, asked only when `when` holds.
    pub(super) const fn when(self, when: fn(&Run<'_>) -> bool) -> Check {
        Check { when, ..self }
    }

    /// The same check, asked only of an app held to level 3 (ADR-161).
    pub(super) const fn at_level_3(self) -> Check {
        self.when(|run| run.terms.level >= 3)
    }

    /// Runs the check, when this run asks it.
    pub(super) fn ask(&self, http: &mut Counted<'_>, run: &mut Run<'_>, out: &mut Outcome) {
        if !(self.when)(run) {
            return;
        }
        if let Some(left_out) = run.left_out.as_mut() {
            let but = match self.by_header {
                ByHeader::Asked => None,
                ByHeader::LeftOut => Some(&[][..]),
                ByHeader::LeftOutBut(others) => Some(others),
            };
            if let Some(but) = but {
                left_out.extend(self.speaks_to.iter().filter(|id| !but.contains(id)));
                return;
            }
        }
        held(
            self.name,
            self.speaks_to,
            self.silence,
            http,
            out,
            |http, out| {
                (self.run)(http, run, out);
            },
        );
    }
}

/// Runs `call`, timed so the report can say which check a slow suite spent its time in (backlog 0526), and held to
/// `silence`.
pub(super) fn held(
    name: &str,
    speaks_to: &[&str],
    silence: Silence,
    http: &mut Counted<'_>,
    out: &mut Outcome,
    call: impl FnOnce(&mut Counted<'_>, &mut Outcome),
) {
    let said = Said::mark(out, http.asked);
    let started = std::time::Instant::now();
    call(http, out);
    out.timings.push((
        format!("the check `{name}`"),
        u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    ));
    if silence == Silence::IsAFault {
        said.held(out, name, speaks_to, http.asked);
    }
}
