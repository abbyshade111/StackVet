//! A run of an app a proxy signs people in for (backlog 0823; ADR-171, point 6).
//!
//! Tailscale Serve, oauth2-proxy, Cloudflare Access, and others sign people in before a request reaches the app,
//! and name who is asking in a header on every request. Such an app has no sign-in form to fill in. Its owner names
//! the header under `[stack.auth]` in stackvet.toml, and the run then is the proxy: nothing is in front of the app
//! inside the fence, and each request made as a test user carries the header with that user's name.
//!
//! What that shows is who may see and do what. What it does not show: that only the proxy can reach the app, which
//! the whole arrangement rests on and which `sv` did not check. The checks that try a password, a sign-in form, or
//! a session of the app's own are left out (`left_out`), and a cookie that opens a private page with no header is
//! the app keeping a session after all, which is a finding (`kept_session_check`).

use super::*;

/// A test user as the proxy would name them: a session that is the proxy's header and nothing else. No request is
/// sent, because no sign-in is the app's to answer.
pub(super) fn signed_in(
    header: &str,
    who: &str,
    account: &Account,
    steps: &mut Vec<String>,
) -> SignedIn {
    let step = format!(
        "asked as {}, named in `{header}` as the proxy would name them",
        who.to_uppercase()
    );
    // Many checks ask as the same user again; the run note says it once for each.
    if !steps.contains(&step) {
        steps.push(step);
    }
    SignedIn {
        session: Session::named_by_proxy(header, &account.user),
        set_at_login: Vec::new(),
        before_login: Vec::new(),
        landed: "sent no sign-in, since the proxy's header says who is asking".to_owned(),
        answer: format!(
            "no sign-in was sent: each request carried `{header}` with the test user's name, as stackvet.toml \
             says the proxy in front of the app does. An app that lets in only the people it knows has to be \
             told of the two test users first, which is what `seed` under `[stack.run.users]` is for"
        ),
        limited: false,
    }
}

/// Nothing in ASVS forbids a session. This is a finding that the running app is not what stackvet.toml says it
/// is, and the questions set aside on that word were not asked; it credits nothing.
pub(super) const KEEPS_A_SESSION: Rule = Rule {
    rule_id: "probe.proxy-identity-keeps-session",
    requirement_ids: &[],
    cwe: &[],
    impact: "The app goes on knowing somebody by a cookie of its own, apart from what the proxy says on each \
             request. How long that cookie lasts, whether signing out ends it, and whether one can be made up \
             are the questions about sessions, which this run did not ask because stackvet.toml says the app \
             keeps none. The report lists them as not assessed.",
    fix: "If the app is meant to keep sessions, take `via` and `header` out of `[stack.auth]` in stackvet.toml \
          and describe its sign-in under `[stack.run.users]`, so the questions about sessions are asked. If it \
          is not, stop setting the cookie, and decide who is asking from the proxy's header on every request.",
};

/// Whether a cookie the app hands out opens a private page with no header (ADR-171, point 6).
///
/// Each of `private` (pages that refused a stranger and opened for the first test user) is asked for with the
/// proxy's header, and what cookies the answers set are kept. Each page is then asked for with those cookies
/// alone. One that opens, showing what it showed the test user, is the app knowing somebody without the proxy's
/// word: a session of its own. A cookie that opens nothing (a preference, an anti-forgery token) is not one, and
/// a page that answers 200 with something else (a sign-in notice) is said in a step and is no finding. Only ever a
/// finding: refusing these says nothing about a cookie set somewhere this did not ask.
pub(super) fn kept_session_check(
    http: &mut dyn Http,
    a: &SignedIn,
    private: &[String],
    out: &mut Outcome,
) {
    let Some((header, _)) = a.session.named_by_proxy.as_ref() else {
        return;
    };
    let mut jar = Session::default();
    let mut own_pages = Vec::new();
    for (i, path) in private.iter().enumerate() {
        let own = http.send(&get(&format!("proxy-header-own-{i}"), path, &a.session));
        if let Some(page) = own.filter(|r| (200..300).contains(&r.status)) {
            jar.absorb(&page);
            own_pages.push((i, path, page));
        }
    }
    if own_pages.is_empty() {
        return;
    }
    if jar.cookies().is_empty() {
        out.steps.push(format!(
            "the app set no cookie on {} private page{} asked for with `{header}`",
            own_pages.len(),
            if own_pages.len() == 1 { "" } else { "s" }
        ));
        return;
    }
    // Names only: a cookie's value may be the very session this is about.
    let names: Vec<String> = jar
        .cookies()
        .iter()
        .map(|(name, _)| format!("`{name}`"))
        .collect();
    let mut opened = Vec::new();
    let mut opened_ids = Vec::new();
    let mut unlike = Vec::new();
    for (i, path, own) in &own_pages {
        let id = format!("proxy-header-cookie-alone-{i}");
        let alone = http.send(&get(&id, path, &jar));
        if !ok(&alone) {
            continue;
        }
        match &alone {
            Some(answer) if control::shows_page(own, answer) => {
                opened.push((*path).clone());
                opened_ids.extend([format!("proxy-header-own-{i}"), id]);
            }
            _ => unlike.push((*path).clone()),
        }
    }
    out.steps.push(format!(
        "asked for {} private page{} with the cookie{} the app set ({}) and no `{header}`: {} opened",
        own_pages.len(),
        if own_pages.len() == 1 { "" } else { "s" },
        if names.len() == 1 { "" } else { "s" },
        names.join(", "),
        opened.len()
    ));
    if !unlike.is_empty() {
        out.steps.push(format!(
            "with the cookies alone, {} answered 200 with a page that shows little of what the test user was \
             served there, which is neither the page opening nor a refusal",
            unlike.join(", ")
        ));
    }
    if !opened.is_empty() {
        out.findings.push(finding_on(
            opened_ids,
            &KEEPS_A_SESSION,
            "A cookie opens a private page without the proxy's header",
            Severity::Medium,
            format!(
                "stackvet.toml says a proxy signs people in and names who is asking in `{header}`, so that the \
                 app keeps no session of its own. Asked for with that header, the app set {}. Asked for again \
                 with the cookie{} alone and no header, {} opened as {} had for the test user. The app keeps a \
                 session of its own after all, so the questions about sessions that were set aside on \
                 stackvet.toml's word apply to it, and none of them was asked.",
                names.join(", "),
                if names.len() == 1 { "" } else { "s" },
                opened.join(", "),
                if opened.len() == 1 { "it" } else { "they" },
            ),
        ));
    }
}

/// Whether a private WebSocket looks at where a handshake comes from (V4.4.2), on a run by a proxy's header
/// (backlog 0964).
///
/// The proxy adds its header to a WebSocket handshake as it does to any request, and a browser sends the handshake
/// for whatever page asks. So a page on another site can open the socket as the person the proxy signed in, unless
/// the app looks at the Origin; and with no cookie there is no SameSite to stand in the way either. Each path
/// stackvet.toml names is asked for with the header alone, which has to be accepted or a refusal would show
/// nothing, and then again from a site the app has never heard of. What is asked of a socket's own session
/// (V4.4.3, V4.4.4) is left out with the other questions about sessions.
pub(super) fn websocket_origin_check(
    http: &mut dyn Http,
    users: &UsersSection,
    a: &Account,
    out: &mut Outcome,
) {
    let Some(header) = users.identity_header.as_deref() else {
        return;
    };
    let paths = users.private_websocket_paths();
    if paths.is_empty() {
        return;
    }
    let session = signed_in(header, "a", a, &mut out.steps).session;
    let mut origin = OriginSeen::carrying("the proxy's header with the first test user's name");
    for (k, path) in paths.iter().copied().enumerate() {
        let sfx = ws_suffix(k);
        if !ws_upgraded(http, &format!("signed-in{sfx}"), path, &session) {
            out.steps.push(format!(
                "opened the WebSocket at {path} with `{header}`: refused"
            ));
            out.not_assessed.push((
                "V4.4.2".to_owned(),
                format!(
                    "A WebSocket handshake to {path} carrying `{header}` with the first test user's name was not \
                     accepted, so either `private-websocket` is not where the socket is or it refuses everybody; \
                     either way a refusal from another site would show nothing."
                ),
            ));
            origin.unjudged.push(path.clone());
            continue;
        }
        origin.ask(http, path, &sfx, &session, out);
    }
    origin.credit(out);
}

/// What a run by a proxy's header did not ask, for its caller to add to the outcome: the step naming each setting
/// in `unused` that was set and not used, when there is one, and the one line of what was not assessed, which
/// names the requirements the checks left out speak to (`ids`), less those `TAKEN_AWAY` already says do not apply
/// to such an app, so nothing is called both. It says, and checks nothing.
pub(super) fn left_out(
    ids: &[&'static str],
    unused: &[&'static str],
) -> (Option<String>, Option<(String, String)>) {
    let mut ids: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !TAKEN_AWAY.contains(id))
        .collect();
    ids.sort_by_key(|id| {
        id.split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse::<u32>().ok())
            .collect::<Vec<_>>()
    });
    ids.dedup();
    let step = (!unused.is_empty()).then(|| {
        format!(
            "{} under `[stack.run.users]` {} not used: each tries a password or a session of the app's own, and \
             stackvet.toml says a proxy signs people in",
            unused
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", "),
            if unused.len() == 1 { "was" } else { "were" }
        )
    });
    let line = (!ids.is_empty()).then(|| {
        (
            ids.join(", "),
            "These are asked through a sign-in form, a password, or a session of the app's own, and stackvet.toml \
             says this app has none: a proxy in front of it signs people in. Inside the fence nothing was in front \
             of the app, so none of them was asked, of the app or of the proxy. `sv` did not check the proxy."
                .to_owned(),
        )
    });
    (step, line)
}

/// The requirements that stop applying to an app that keeps neither passwords nor sessions of its own
/// (`data/applicability-v2.json`, on `passwords` and on `sessions`; ADR-171): a test holds this list to that file.
pub(super) const TAKEN_AWAY: &[&str] = &[
    "V6.1.2", "V6.2.1", "V6.2.2", "V6.2.3", "V6.2.4", "V6.2.5", "V6.2.6", "V6.2.7", "V6.2.8",
    "V6.2.9", "V6.2.10", "V6.2.11", "V6.2.12", "V6.4.3", "V6.4.6", "V7.1.1", "V7.1.2", "V7.2.1",
    "V7.2.2", "V7.2.3", "V7.2.4", "V7.3.1", "V7.3.2", "V7.4.1", "V7.4.2", "V7.4.3", "V7.4.4",
    "V7.4.5", "V7.5.2",
];
