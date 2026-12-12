//! V14.2.5 in part: a private page asked for as a style sheet (ADR-162). Level 3 only, so asked only when
//! stackvet.toml holds the app to level 3 (ADR-161).
//!
//! A cache in front of an app (a content delivery network, a proxy) often keeps whatever is served at an address
//! ending in `.css`, whoever asked. An app that answers `/account.css` or `/account/sv-probe.css` with the signed-in
//! person's own `/account` page lets anyone who gets that person to open the address read the page back from the
//! cache: web cache deception. So each private page the first test user opens is asked for again, as that user, with a
//! style sheet's name added. The person's own page in reply is a finding. A refusal (a 3xx or a 4xx) at every address
//! is credited in part: the app's half of the requirement, on the pages listed. Whether a cache in front would keep such
//! an answer is the hosting account's setting, which `sv run` cannot see and ConfigVet reads (ADR-157).
//!
//! A 2xx that is not the person's page (a single-page app's shell, served at every address) is neither: the
//! requirement asks for a 404 or a 302 there, but nothing private was served. A server error or no answer is not a
//! refusal. Each is said as not assessed, so the credit rests only on 3xx and 4xx answers, which a crash never gives:
//! it is not in `RESTS_ON_A_REFUSAL`, and the crash guard's scenario shows a crash on any of these requests credits
//! nothing.

use super::*;

const REQUIREMENT: &str = "V14.2.5";

/// The addresses a private page is asked at: its own with `.css` added, and a style sheet's name under it; only the
/// latter for an address that ends in `/`. A query string stays at the end.
pub(super) fn as_style_sheets(path: &str) -> Vec<String> {
    let (page, query) = match path.split_once('?') {
        Some((page, query)) => (page, format!("?{query}")),
        None => (path, String::new()),
    };
    let mut addresses = Vec::new();
    if !page.ends_with('/') {
        addresses.push(format!("{page}.css{query}"));
    }
    addresses.push(format!(
        "{}/sv-probe.css{query}",
        page.strip_suffix('/').unwrap_or(page)
    ));
    addresses
}

/// `pages` are the private pages the first test user was shown opening that somebody not signed in could not.
pub(super) fn css_page_checks(
    http: &mut dyn Http,
    pages: &[String],
    a: &SignedIn,
    out: &mut Outcome,
) {
    if pages.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "Whether the app answers a private page's address with `.css` added with the private page: no page \
             listed under `private` in stackvet.toml was shown opening for a signed-in user and refused to \
             somebody not signed in, so there was no private page to ask for."
                .to_owned(),
        ));
        return;
    }
    let mut served = Vec::new();
    let mut other = Vec::new();
    let mut unanswered = Vec::new();
    let mut refused = Vec::new();
    let mut not_opened = Vec::new();
    let mut ids = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        // The person's own page, asked just before, as what an answer is read beside.
        let own = http.send(&get(&format!("css-page-{i}"), page, &a.session));
        let Some(own) = own.clone().filter(|r| (200..300).contains(&r.status)) else {
            not_opened.push(format!("{page} ({})", status(&own)));
            continue;
        };
        for (j, address) in as_style_sheets(page).into_iter().enumerate() {
            let id = format!("css-page-{i}-{j}");
            let answer = http.send(&get(&id, &address, &a.session));
            ids.push(id);
            match &answer {
                Some(r) if (200..300).contains(&r.status) && control::shows_page(&own, r) => {
                    served.push(address);
                }
                Some(r) if (200..300).contains(&r.status) => {
                    other.push(format!("{address} ({})", r.status));
                }
                Some(r) if (300..500).contains(&r.status) => {
                    refused.push(format!("{address} ({})", r.status));
                }
                _ => unanswered.push(format!("{address} ({})", status(&answer))),
            }
        }
    }
    if !not_opened.is_empty() {
        out.steps.push(format!(
            "asked for as a style sheet, not judged because the signed-in user's own page did not open just before: {}",
            not_opened.join(", ")
        ));
    }
    if !served.is_empty() {
        out.steps.push(format!(
            "asked a private page with `.css` added, and the signed-in user's own page came back at {}",
            served.join(", ")
        ));
        out.findings.push(finding_on(
            ids,
            &PRIVATE_PAGE_AS_STATIC_FILE,
            "A private page is served at an address ending in .css",
            Severity::Medium,
            format!(
                "Asked as a signed-in user, {} answered with that user's own private page. A cache in front of the \
                 app that keeps files ending in `.css`, as many do, would keep the page and give it to whoever asks \
                 for the address next: somebody who gets the person to open such a link can then read their page. \
                 ASVS asks for a 404 or a 302 when a file that does not exist is asked for.",
                served.join(", ")
            ),
        ));
        return;
    }
    if !other.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked as a signed-in user with a style sheet's name added to a private page's address, {} answered \
                 with a page that is not the user's own, such as the app's page shell. Nothing private was served, \
                 but ASVS asks for a 404 or a 302 when a file that does not exist is asked for, so this is not \
                 credited.",
                other.join(", ")
            ),
        ));
    }
    if !unanswered.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked as a signed-in user with a style sheet's name added to a private page's address, {} answered \
                 with a server error or not at all. That is not a refusal, so whether the app would serve the page \
                 there is not shown. Fix the error, and run it again.",
                unanswered.join(", ")
            ),
        ));
    }
    if !other.is_empty() || !unanswered.is_empty() {
        return;
    }
    if refused.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Whether the app answers a private page's address with `.css` added with the private page: the \
                 signed-in user's own page did not open just before it was to be asked ({}), so nothing was asked.",
                not_opened.join(", ")
            ),
        ));
        return;
    }
    out.steps.push(format!(
        "asked a private page with `.css` added, and each address was refused: {}",
        refused.join(", ")
    ));
    out.verified.push(
        crate::Verified::new(
            PRIVATE_PAGE_AS_STATIC_FILE.rule_id,
            PRIVATE_PAGE_AS_STATIC_FILE.requirement_ids,
            format!(
                "a private page's address with a style sheet's name added, asked as the signed-in user and refused \
                 ({}). Whether a cache in front of the app keeps answers by their address or by their type is the \
                 hosting account's setting, which `sv run` cannot see",
                refused.join(", ")
            ),
        )
        // The app's half of the requirement, on the pages listed; the cache's half is the hosting account's.
        .in_part(),
    );
}

#[cfg(test)]
#[path = "css_page_tests.rs"]
mod tests;
