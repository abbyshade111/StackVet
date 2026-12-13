//! A role taken away while a session is open (V8.3.2), asked only at level 3 (ADR-161, ADR-163).
//!
//! The admin makes the second test user an admin through `grant-admin`. That user signs in afresh, and the session must
//! open an admin page, read beside the admin's own page there, so the grant is shown taking and the session is shown
//! holding the role. The admin then takes the role away through `revoke-admin`, and the same session asks for the page
//! again. Last, the user signs in once more: that session must be refused, so the revoke is shown taking. Only then
//! does the held session's answer say anything: refused, the change applied at once; served, it did not.
//!
//! A refusal here is a 3xx or a 4xx. A server error, no answer, or the rate limiter is never read as one, so a crash
//! cannot turn the finding into a credit (the crash guard, `crash_tests`).

use super::admin::{AdminSignIn, sign_in_admin};
use super::*;

const REQUIREMENT: &str = "V8.3.2";

/// Whether the answer is a refusal: a 3xx or a 4xx, not the rate limiter, never a server error or silence.
fn refused(answer: &Option<ProbeResponse>) -> bool {
    answer_of(answer.as_ref())
        .answered()
        .is_some_and(|r| (300..500).contains(&r.status))
}

/// Whether the answer is the admin's page: a 2xx read beside the admin's own page at the same address.
fn shows_admins(answer: &Option<ProbeResponse>, reference: &ProbeResponse) -> bool {
    ok(answer)
        && answer
            .as_ref()
            .is_some_and(|page| super::control::shows_page(reference, page))
}

pub(super) fn role_revoke_check(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    admins_pages: &[Option<ProbeResponse>],
    out: &mut Outcome,
) {
    let not_assessed = |out: &mut Outcome, why: String| {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!("A role taken away while a session is open: {why}"),
        ));
    };
    let (grant, revoke) = match (&users.grant_admin, &users.revoke_admin) {
        (Some(grant), Some(revoke)) => (grant, revoke),
        (None, None) => {
            return not_assessed(
                out,
                "stackvet.toml names no request that makes a user an admin and takes it away again. Add \
                 `grant-admin` and `revoke-admin` under `[stack.run.users]`, each with `{user}` for the user's \
                 sign-in name, and `sv` will ask whether a session open at the time loses the role at once."
                    .to_owned(),
            );
        }
        (Some(_), None) => {
            return not_assessed(
                out,
                "`grant-admin` is set without `revoke-admin`, so the role cannot be taken away to see what happens."
                    .to_owned(),
            );
        }
        (None, Some(_)) => {
            return not_assessed(
                out,
                "`revoke-admin` is set without `grant-admin`, so the second test user cannot be made an admin first."
                    .to_owned(),
            );
        }
    };
    if accounts.admin.is_none() {
        return not_assessed(
            out,
            "the run has no admin account to send `grant-admin` and `revoke-admin` (`seed` makes one, from \
             SV_ADMIN)."
                .to_owned(),
        );
    }
    // The first admin page the admin was shown opening, with the admin's own page there to read answers beside.
    let Some((path, reference)) = users
        .admin
        .iter()
        .zip(admins_pages)
        .find_map(|(path, page)| page.as_ref().map(|page| (path, page)))
    else {
        return not_assessed(
            out,
            if users.admin.is_empty() {
                "stackvet.toml lists no `admin` page, so there is no page to tell the role by."
                    .to_owned()
            } else {
                format!(
                    "the admin was not shown opening any `admin` page ({}), so there is no page to tell the role by.",
                    users.admin.join(", ")
                )
            },
        );
    };
    let AdminSignIn { signed, stopped } =
        sign_in_admin(http, users, accounts, "revoke-admin", &mut out.steps);
    let (Some(admin), None) = (signed, &stopped) else {
        return not_assessed(
            out,
            format!(
                "the admin was not shown signed in: {}.",
                stopped
                    .as_deref()
                    .unwrap_or("the app did not answer the admin's sign-in")
            ),
        );
    };
    let b = &accounts.b;
    let values = Values {
        user: &b.user,
        ..Default::default()
    };
    let mut admin_session = admin.session.clone();

    // The grant, and a session opened while the role is held.
    let granted = send_template(
        http,
        "revoke-grant",
        grant,
        &values,
        &mut admin_session,
        &users.admin,
    )
    .0;
    out.steps.push(format!(
        "asked, as the admin, to make the second test user an admin at {} ({})",
        grant.path,
        status(&granted)
    ));
    if !answer_of(granted.as_ref())
        .answered()
        .is_some_and(|r| r.status < 400)
    {
        return not_assessed(
            out,
            format!(
                "the admin's request to make the second test user an admin, at {}, was answered {}, so no role was \
                 given to take away. Check `grant-admin` in stackvet.toml.",
                grant.path,
                status(&granted)
            ),
        );
    }
    let Some(held) = sign_in(http, users, "revoke-held", b, &mut out.steps) else {
        return not_assessed(
            out,
            "after the grant, the second test user's sign-in got no answer, so no session held the role.".to_owned(),
        );
    };
    let before = http.send(&get("revoke-held-before", path, &held.session));
    if !shows_admins(&before, reference) {
        return not_assessed(
            out,
            format!(
                "after the admin's request at {} ({}), the second test user signed in afresh and {path} answered {}, \
                 not the admin's page, so the grant was not shown taking. Check `grant-admin` in stackvet.toml.",
                grant.path,
                status(&granted),
                status(&before)
            ),
        );
    }

    // The role taken away, and the session that held it asked again.
    let revoked = send_template(
        http,
        "revoke-take",
        revoke,
        &values,
        &mut admin_session,
        &users.admin,
    )
    .0;
    out.steps.push(format!(
        "asked, as the admin, to take the second test user's admin role away at {} ({})",
        revoke.path,
        status(&revoked)
    ));
    if !answer_of(revoked.as_ref())
        .answered()
        .is_some_and(|r| r.status < 400)
    {
        return not_assessed(
            out,
            format!(
                "the admin's request to take the role away, at {}, was answered {}, so nothing was taken away to \
                 judge. Check `revoke-admin` in stackvet.toml. The second test user may still be an admin.",
                revoke.path,
                status(&revoked)
            ),
        );
    }
    let after = http.send(&get("revoke-held-after", path, &held.session));

    // A session opened after the revoke shows whether the revoke took at all.
    let fresh_after = match sign_in(http, users, "revoke-fresh", b, &mut out.steps) {
        Some(fresh) => http.send(&get("revoke-fresh-after", path, &fresh.session)),
        None => None,
    };
    if !refused(&fresh_after) {
        return not_assessed(
            out,
            format!(
                "after the admin's request at {} ({}), the second test user signed in afresh and {path} answered {}, \
                 so the role was not shown taken away at all{}. Check `revoke-admin` in stackvet.toml.",
                revoke.path,
                status(&revoked),
                status(&fresh_after),
                if shows_admins(&fresh_after, reference) {
                    ": that new session still opened the admin's page"
                } else {
                    ""
                }
            ),
        );
    }
    if shows_admins(&after, reference) {
        out.findings.push(finding_on(
            vec!["revoke-take".to_owned(), "revoke-held-after".to_owned()],
            &ROLE_KEPT_AFTER_REVOKE,
            "A session keeps the admin role after it is taken away",
            Severity::Medium,
            format!(
                "The second test user was made an admin and signed in, and the session opened {path}. The admin then \
                 took the role away ({}, answered {}). A new sign-in was refused {path} ({}), but the session the \
                 user already had still opened it ({}). ASVS allows another way for an app that keeps the role inside \
                 a self-contained token: a control that notices somebody acting without the role, alerts, and undoes \
                 what they did. `sv` cannot see such a control, so this says only what the session was served.",
                revoke.path,
                status(&revoked),
                status(&fresh_after),
                status(&after)
            ),
        ));
        return;
    }
    if !refused(&after) {
        return not_assessed(
            out,
            format!(
                "after the role was taken away, the session the second test user already had asked for {path} and \
                 was answered {}: neither the admin's page nor a refusal, so it says nothing either way.",
                status(&after)
            ),
        );
    }
    out.verified.push(
        crate::Verified::new(
            ROLE_KEPT_AFTER_REVOKE.rule_id,
            ROLE_KEPT_AFTER_REVOKE.requirement_ids,
            format!(
                "the admin role, taken away from the second test user while they were signed in, was gone from the \
                 session they already had at once: {path} answered {} to it, as to a new sign-in ({}), after opening \
                 for it while the role was held (the admin role and the `admin` page asked; other values the app \
                 decides access by were not tried)",
                status(&after),
                status(&fresh_after)
            ),
        )
        .in_part(),
    );
}

#[cfg(test)]
#[path = "role_revoke_tests.rs"]
mod tests;
