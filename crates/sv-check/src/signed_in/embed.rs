//! V3.5.8: a private page asked for the way another site embeds it (ADR-162). Level 3 only, so asked only when
//! stackvet.toml holds the app to level 3 (ADR-161).
//!
//! Another site can put `<img src="https://the-app/account">` on its own page. The browser then asks the app for the
//! page with the person's cookies, and marks the request with `Sec-Fetch-Site: cross-site`, `Sec-Fetch-Mode: no-cors`,
//! and `Sec-Fetch-Dest: image`. ASVS asks that a private resource be loaded that way only when intended, and names two
//! defenses: the app refusing such a request, read from those headers, or the app answering with
//! `Cross-Origin-Resource-Policy: same-origin` (or `same-site`), which tells the browser to hand the other site nothing.
//!
//! So each private page the first test user opens is asked for as that user, first with `Sec-Fetch-Site: same-origin`
//! (the control: the app's own page asking, which must be served, so an app that refuses anything carrying these
//! headers is not credited for it), then with `cross-site`. Refused (a 3xx or a 4xx), or served with that header, is
//! credited in part: the pages listed, with one kind of embedding. Served showing the page with neither is a Low
//! finding. A 2xx that is not the page, a server error, or no answer, is not assessed. The credit rests only on a 3xx or
//! 4xx, or on a 2xx that carries the header, which a crash never gives: so it is not in `RESTS_ON_A_REFUSAL`, and the
//! crash guard's scenario shows a crash on any of these requests credits nothing.

use super::*;

const REQUIREMENT: &str = "V3.5.8";

/// The headers a browser sends for an image another site's page shows, with `site` as `Sec-Fetch-Site`.
fn embedded_by(site: &str) -> [(String, String); 3] {
    [
        ("Sec-Fetch-Site".to_owned(), site.to_owned()),
        ("Sec-Fetch-Mode".to_owned(), "no-cors".to_owned()),
        ("Sec-Fetch-Dest".to_owned(), "image".to_owned()),
    ]
}

/// Whether `answer` tells the browser to give its body to no other site.
pub(super) fn keeps_to_its_site(answer: &ProbeResponse) -> bool {
    answer
        .header("cross-origin-resource-policy")
        .map(|v| v.trim().to_ascii_lowercase())
        .is_some_and(|v| v == "same-origin" || v == "same-site")
}

/// `pages` are the private pages the first test user was shown opening that somebody not signed in could not.
pub(super) fn embed_checks(http: &mut dyn Http, pages: &[String], a: &SignedIn, out: &mut Outcome) {
    if pages.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "Whether another site can embed a private page: no page listed under `private` in stackvet.toml was \
             shown opening for a signed-in user and refused to somebody not signed in, so there was no private \
             page to ask for."
                .to_owned(),
        ));
        return;
    }
    let mut embeddable = Vec::new();
    let mut kept = Vec::new();
    let mut other = Vec::new();
    let mut unanswered = Vec::new();
    let mut controls_refused = Vec::new();
    let mut ids = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let mut control = get(&format!("embed-{i}-same-site"), page, &a.session);
        control.headers.extend(embedded_by("same-origin"));
        let own = http.send(&control);
        let Some(own) = own.clone().filter(|r| (200..300).contains(&r.status)) else {
            controls_refused.push(format!("{page} ({})", status(&own)));
            continue;
        };
        let id = format!("embed-{i}");
        let mut request = get(&id, page, &a.session);
        request.headers.extend(embedded_by("cross-site"));
        let answer = http.send(&request);
        ids.push(id);
        match &answer {
            Some(r) if (200..300).contains(&r.status) && keeps_to_its_site(r) => {
                kept.push(format!(
                    "{page} (served with Cross-Origin-Resource-Policy: {})",
                    r.header("cross-origin-resource-policy")
                        .unwrap_or_default()
                        .trim()
                ));
            }
            Some(r) if (200..300).contains(&r.status) && control::shows_page(&own, r) => {
                embeddable.push(page.clone());
            }
            Some(r) if (200..300).contains(&r.status) => {
                other.push(format!("{page} ({})", r.status));
            }
            Some(r) if (300..500).contains(&r.status) => {
                kept.push(format!("{page} (refused, {})", r.status));
            }
            _ => unanswered.push(format!("{page} ({})", status(&answer))),
        }
    }
    if !controls_refused.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked as the signed-in user with the headers a browser sends when the app's own page loads it \
                 (`Sec-Fetch-Site: same-origin`), {} did not open, so a refusal of another site's request there \
                 would show nothing: the app may refuse anything carrying these headers.",
                controls_refused.join(", ")
            ),
        ));
    }
    if !embeddable.is_empty() {
        out.steps.push(format!(
            "asked a private page as another site's image would, and it was served with nothing keeping it from \
             that site: {}",
            embeddable.join(", ")
        ));
        out.findings.push(finding_on(
            ids,
            &PRIVATE_PAGE_EMBEDDABLE,
            "Another site can load a private page",
            Severity::Low,
            format!(
                "Asked as a signed-in user with the headers a browser sends when another site's page loads it as \
                 an image (`Sec-Fetch-Site: cross-site`, `Sec-Fetch-Mode: no-cors`, `Sec-Fetch-Dest: image`), {} \
                 served the user's own page, with no `Cross-Origin-Resource-Policy: same-origin` to stop the \
                 browser handing it over. ASVS asks that a private resource be loaded by another site only when \
                 intended. A browser's default for cookies (`SameSite=Lax`) keeps many such requests from carrying \
                 the session, which is why this is Low.",
                embeddable.join(", ")
            ),
        ));
        return;
    }
    if !other.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked as the signed-in user the way another site's image would be, {} answered with a page that \
                 is not the user's own and with no `Cross-Origin-Resource-Policy`. Nothing private was served, but \
                 it is not a refusal, so this is not credited.",
                other.join(", ")
            ),
        ));
    }
    if !unanswered.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked as the signed-in user the way another site's image would be, {} answered with a server error \
                 or not at all. That is not a refusal, so whether another site can load the page is not shown. Fix \
                 the error, and run it again.",
                unanswered.join(", ")
            ),
        ));
    }
    if !other.is_empty() || !unanswered.is_empty() || kept.is_empty() {
        return;
    }
    out.steps.push(format!(
        "asked a private page as another site's image would, and the app kept it from that site: {}",
        kept.join(", ")
    ));
    out.verified.push(
        crate::Verified::new(
            PRIVATE_PAGE_EMBEDDABLE.rule_id,
            PRIVATE_PAGE_EMBEDDABLE.requirement_ids,
            format!(
                "a private page asked as the signed-in user, the way another site's image would be, and kept from \
                 that site: {}; the same request from the app's own page was served",
                kept.join(", ")
            ),
        )
        // The pages listed, with one kind of embedding (an image); a video, a script, or a frame is not asked.
        .in_part(),
    );
}

#[cfg(test)]
#[path = "embed_tests.rs"]
mod tests;
