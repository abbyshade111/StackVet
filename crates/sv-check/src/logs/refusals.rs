//! V16.3.2: the refusals a run caused, looked for in the app's output (ADR-188).
//!
//! There are two kinds, and they are usually two lines of an app's code: somebody not signed in asking for a private
//! page, and somebody signed in asking for what is not theirs. The credit is whole only when both were seen.

use super::{KeptLine, LogOutcome, Markers, between, elsewhere, records_status};
use std::collections::BTreeSet;

const RULE: &str = "probe.authorization-failure-logged";
const REQUIREMENT: &str = "V16.3.2";

/// One kind of refusal, as the app's output has it.
#[derive(Default)]
struct Kind {
    /// The pages refused, and those whose refusal was found with its status, by their place in the list planted.
    refused: BTreeSet<usize>,
    logged: BTreeSet<usize>,
    /// The status and the words for how the first was tied to its request, where found with its status.
    recorded: Option<(u16, &'static str)>,
    /// The status of the first request found, its refusal recorded or not.
    mentioned: Option<u16>,
}

impl Kind {
    /// The marker alone shows the request reached a log; the refusal status on the same line is what makes it a
    /// record of the *authorization* decision rather than of traffic. Both, or nothing.
    fn found(
        &mut self,
        what: &str,
        page: usize,
        status: u16,
        how: &'static str,
        line: &str,
        out: &mut LogOutcome,
    ) {
        out.lines.push(KeptLine::new(
            &format!("{what}, answered {status} ({REQUIREMENT})"),
            line,
        ));
        self.mentioned.get_or_insert(status);
        if records_status(line, status) {
            self.logged.insert(page);
            self.recorded.get_or_insert((status, how));
        }
    }

    fn of_strangers(markers: &Markers, log: &str, out: &mut LogOutcome) -> Self {
        let mut kind = Kind::default();
        for (marker, status, page) in &markers.refused_requests {
            kind.refused.insert(*page);
            if let Some(line) = log.lines().find(|l| l.contains(marker.as_str())) {
                let how = if marker.contains("-denied") {
                    "with a marker as the last part of its path"
                } else {
                    "with a marker after `?` in its address"
                };
                kind.found(
                    "the refused private-page request",
                    *page,
                    *status,
                    how,
                    line,
                    out,
                );
            }
        }
        kind
    }

    fn of_the_test_user(markers: &Markers, log: &str, out: &mut LogOutcome) -> Self {
        let mut kind = Kind::default();
        for (page, r) in markers.refused_signed_in.iter().enumerate() {
            kind.refused.insert(page);
            // Between its two marked requests, a line is the refusal's when it carries the page's address and the
            // status: a line of the app's own about something else has neither.
            let inside = between(log, &r.window).and_then(|lines| {
                (lines.into_iter()).find(|l| {
                    l.contains(r.window.login_path.as_str()) && records_status(l, r.status)
                })
            });
            let marked = r
                .marker
                .as_ref()
                .and_then(|m| log.lines().find(|l| l.contains(m.as_str())));
            let (line, how) = match (inside, marked) {
                (Some(line), _) => (line, "between two marked requests"),
                (None, Some(line)) => (line, "with a marker after `?` in its address"),
                (None, None) => continue,
            };
            kind.found(
                "the admin-page request refused to a signed-in user",
                page,
                r.status,
                how,
                line,
                out,
            );
        }
        kind
    }

    fn every_one_logged(&self) -> bool {
        self.logged.len() == self.refused.len()
    }

    /// "4 private pages requested by ..., which the app refused with 302: its output carried ...".
    fn words(&self, page: &str, by: &str, tied: &str) -> Option<String> {
        let (status, how) = self.recorded?;
        let (logged, refused) = (self.logged.len(), self.refused.len());
        let (s, whose) = if logged == 1 {
            ("", "that".to_owned())
        } else {
            ("s", format!("each page's, of the {refused} refused,"))
        };
        Some(format!(
            "{logged} {page} page{s} requested by {by}, {how}, which the app refused with {status}: its output carried \
             {whose} {tied} on a line that also carried the refusal's status"
        ))
    }
}

pub(super) fn refusals_logged(markers: &Markers, log: &str, out: &mut LogOutcome) {
    let strangers = Kind::of_strangers(markers, log, out);
    let signed_in = Kind::of_the_test_user(markers, log, out);
    for (kind, what) in [
        (&strangers, "the refused private-page request"),
        (&signed_in, "an admin page refused to a signed-in user"),
    ] {
        if kind.refused.is_empty() {
            continue;
        }
        out.steps.push(format!(
            "the app's output recorded {what}: {}",
            match (kind.recorded, kind.mentioned) {
                (Some(_), _) => "yes, with the status",
                (None, Some(_)) => "the request, but no refusal status",
                _ => "no",
            }
        ));
    }

    let by_stranger = strangers.words("private", "somebody not signed in", "marker");
    let by_user = signed_in.words(
        "admin",
        "the ordinary test user, signed in",
        "address or marker",
    );
    if by_stranger.is_some() || by_user.is_some() {
        // Every page listed is asked; one private page is one sample (ADR-053, Later), and so is one kind of refusal.
        let whole = strangers.refused.len() >= 2
            && strangers.every_one_logged()
            && !signed_in.refused.is_empty()
            && signed_in.every_one_logged();
        let by_stranger = by_stranger.unwrap_or_else(|| {
            "no refusal of somebody not signed in was found in the app's output with its status"
                .to_owned()
        });
        let by_user = by_user.unwrap_or_else(|| not_seen(markers));
        out.verified.push(
            crate::Verified::new(RULE, &[REQUIREMENT], format!("{by_stranger}; {by_user}"))
                .in_part_if(!whole),
        );
    } else if let Some(status) = strangers.mentioned.or(signed_in.mentioned) {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "The app's output recorded the request this run made to a private page, but the \
                 line does not carry the {status} the app answered it with, so it reads as a \
                 record of traffic rather than of an authorization decision."
            ),
        ));
    } else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            elsewhere("The refused request this run made was not in the app's output."),
        ));
    }
}

#[cfg(test)]
#[path = "refusals_tests.rs"]
mod refusals_tests;

/// Why nothing is said of somebody signed in being refused.
fn not_seen(markers: &Markers) -> String {
    if markers.admin_pages == 0 {
        "nobody signed in was refused a page, because stackvet.toml lists no admin page (`admin` under \
         `[stack.run.users]`) for the ordinary test user to ask for, so whether such a refusal is logged is not known"
            .to_owned()
    } else if markers.refused_signed_in.is_empty() {
        "no admin page was shown refused to the ordinary test user while signed in, so whether such a refusal is \
         logged is not known"
            .to_owned()
    } else {
        "the ordinary test user, signed in, was refused an admin page, and that refusal was not found in the app's \
         output with its status"
            .to_owned()
    }
}
