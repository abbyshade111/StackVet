//! What has to be so before the first signed-in check: the accounts made, the private pages refused to a stranger, and A
//! signed in and shown to be.
//!
//! These steps are the setup every check rests on, so they are not entries of `suite::CHECKS`: when one of them does not
//! hold, none of those can say anything, and the reason is said here once.

use super::guard::{Counted, Silence, held};
use super::suite::Run;
use super::*;

/// Signs the test users up and A in, asking as nobody first. `None` when nothing a signed-in user can do can be asked,
/// with why in `out`.
pub(super) fn begin<'a>(
    http: &mut Counted<'_>,
    users: &'a UsersSection,
    accounts: &'a Accounts,
    seeded: bool,
    terms: Terms<'a>,
    oauth_client: Option<&'a sv_manifest::OauthClientSection>,
    out: &mut Outcome,
) -> Option<Run<'a>> {
    let problems = users.problems();
    if !problems.is_empty() {
        out.not_assessed.push((
            "V8.2.1, V8.2.2, V7.2.4, V7.4.1, V3.5.1, V14.3.2, V7.4.4".to_owned(),
            format!(
                "[stack.run.users] in stackvet.toml cannot be used: {}.",
                problems.join("; ")
            ),
        ));
        return None;
    }
    // A run of an app a proxy signs people in for (ADR-171, point 6): the run is the proxy.
    let left_out: Option<Vec<&'static str>> = users.identity_header.as_ref().map(|_| Vec::new());
    if let Some(header) = &users.identity_header {
        out.log_markers.signed_in_by_a_proxy = true;
        out.steps.push(format!(
            "stackvet.toml says a proxy signs people in and names who is asking in `{header}`: inside the fence \
             nothing is in front of the app, so each request made as a test user carried that header. Whether \
             only the proxy can reach the app was not checked"
        ));
    }
    // The Secure attribute cannot be judged here at all, and saying so beats a finding every app
    // would get: inside the fence the app is reached over plain HTTP.
    out.not_assessed.push((
        "V3.3.1".to_owned(),
        "Whether cookies carry Secure: the app was reached over plain HTTP inside the fence, where \
         many apps rightly leave it off. Check the production settings."
            .to_owned(),
    ));

    // A sign-up citing a value the seed did not print is sent as written, and says so (backlog 0536).
    if let Some(signup) = &users.signup {
        let missing: Vec<String> = seed_names(signup)
            .into_iter()
            .filter(|name| !accounts.seed_values.contains_key(name))
            .collect();
        if !missing.is_empty() {
            out.steps.push(format!(
                "the sign-up cites {}, which the seed did not print as a `NAME=value` line, so each sign-up is sent \
                 with the placeholder as written",
                missing
                    .iter()
                    .map(|n| format!("`{{seed:{n}}}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    // What A's sign-up answered, for the reason when A then cannot open a private page (backlog 0599).
    let mut signed_up_a: Option<String> = None;
    if !seeded && let Some(signup) = &users.signup {
        for (who, account) in [("a", &accounts.a), ("b", &accounts.b)] {
            let response = sign_up(http, users, signup, who, account);
            out.steps.push(format!(
                "signed up {} ({})",
                who.to_uppercase(),
                status(&response)
            ));
            if who == "a" {
                signed_up_a = Some(signed_up(signup, response.as_ref(), account));
            }
        }
    }

    // 1. Private pages, as nobody. This needs no account, so it runs whatever happens next.
    //    A page that answers exactly as the front page does is the app's page shell: a single-page
    //    app sends everybody the same page and draws it in the browser from what it fetches after.
    //    That answer is neither the private page served nor refused, so the page is set aside here
    //    and every check after this one is given the private pages that are left.
    let anonymous = Session::default();
    let front = http.send(&get("front-anonymous", "/", &anonymous));
    let mut served_anonymously = Vec::new();
    let mut shells = Vec::new();
    for path in &users.private {
        let response = http.send(&get("private-anonymous", path, &anonymous));
        if is_page_shell(&response, &front) {
            shells.push(path.clone());
        } else if let Some(page) = response.filter(|r| (200..300).contains(&r.status)) {
            served_anonymously.push((path.clone(), page));
        }
    }
    let judged = if shells.is_empty() {
        std::borrow::Cow::Borrowed(users)
    } else {
        out.steps.push(
            format!(
                "{} answered exactly as the front page does, so not judged: {}",
                shells.join(", "),
                if shells.len() == 1 {
                    "it is"
                } else {
                    "they are"
                }
            ) + " the app's page shell",
        );
        std::borrow::Cow::Owned(UsersSection {
            private: users
                .private
                .iter()
                .filter(|p| !shells.contains(p))
                .cloned()
                .collect(),
            ..users.clone()
        })
    };
    let users: &UsersSection = &judged;
    if !shells.is_empty() && users.private.is_empty() {
        out.not_assessed.push((
            PRIVATE_PAGE.requirement_ids.join(", "),
            format!(
                "Every private page ({}) answered somebody not signed in exactly as the front page \
                 does: the app's page shell, which a single-page app sends everybody and fills in \
                 the browser. Whether the page is private is decided by what the browser fetches \
                 next. List those addresses (`/api/me`, for example) under `private` in \
                 stackvet.toml, and they are asked instead.",
                shells.join(", ")
            ),
        ));
    }

    // The sign-in page asked for twice, as two strangers: one anti-forgery token for everybody is no
    //     token at all. This needs no account either.
    held(
        "shared_token_check",
        &[],
        Silence::IsAnAnswer,
        http,
        out,
        |http, out| shared_token_check(http, users, out),
    );

    // 2. Signing in, and showing it worked. Without this every check below would be comparing
    //    refusals to refusals.
    let Some(a) = sign_in(http, users, "a", &accounts.a, &mut out.steps) else {
        let pages: Vec<String> = served_anonymously.into_iter().map(|(p, _)| p).collect();
        out.findings.extend(served_without_signing_in(&pages));
        out.not_assessed.push((
            "V8.2.1, V8.2.2, V7.2.4, V7.4.1, V3.5.1, V3.3.2, V3.3.4, V14.3.2, V7.4.4".to_owned(),
            "Signing in as the first test user got no answer from the app.".to_owned(),
        ));
        return None;
    };
    // A page served to somebody not signed in is read beside the same page served to the signed-in user (backlog
    // 0560, ADR-119): a sign-in form served with 200 at the private address is a 2xx too. Without the user's own
    // page to read it beside, it is a finding as before.
    // Every page served to somebody not signed in, judged or not: none of them is credited below.
    let served_anonymously: Vec<String> = {
        let mut opened = Vec::new();
        let mut unlike = Vec::new();
        let paths = served_anonymously.iter().map(|(p, _)| p.clone()).collect();
        for (i, (path, page)) in served_anonymously.into_iter().enumerate() {
            let own = http.send(&get(&format!("private-a-beside-{i}"), &path, &a.session));
            match own.filter(|r| (200..300).contains(&r.status)) {
                Some(own) if !control::shows_page(&own, &page) => unlike.push(path),
                _ => opened.push(path),
            }
        }
        out.findings.extend(served_without_signing_in(&opened));
        if !unlike.is_empty() {
            out.not_assessed.push((
            PRIVATE_PAGE.requirement_ids.join(", "),
            format!(
                "Asked as somebody not signed in, {} answered 200 with a page that shows little of \
                 what the signed-in user was served there, such as a sign-in form served with 200 \
                 rather than a redirect to one. It is neither a finding nor a refusal.",
                unlike.join(", ")
            ),
        ));
        }
        paths
    };
    let confirm_path = users.private.first().cloned();
    let signed_in_works = match &confirm_path {
        Some(path) => {
            let response = http.send(&get("private-a", path, &a.session));
            let works = ok(&response) && !served_anonymously.contains(path);
            out.steps.push(format!(
                "signed in as A and opened {path} ({})",
                status(&response)
            ));
            works
        }
        None => false,
    };
    if confirm_path.is_some() && !signed_in_works && served_anonymously.is_empty() {
        if a.limited {
            // Not the sign-in request, the accounts, or the page: the app's limit refused it, and
            // `run_with` says so, with what to change, once the run is over.
            out.steps.push(
                "signing in as A was refused by the app's limit on sign-in attempts".to_owned(),
            );
            return None;
        }
        out.not_assessed.push((
            NEEDS_A_SESSION.to_owned(),
            format!(
                "Signing in as the first test user did not open {} — the sign-in request, the \
                 accounts, or the page is not what stackvet.toml says — so nothing here can say \
                 what a signed-in user can do. To tell which: {}{}.",
                confirm_path.as_deref().unwrap_or(""),
                a.answer,
                signed_up_a
                    .as_deref()
                    .map(|said| format!("; before that, {said}"))
                    .unwrap_or_default()
            ),
        ));
        return None;
    }
    // Each private page after the first opened as A too (backlog 0561, ADR-119): a listed address that refuses
    // everybody, a wrong path or a page that needs a role A lacks, is refused to a stranger as well, and that
    // shows nothing about whether it is private.
    let refused_to_a: Vec<String> = if signed_in_works && served_anonymously.is_empty() {
        users
            .private
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(i, path)| {
                let response = http.send(&get(&format!("private-a-also-{i}"), path, &a.session));
                (!ok(&response)).then(|| format!("{path} ({})", status(&response)))
            })
            .collect()
    } else {
        Vec::new()
    };
    if !refused_to_a.is_empty() {
        out.not_assessed.push((
            PRIVATE_PAGE.requirement_ids.join(", "),
            format!(
                "{} refused the signed-in user as well as somebody not signed in, so whether {} \
                 private is not shown. Check the {} in stackvet.toml: a page every signed-in user \
                 can open is what this asks about.",
                refused_to_a.join(", "),
                if refused_to_a.len() == 1 {
                    "it is"
                } else {
                    "they are"
                },
                if refused_to_a.len() == 1 {
                    "address"
                } else {
                    "addresses"
                }
            ),
        ));
    }
    let judged_pages = users.private.len() - refused_to_a.len();
    if signed_in_works && served_anonymously.is_empty() {
        out.verified.push(crate::Verified::new(
            PRIVATE_PAGE.rule_id,
            PRIVATE_PAGE.requirement_ids,
            format!(
                "{} private page{}, refused to somebody not signed in and opened by a signed-in user{}",
                judged_pages,
                if judged_pages == 1 { "" } else { "s" },
                if shells.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; {} answered as the front page does and {} not judged",
                        shells.join(", "),
                        if shells.len() == 1 { "was" } else { "were" }
                    )
                }
            ),
        )
        // Each private page listed is asked; one judged is one sample (ADR-053, Later), and a page left out is
        // a part not shown.
        .in_part_if(judged_pages == 1 || !refused_to_a.is_empty()));
    }
    Some(Run {
        users: judged,
        accounts,
        terms,
        oauth_client,
        a,
        confirm_path,
        signed_in_works,
        served_anonymously,
        left_out,
        sat_unused: false,
        owned_read: None,
        carried: None,
        admins_pages: Vec::new(),
    })
}
