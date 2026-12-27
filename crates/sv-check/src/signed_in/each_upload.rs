//! Every upload route stackvet.toml names, each run through the same checks (backlog 0232, part D, the owner's choice of
//! 16 October 2026). A finding on any route counts, as each check reports it. A credit stands only when every route gave
//! it, for the same check and requirements; one some routes gave and others did not is withheld, with which said so.
//! With one route nothing changes: the checks run as they always have.
//!
//! Every route after the first sends its requests under ids of its own (backlog 0939). The checks give their requests
//! fixed ids, so two routes sent under the same ones, and the report, which looks an id up and takes the first
//! request kept under it, quoted the first route's request and answer for a finding on the second. The first route
//! keeps the ids it always had: saved reports and tests name them.

use super::*;
use std::collections::BTreeSet;
use sv_manifest::UploadSection;

/// What marks a request as one sent to an upload route after the first, before the route's number.
const ROUTE_MARK: &str = "-route-";

/// What the route at `position` in stackvet.toml's list, counted from 0, adds to the id of each request sent to it:
/// nothing for the first, `-route-2` for the second.
fn route_suffix(position: usize) -> String {
    if position == 0 {
        String::new()
    } else {
        format!("{ROUTE_MARK}{}", position + 1)
    }
}

/// `id` as the check that sent it wrote it: without the end a later upload route added. The lists of requests a
/// credit or a finding rests on (`RESTS_ON_A_REFUSAL`, `RAISED_ON_A_REFUSAL`) name requests as the checks write
/// them, so a crash on a second route's request is matched through this.
pub(super) fn without_route(id: &str) -> &str {
    match id.rsplit_once(ROUTE_MARK) {
        Some((written, number))
            if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) =>
        {
            written
        }
        _ => id,
    }
}

/// The run's connection as one upload route after the first uses it: each request to the app goes out with the
/// route's `suffix` at the end of its id, and its answer comes back under the id the check asked with, so the check
/// reads it as it always has. `sent` is every id a check asked under, for `on_each_upload` to rename in what the
/// route found. Everything that is not a request to the app is passed on as it is.
struct Routed<'a> {
    inner: &'a mut dyn Http,
    suffix: String,
    sent: BTreeSet<String>,
}

impl Routed<'_> {
    fn renamed(&mut self, request: &ProbeRequest) -> ProbeRequest {
        self.sent.insert(request.id.clone());
        let mut request = request.clone();
        request.id.push_str(&self.suffix);
        request
    }

    fn all_renamed(&mut self, requests: &[ProbeRequest]) -> Vec<ProbeRequest> {
        requests.iter().map(|r| self.renamed(r)).collect()
    }

    /// `answers` to `asked`, each under the id its request was asked with.
    fn as_asked(
        asked: &[ProbeRequest],
        answers: Vec<Option<ProbeResponse>>,
    ) -> Vec<Option<ProbeResponse>> {
        answers
            .into_iter()
            .zip(asked)
            .map(|(answer, request)| {
                answer.map(|mut answer| {
                    answer.id.clone_from(&request.id);
                    answer
                })
            })
            .collect()
    }
}

impl Http for Routed<'_> {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        let renamed = self.renamed(request);
        let mut answer = self.inner.send(&renamed)?;
        answer.id.clone_from(&request.id);
        Some(answer)
    }

    fn send_together(&mut self, requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        let renamed = self.all_renamed(requests);
        let answers = self.inner.send_together(&renamed)?;
        Some(Self::as_asked(requests, answers))
    }

    fn send_in_turn(&mut self, requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        let renamed = self.all_renamed(requests);
        let answers = self.inner.send_in_turn(&renamed)?;
        Some(Self::as_asked(requests, answers))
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

    // The prompt is kept beside the answer to the request with this id, so it goes under the id the request will.
    fn prompt(&mut self, id: &str, prompt: &str) {
        self.inner.prompt(&format!("{id}{}", self.suffix), prompt)
    }

    fn provider(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.inner.provider(request)
    }

    fn browser(&mut self, job: &crate::browser::Job) -> Option<Vec<serde_json::Value>> {
        self.inner.browser(job)
    }

    fn model(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        self.inner.model(request)
    }

    fn model_address(&mut self) -> Option<String> {
        self.inner.model_address()
    }
}

/// Adds `suffix` to each of `evidence` that is one of the ids `sent`: the requests this route sent, and not one sent
/// before the routes were run (a sign-in, say), which is kept under the id it had.
fn rename(evidence: &mut [String], sent: &BTreeSet<String>, suffix: &str) {
    for id in evidence.iter_mut().filter(|id| sent.contains(*id)) {
        id.push_str(suffix);
    }
}

/// `title` with the upload route at `path` named at its end: as the title's subject, or after the subject it
/// already names (a kind of file, say).
fn at_route(title: &str, path: &str) -> String {
    let route = format!("at the upload route `{}`", crate::finding::place(path));
    if title.contains(": ") {
        format!("{title}, {route}")
    } else {
        crate::finding::naming(title, &route)
    }
}

/// Runs `check` on each of `routes`, into `out`, and then keeps each credit the routes gave only when every route it
/// `applies` to gave it. A route it does not apply to (one that says it unpacks no archives, for the archive check) is
/// still run, so what it says is shown, and holds no credit back.
///
/// `check` asks through the connection it is handed, never one of its own: for a route after the first that is
/// `http` sending under that route's ids, and what the route found and was credited then names those.
pub(super) fn on_each_upload(
    http: &mut dyn Http,
    routes: &[UploadSection],
    applies: impl Fn(&UploadSection) -> bool,
    out: &mut Outcome,
    mut check: impl FnMut(&mut dyn Http, &UploadSection, &mut Outcome),
) {
    let [first, ..] = routes else {
        return;
    };
    if routes.len() == 1 {
        check(http, first, out);
        return;
    }
    let mut earned: Vec<Vec<crate::Verified>> = Vec::new();
    let mut counted: Vec<&UploadSection> = Vec::new();
    for (position, route) in routes.iter().enumerate() {
        out.steps
            .push(format!("the upload route `{}`:", route.path));
        let before = out.verified.len();
        let found_before = out.findings.len();
        let mut routed = Routed {
            inner: &mut *http,
            suffix: route_suffix(position),
            sent: BTreeSet::new(),
        };
        check(&mut routed, route, out);
        let Routed { suffix, sent, .. } = routed;
        // Each route's findings say which route, or two routes with the same fault would have one title, and so
        // one review verdict for both (backlog 0935, ADR-168). With one route the titles are as they always were.
        for finding in &mut out.findings[found_before..] {
            finding.title = at_route(&finding.title, &route.path);
            rename(&mut finding.evidence, &sent, &suffix);
        }
        let mut gave: Vec<crate::Verified> = out.verified.drain(before..).collect();
        for credit in &mut gave {
            rename(&mut credit.evidence, &sent, &suffix);
        }
        if applies(route) {
            earned.push(gave);
            counted.push(route);
        }
    }
    let routes = counted;
    let paths: Vec<String> = routes.iter().map(|r| format!("`{}`", r.path)).collect();
    // Each credit, by its check and requirements, once, in the order the routes first gave it.
    let mut keys: Vec<(String, Vec<String>)> = Vec::new();
    for credit in earned.iter().flatten() {
        let key = (credit.check_id.clone(), credit.requirement_ids.clone());
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    for (check_id, ids) in keys {
        let gave: Vec<Option<&crate::Verified>> = earned
            .iter()
            .map(|e| {
                e.iter()
                    .find(|c| c.check_id == check_id && c.requirement_ids == ids)
            })
            .collect();
        if gave.iter().all(Option::is_some) {
            let credits: Vec<&crate::Verified> = gave.into_iter().flatten().collect();
            // In part when any route's was: the merged credit is a copy of one that was, if one was.
            let mut merged = (*credits.iter().find(|c| c.in_part).unwrap_or(&credits[0])).clone();
            merged.scope = if routes.len() == 1 {
                format!(
                    "{} (on {}, the one upload route it applies to)",
                    merged.scope, paths[0]
                )
            } else {
                format!(
                    "{} (on each of the {} upload routes: {})",
                    merged.scope,
                    routes.len(),
                    paths.join(", ")
                )
            };
            merged.evidence = credits
                .iter()
                .flat_map(|c| c.evidence.iter().cloned())
                .collect();
            out.verified.push(merged);
        } else {
            let missing: Vec<&str> = routes
                .iter()
                .zip(&gave)
                .filter(|(_, g)| g.is_none())
                .map(|(r, _)| r.path.as_str())
                .collect();
            out.not_assessed.push((
                ids.join(", "),
                format!(
                    "`{check_id}` held on some of the upload routes and was not credited on {}, so it is not \
                     credited on any: every route stackvet.toml names must hold.",
                    missing
                        .iter()
                        .map(|p| format!("`{p}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }
}

#[cfg(test)]
#[path = "each_upload_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "each_upload_ids_tests.rs"]
mod ids_tests;
