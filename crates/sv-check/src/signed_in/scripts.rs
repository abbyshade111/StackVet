//! V3.5.7: the scripts the app's own pages load, asked for signed in and signed out (ADR-162). Level 3 only, so asked
//! only when stackvet.toml holds the app to level 3 (ADR-161).
//!
//! Another site's page can load any script with `<script src="https://the-app/assets/me.js">`, and the browser sends
//! the person's cookies with it. The script then runs on that site's page, so whatever it holds, that site can read:
//! cross-site script inclusion. ASVS asks that data needing authorization be kept out of script files.
//!
//! So the first test user's front page and private pages are read, and the scripts they load from the app's own site
//! (`<script src>`, at most five, in the part of each page the run keeps) are each asked for twice: as that user and
//! as somebody not signed in. A script that holds the text of the record the user saved (`OWNED_MARKER`), or the
//! user's own sign-in name where the stranger's copy does not, is a Medium finding. Every script the same both ways
//! is credited in part. A script that differs without either, or that only the user is given, or a server error or no
//! answer, is not assessed. The credit rests only on two 2xx answers with the same body, which a crash never gives: so
//! it is not in `RESTS_ON_A_REFUSAL`, and the crash guard's scenario shows a crash on any of these requests credits
//! nothing.

use super::*;

const REQUIREMENT: &str = "V3.5.7";

/// The most scripts asked for, across every page read.
const MOST_SCRIPTS: usize = 5;

/// A sign-in name shorter than this is not looked for: a short one turns up inside other text (a token, a hash) by
/// chance. The record's text is always looked for.
const SHORTEST_NAME: usize = 6;

/// `src` as a path on the app's own site, for a script in the page at `page`; `None` for one on another site, or one
/// that names no file (`data:`, `blob:`).
pub(super) fn own_path(page: &str, src: &str) -> Option<String> {
    let src = src.trim();
    let src = src.split('#').next().unwrap_or_default();
    if src.is_empty() || src.starts_with("//") || src.starts_with('\\') {
        return None;
    }
    // A scheme before any `/` or `?`: `https:` names a site, and which one is not known here; `data:` names none.
    if let Some(colon) = src.find(':')
        && !src[..colon].contains(['/', '?'])
    {
        return None;
    }
    if src.starts_with('/') {
        return Some(src.to_owned());
    }
    // Beside the page: `app.js` in `/notes/list` is `/notes/app.js`.
    let page = page.split(['?', '#']).next().unwrap_or_default();
    let folder = page.rfind('/').map_or("/", |i| &page[..=i]);
    Some(format!("{folder}{}", src.trim_start_matches("./")))
}

/// The scripts on the app's own site a page loads, in the order it loads them.
pub(super) fn own_scripts(page: &str, body: &str) -> Vec<String> {
    tags(body, "script")
        .iter()
        .filter_map(|tag| attribute(tag, "src"))
        .filter_map(|src| own_path(page, &src))
        .collect()
}

/// What of the user's own the user's copy of a script holds, said as the finding says it. `given` is what somebody
/// not signed in was given: a 2xx's body, `""` for a refusal, `None` for a server error or no answer. The record's
/// text is the user's wherever it turns up, so it is looked for whatever the stranger got. The name is looked for only
/// beside a stranger's copy that lacks it (a script may name every user the same way), and only when it is long
/// enough not to turn up by chance.
pub(super) fn held(
    mine: &str,
    given: Option<&str>,
    name: &str,
    marker: Option<&str>,
) -> Vec<&'static str> {
    let mut held = Vec::new();
    if marker.is_some_and(|m| mine.contains(m)) {
        held.push("the text of a record the user saved");
    }
    if name.chars().count() >= SHORTEST_NAME
        && mine.contains(name)
        && given.is_some_and(|g| !g.contains(name))
    {
        held.push("the user's own sign-in name");
    }
    held
}

/// `pages` are the private pages the first test user was shown opening that somebody not signed in could not; `name`
/// is that user's sign-in name; `marker` is the text of the record they saved, when they saved one.
pub(super) fn script_checks(
    http: &mut dyn Http,
    pages: &[String],
    signed_in_works: bool,
    name: &str,
    marker: Option<&str>,
    a: &SignedIn,
    out: &mut Outcome,
) {
    if !signed_in_works {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "Whether a script holds the signed-in user's data: the test user's sign-in was not shown working, so a \
             script asked for as that user would be asked for as nobody."
                .to_owned(),
        ));
        return;
    }
    let anonymous = Session::default();
    let mut scripts: Vec<String> = Vec::new();
    let mut read = Vec::new();
    let mut unread = Vec::new();
    // Pages whose scripts were missed: a private page that did not open (it opened earlier in the run), or any page
    // that answered with a server error or not at all. A front page the app refuses or sends elsewhere has none.
    let mut missed = Vec::new();
    let front = "/".to_owned();
    for (i, page) in std::iter::once(&front).chain(pages).enumerate() {
        let seen = http.send(&get(&format!("scripts-page-{i}"), page, &a.session));
        let Some(seen) = seen.clone().filter(|r| (200..300).contains(&r.status)) else {
            unread.push(format!("{page} ({})", status(&seen)));
            if *page != front
                || !seen
                    .as_ref()
                    .is_some_and(|r| (300..500).contains(&r.status))
            {
                missed.push(format!("{page} ({})", status(&seen)));
            }
            continue;
        };
        read.push(page.clone());
        for script in own_scripts(page, &seen.body) {
            if scripts.len() < MOST_SCRIPTS && !scripts.contains(&script) {
                scripts.push(script);
            }
        }
    }
    if !unread.is_empty() {
        out.steps.push(format!(
            "read the pages the signed-in user sees for the scripts they load; did not open: {}",
            unread.join(", ")
        ));
    }
    if !missed.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Read as the signed-in user for the scripts it loads, {} did not open, so those scripts were not \
                 asked for, and the scripts of the other pages alone are not credited.",
                missed.join(", ")
            ),
        ));
    }
    if scripts.is_empty() && !missed.is_empty() {
        return;
    }
    if scripts.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Whether a script holds the signed-in user's data: {} loaded no script from the app's own site in \
                 the first {} characters the run keeps of each, so there was no script to ask for.",
                if read.is_empty() {
                    "no page opened for the signed-in user, and so none".to_owned()
                } else {
                    read.join(", ")
                },
                crate::probes::KEPT_CHARS
            ),
        ));
        return;
    }

    let mut holding = Vec::new();
    let mut same = Vec::new();
    let mut differs = Vec::new();
    let mut refused = Vec::new();
    let mut unanswered = Vec::new();
    let mut ids = Vec::new();
    for (k, script) in scripts.iter().enumerate() {
        let (mine_id, theirs_id) = (format!("script-{k}-user"), format!("script-{k}-stranger"));
        let mine = http.send(&get(&mine_id, script, &a.session));
        let theirs = http.send(&get(&theirs_id, script, &anonymous));
        let Some(mine) = mine.clone().filter(|r| (200..300).contains(&r.status)) else {
            unanswered.push(format!("{script} ({} to the user)", status(&mine)));
            continue;
        };
        // What the stranger was given, when they were answered at all: a 2xx's body, or nothing for a refusal.
        let given: Option<&str> = match &theirs {
            Some(r) if (200..300).contains(&r.status) => Some(&r.body),
            Some(r) if (300..500).contains(&r.status) => Some(""),
            _ => None,
        };
        let held = held(&mine.body, given, name, marker);
        if !held.is_empty() {
            holding.push(format!("{script} ({})", held.join(" and ")));
            ids.extend([mine_id, theirs_id]);
            continue;
        }
        match &theirs {
            Some(r) if (200..300).contains(&r.status) && r.body == mine.body => {
                same.push(script.clone());
                ids.extend([mine_id, theirs_id]);
            }
            Some(r) if (200..300).contains(&r.status) => differs.push(script.clone()),
            Some(r) if (300..500).contains(&r.status) => {
                refused.push(format!("{script} ({})", r.status));
            }
            _ => unanswered.push(format!(
                "{script} ({} to somebody not signed in)",
                status(&theirs)
            )),
        }
    }
    if !holding.is_empty() {
        out.steps.push(format!(
            "asked for the scripts the app's pages load, as the signed-in user and as nobody, and the user's copy held \
             their own data: {}",
            holding.join(", ")
        ));
        out.findings.push(finding_on(
            ids,
            &SCRIPT_HOLDS_PRIVATE_DATA,
            "A script holds the signed-in user's own data",
            Severity::Medium,
            format!(
                "Asked for as the signed-in user, {} held the user's own data, which somebody not signed in was not \
                 given. Another site's page can load a script with the person's cookies and read what it holds, so \
                 ASVS asks that data needing authorization be kept out of script files.",
                holding.join(", ")
            ),
        ));
        return;
    }
    if !differs.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "{} came back different to the signed-in user than to somebody not signed in, with neither the \
                 user's sign-in name nor a record they saved in it. Something in it depends on who asks, and whether \
                 that is private is not shown.",
                differs.join(", ")
            ),
        ));
    }
    if !refused.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "{} opened for the signed-in user and was refused to somebody not signed in, with neither the user's \
                 sign-in name nor a record they saved in it. A script given only to the signed-in user may hold \
                 something of theirs that was not looked for, so it is not credited.",
                refused.join(", ")
            ),
        ));
    }
    if !unanswered.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Asked for as the signed-in user and as somebody not signed in, {} answered with an error or not at \
                 all, so what it holds for each was not set side by side. Fix the error, and run it again.",
                unanswered.join(", ")
            ),
        ));
    }
    if !missed.is_empty()
        || !differs.is_empty()
        || !refused.is_empty()
        || !unanswered.is_empty()
        || same.is_empty()
    {
        return;
    }
    out.steps.push(format!(
        "asked for the scripts the app's pages load, as the signed-in user and as nobody, and each was the same: {}",
        same.join(", ")
    ));
    out.verified.push(
        crate::Verified::new(
            SCRIPT_HOLDS_PRIVATE_DATA.rule_id,
            SCRIPT_HOLDS_PRIVATE_DATA.requirement_ids,
            format!(
                "the scripts loaded by {} (from the app's own site, in the first {} characters of each page, at most \
                 {MOST_SCRIPTS}), each the same for the signed-in user as for somebody not signed in: {}",
                read.join(", "),
                crate::probes::KEPT_CHARS,
                same.join(", ")
            ),
        )
        // The scripts of the pages read, as far as the run keeps them; a script another script loads is not asked.
        .in_part(),
    );
}

#[cfg(test)]
#[path = "scripts_tests.rs"]
mod tests;
