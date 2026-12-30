//! Each admin page asked for by the ordinary test user, marked for the log check to look for (V16.3.2, ADR-188). `plant_log_markers` does the same as somebody not signed in; this is the other kind of refusal.
//!
//! What could make a stranger's refusal pass for this one is a session that has ended: the app then sends the test user
//! to the sign-in page and logs that. So the private page that shows a session works is opened straight before and
//! straight after each admin page, with the same session, and a refusal counts only between two that opened. And it
//! counts only for a page the admin opened: an address that is no admin page refuses everybody.

use super::*;

/// `admins_pages` is the admin's own page at each address in `users.admin`, `None` where the admin did not open it.
pub(super) fn plant_user_refusals(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    a: &SignedIn,
    confirm: Option<&str>,
    admins_pages: &[Option<ProbeResponse>],
    out: &mut Outcome,
) {
    out.log_markers.admin_pages = users.admin.len();
    let Some(confirm) = confirm else { return };
    let tag = signin::log_tag(accounts);
    let signed_in = |http: &mut dyn Http, when: &str| {
        ok(&http.send(&get(
            &format!("log-user-private-{when}"),
            confirm,
            &a.session,
        )))
    };
    let pages = users.admin.iter().zip(admins_pages).enumerate();
    for (i, (path, admins)) in pages {
        if admins.is_none() || path.contains('{') {
            continue;
        }
        let n = if i == 0 { String::new() } else { i.to_string() };
        let marker = format!("sv-log-user-refused{n}-{tag}");
        let joined = if path.contains('?') { '&' } else { '?' };
        let marked = format!("{path}{joined}{marker}=1");
        let window = crate::logs::Window {
            open: format!("sv-log-before-user{n}-{tag}"),
            close: format!("sv-log-after-user{n}-{tag}"),
            login_path: path.split('?').next().unwrap_or_default().to_owned(),
        };
        if !signed_in(http, &format!("before-{i}")) {
            continue;
        }
        let ask = |http: &mut dyn Http, id: &str, address: &str| {
            http.send(&get(&format!("log-user-{id}-{i}"), address, &a.session))
                .map(|r| r.status)
        };
        signin::log_mark(http, &window.open);
        let refused = ask(http, "refused", path);
        signin::log_mark(http, &window.close);
        let answered = ask(http, "marked", &marked);
        if !signed_in(http, &format!("after-{i}")) {
            out.steps.push(format!(
                "the ordinary test user was signed out while asking for {path}, so its refusal is not counted as a \
                 signed-in user's"
            ));
            continue;
        }
        // A crash is no refusal, and nor is a rate limiter's 429 (ADR-021).
        let Some(status) = refused.filter(|s| (300..500).contains(s) && *s != 429) else {
            continue;
        };
        // A 404 at the marked address may be an app that compares whole addresses saying it has no such page.
        let same = status != 404 && answered == Some(status);
        out.log_markers
            .refused_signed_in
            .push(crate::logs::UserRefusal {
                status,
                window,
                marker: same.then_some(marker),
            });
    }
}
