use super::*;

/// What a browser carries on a request another site makes: the session's cookies, never the
/// `Authorization` header the app's own page adds, which no other site can make a browser send.
/// `None` when there is no cookie: such a request signs nobody in, so it can show nothing either way.
///
/// A proxy in front of the app that names who is asking adds its header to every request it passes on, one another
/// site made the browser send included (ADR-171, point 6): such a request arrives signed in, so the header stays.
fn as_another_site_sends(session: &Session) -> Option<Session> {
    (!session.cookies.is_empty() || session.is_named_by_proxy()).then(|| Session {
        bearer: None,
        ..session.clone()
    })
}

/// What signs a request from another site in, in the report's words: the user's cookies, which the browser sends,
/// or the proxy's header, which the proxy adds whichever site the request came from.
fn carried_across(session: &Session) -> &'static str {
    if session.is_named_by_proxy() {
        "the header the proxy adds for the signed-in user"
    } else {
        "the signed-in user's cookies"
    }
}

/// Why neither request is judged for an app whose session is a token and no cookie.
const TOKEN_ONLY: &str = "The signed-in session is a token sent in an `Authorization` header, with no \
     cookie. A browser never adds that header to a request another site makes, so such a request \
     signs nobody in and shows nothing either way. Whether the app also takes a cookie as a session \
     is not something this run saw.";

/// Why a refusal is not credited when the session's token was left off.
fn refused_without_the_token(answer: &str) -> String {
    format!(
        "Sent as another site would send it, with the signed-in user's cookies but without the \
         token in the `Authorization` header, which a browser does not send across sites, the \
         create request was refused ({answer}). Without the token that may only mean the cookies \
         alone sign nobody in, so it is not credited."
    )
}

/// The changing requests stackvet.toml names that the cross-site check does not forge, by what they
/// do: forging one that was accepted would change the test accounts for the rest of the run. While
/// any is named, the credit is in part (backlog 0232, part 3; ADR-053, Later).
fn not_forged(users: &sv_manifest::UsersSection) -> Vec<&'static str> {
    [
        (users.change_password.is_some(), "the password change"),
        (users.change_email.is_some(), "the email change"),
        (users.delete_account.is_some(), "account deletion"),
        (!users.upload.is_empty(), "the upload"),
        (users.once.is_some(), "the action done once"),
        (!users.admin_actions.is_empty(), "the admin actions"),
        (
            users.owned.as_ref().is_some_and(|o| o.update.is_some()),
            "changing a record",
        ),
        (
            users.owned.as_ref().is_some_and(|o| o.delete.is_some()),
            "deleting a record",
        ),
    ]
    .into_iter()
    .filter_map(|(named, what)| named.then_some(what))
    .collect()
}

/// A control request that worked: done, or sent elsewhere than the sign-in page. A redirect to the
/// sign-in page is the app turning away somebody it does not see signed in.
fn works(response: &Option<ProbeResponse>, users: &sv_manifest::UsersSection) -> bool {
    let to_sign_in = response
        .as_ref()
        .and_then(|r| r.header("location"))
        .zip(users.login.as_ref())
        .is_some_and(|(location, login)| {
            location.split('?').next() == Some(login.path.as_str())
                || location.ends_with(login.path.as_str())
        });
    accepted(response) && !to_sign_in
}

/// Where a create's record is read back (`read` and `id-field`, or the `Location` the create sends), and the
/// path the control's record was found at that way, which a read-back has to match in shape to be believed.
#[derive(Clone)]
struct ReadBack<'a> {
    read: Option<&'a str>,
    id_field: Option<&'a str>,
    control_path: String,
}

/// What a create sent as another site would send it did, judged by the record it made and, when that cannot be
/// read, by its answer beside the control's (backlog 0560, ADR-119).
enum Made {
    /// It made the record: how that is known.
    Yes(String),
    /// It was refused, or made nothing.
    No,
    /// Neither can be told: what was compared.
    Unclear(String),
}

/// Whether the record `answer` names holds `marker`, read as the signed-in user, and where it was read: `None`
/// when the answer names no record, or the read got no answer a page can be judged by (none, a crash, a limit).
fn record_holds(
    http: &mut dyn Http,
    read_back: &ReadBack,
    id: &str,
    answer: &ProbeResponse,
    marker: &str,
    session: &Session,
) -> Option<(bool, String)> {
    let path = super::admin::record_path_with(read_back.read, read_back.id_field, answer)?;
    let page = http.send(&get(id, &path, session))?;
    if !(200..500).contains(&page.status) || page.status == 429 {
        return None;
    }
    Some((
        (200..300).contains(&page.status) && page.body.contains(marker),
        path,
    ))
}

/// A create sent as another site would send it, judged: a 4xx, no answer, or a crash is not taken (the check's
/// guard withholds the credit for the last two); otherwise the record it would have made is read back when that
/// way of reading has found the control's record, and the answer is read beside the control's when it has not.
fn judge_forged(
    http: &mut dyn Http,
    read_back: Option<&ReadBack>,
    control: &ProbeResponse,
    response: &Option<ProbeResponse>,
    id: &str,
    marker: &str,
    session: &Session,
) -> Made {
    let Some(answer) = response.as_ref().filter(|_| accepted(response)) else {
        return Made::No;
    };
    if let Some(read_back) = read_back
        && let Some((there, path)) = record_holds(
            http,
            read_back,
            &format!("{id}-read"),
            answer,
            marker,
            session,
        )
    {
        if there {
            return Made::Yes(format!(
                "answered {}, and the record it made was there when the signed-in user read {path}",
                answer.status
            ));
        }
        if control::path_shape(&path) == control::path_shape(&read_back.control_path) {
            return Made::No;
        }
    }
    match control::beside(control, response) {
        control::Beside::Like => Made::Yes(format!(
            "answered {} as the app's own request did",
            answer.status
        )),
        control::Beside::Refused => Made::No,
        control::Beside::Unclear(why) => Made::Unclear(why),
    }
}

/// The `owned` create the first user made and read back before these checks ran: the control for forging it.
pub(super) struct OwnedControl<'a> {
    pub(super) created: &'a ProbeResponse,
    pub(super) read_path: &'a str,
}

/// One create request a check sends as another site would: the `owned` one first (its id is the check's prefix
/// alone), then each entry of `creates`, with where its record is read back.
struct Create<'a> {
    id: String,
    template: sv_manifest::RequestTemplate,
    read: Option<&'a str>,
    id_field: Option<&'a str>,
}

fn creates_to_send<'a>(
    users: &'a sv_manifest::UsersSection,
    owned: &'a sv_manifest::OwnedSection,
    prefix: &str,
) -> Vec<Create<'a>> {
    std::iter::once(Create {
        id: prefix.to_owned(),
        template: owned.create.clone(),
        read: owned.read.as_deref(),
        id_field: owned.id_field.as_deref(),
    })
    .chain(users.creates.iter().enumerate().map(|(i, c)| Create {
        id: format!("{prefix}-{}", i + 1),
        template: c.request(),
        read: c.read.as_deref(),
        id_field: c.id_field.as_deref(),
    }))
    .collect()
}

/// The control for one create request (backlog 0420, 0560): the `owned` create was made and read back by this
/// user before these checks ran, so its refusal below means something. A `creates` entry is first sent as the
/// app's own page would send it, with the session and its token; only if that was accepted does a refusal of the
/// forged copy say anything. An app that answers 400 to an empty field, 404 to a mistyped path, or 405 to a form
/// where it wants JSON refuses both. The control's own record is then read back, and only a way of reading that
/// found it is trusted to say a forged record is not there. `Err` says why there is no control.
fn control_for<'a>(
    http: &mut dyn Http,
    users: &sv_manifest::UsersSection,
    session: &Session,
    create: &Create<'a>,
    is_owned: bool,
    owned: &OwnedControl,
) -> Result<(ProbeResponse, Option<ReadBack<'a>>), String> {
    let read_back = |control_path: String| ReadBack {
        read: create.read,
        id_field: create.id_field,
        control_path,
    };
    if is_owned {
        return Ok((
            owned.created.clone(),
            Some(read_back(owned.read_path.to_owned())),
        ));
    }
    let mut own = session.clone();
    let control_id = format!("{}-control", create.id);
    let marker = "sv-probe-control-4c1d";
    let v = with_token(
        http,
        &control_id,
        &create.template,
        &Values {
            marker,
            ..Default::default()
        },
        &mut own,
        &users.private,
    );
    let control = http.send(&request(&control_id, &create.template, &v, &own));
    let (worked, answered) = (works(&control, users), status(&control));
    let Some(control) = control.filter(|_| worked) else {
        return Err(format!(
            "sent with the session and its token, as the app's own page would send it, it was not \
             accepted ({answered}), so a refusal from another site would show nothing"
        ));
    };
    let trying = read_back(String::new());
    let found = record_holds(
        http,
        &trying,
        &format!("{control_id}-read"),
        &control,
        marker,
        &own,
    )
    .and_then(|(there, path)| there.then(|| read_back(path)));
    Ok((control, found))
}

/// The first create request sent once more with a token from another session (backlog 0575).
enum OtherToken {
    /// Not sent: no request was refused without a token, one was taken, or the token is not in its fields.
    NotAsked,
    /// The sign-in page gave a stranger no token to send.
    NoneFound,
    Refused,
    Taken,
    /// Neither taken nor refused could be told: what was compared.
    Unclear(String),
}

impl OtherToken {
    /// What the credit says of it.
    fn says(&self) -> &'static str {
        match self {
            OtherToken::Refused => {
                "; the first sent again with a token a stranger was handed on the sign-in page, \
                 refused too"
            }
            OtherToken::NoneFound | OtherToken::Unclear(_) => {
                "; whether a token from another session is refused was not shown"
            }
            OtherToken::NotAsked | OtherToken::Taken => "",
        }
    }

    /// Whether the request carries a token and one from another session was not shown refused.
    fn left_open(&self) -> bool {
        matches!(self, OtherToken::NoneFound | OtherToken::Unclear(_))
    }
}

/// An anti-forgery token for a session that is not the signed-in user's: the sign-in page asked for with no
/// cookies, as a stranger, or another site acting for itself, would ask, read as the sign-in reads it.
fn stranger_token(http: &mut dyn Http, users: &UsersSection) -> Option<String> {
    let login = users.login.as_ref()?;
    let mut session = Session::default();
    let page = http.send(&get("csrf-other-session", &login.path, &session))?;
    session.absorb(&page);
    csrf_token(&page, &session)
}

/// Whether two strangers are handed the same anti-forgery token on the sign-in page (backlog 0537, 0561,
/// ADR-119): each visit with no cookies of its own, the token read as the sign-in itself reads it. The same
/// token for both is one value for everybody, which another site can fetch and use. Different tokens credit
/// nothing, since they do not show the app checks them; a page with no token says so in a step.
pub(super) fn shared_token_check(http: &mut dyn Http, users: &UsersSection, out: &mut Outcome) {
    let Some(login) = users.login.as_ref() else {
        return;
    };
    let mut tokens = Vec::new();
    for n in 1..=2 {
        let mut session = Session::default();
        let page = http.send(&get(&format!("csrf-stranger-{n}"), &login.path, &session));
        let token = page.as_ref().and_then(|page| {
            session.absorb(page);
            csrf_token(page, &session)
        });
        tokens.push(token);
    }
    match (&tokens[0], &tokens[1]) {
        (Some(first), Some(second)) if first == second => {
            // Never the token itself: the first characters and the length, as for any secret.
            let shown = crate::finding::Secret::redact(first);
            out.steps.push(format!(
                "asked for {} twice as two strangers: the same anti-forgery token both times",
                login.path
            ));
            out.findings.push(finding_on(
                vec!["csrf-stranger-1".to_owned(), "csrf-stranger-2".to_owned()],
                &TOKEN_SHARED,
                "The sign-in form's anti-forgery token is the same for everybody",
                Severity::Medium,
                format!(
                    "{} was asked for twice, each time with no cookies, as two strangers would ask, \
                     and both were handed the same anti-forgery token ({}, {} characters). A \
                     token every visitor shares cannot show that a sign-in came from the app's own \
                     page.",
                    login.path,
                    shown.as_str(),
                    shown.length()
                ),
            ));
        }
        (Some(_), Some(_)) => out.steps.push(format!(
            "asked for {} twice as two strangers: a different anti-forgery token each time",
            login.path
        )),
        _ => out.steps.push(format!(
            "asked for {} twice as two strangers: no anti-forgery token was found on it both times, \
             so whether it is the same for everybody was not asked",
            login.path
        )),
    }
}

pub(super) fn forgery_check(
    http: &mut dyn Http,
    users: &sv_manifest::UsersSection,
    owned: &sv_manifest::OwnedSection,
    owned_control: &OwnedControl,
    session: &Session,
    a: &SignedIn,
    out: &mut Outcome,
) {
    // The same requests A makes, as a page on another site would make them: A's cookies go with
    // them (that is what a browser does), the Origin is somebody else's, and there is no token,
    // because another site cannot read one. Nor does the `Authorization` header go: until 7 October
    // 2026 it did, and an app signed in by a token was reported accepting a request no other site
    // could have sent (gap analysis 2.1). Every create request stackvet.toml names is sent this
    // way, the `owned` one first: V3.5.1 asks it of sensitive functionality, not of one request
    // (backlog 0232, part 3).
    let Some(cross) = as_another_site_sends(session) else {
        out.not_assessed
            .push((FORGERY.requirement_ids.join(", "), TOKEN_ONLY.to_owned()));
        return;
    };
    let values = Values {
        marker: "sv-probe-forged-9b21",
        csrf: Some(String::new()),
        ..Default::default()
    };
    let creates = creates_to_send(users, owned, "forged-create");
    let (mut accepted_at, mut refused_at, mut answers) = (Vec::new(), Vec::new(), Vec::new());
    // Each create request that cannot be judged, by its path, and why.
    let mut unjudged: Vec<(String, String)> = Vec::new();
    // The first create request's control and read-back, for the same request sent once more with `Origin: null`.
    let mut first_refused = None;
    for (i, create) in creates.iter().enumerate() {
        let (id, template) = (&create.id, &create.template);
        let (control, read_back) =
            match control_for(http, users, session, create, i == 0, owned_control) {
                Ok(found) => found,
                Err(why) => {
                    unjudged.push((template.path.clone(), why));
                    continue;
                }
            };
        let mut forged = request(id, template, &values, &cross);
        forged.headers.retain(|(n, _)| {
            !n.to_lowercase().contains("csrf") && !n.to_lowercase().contains("xsrf")
        });
        forged
            .headers
            .push(("Origin".to_owned(), STRANGER.to_owned()));
        forged
            .headers
            .push(("Referer".to_owned(), format!("{STRANGER}/")));
        // The first is bracketed by two marked requests, so a line the app writes while handling it can be told
        // from every other (backlog 0499, V16.3.3); `logs.rs` reads it when the app refused it.
        let around = (i == 0).then(|| super::signin::log_window(template, "bypass", "forged"));
        if let Some(w) = &around {
            super::signin::log_mark(http, &w.open);
        }
        let response = http.send(&forged);
        if let Some(w) = &around {
            super::signin::log_mark(http, &w.close);
        }
        answers.push(format!("{} ({})", template.path, status(&response)));
        // Accepted means the record was made, or the answer was the app's own request's (backlog 0560): a form
        // shown again with 200 and "CSRF token missing" is under 400 too. No answer, or a crash, is not a refusal
        // either: the check's guard withholds the whole credit then, and says so (backlog 0280).
        match judge_forged(
            http,
            read_back.as_ref(),
            &control,
            &response,
            id,
            values.marker,
            session,
        ) {
            Made::Yes(how) => accepted_at.push((id.clone(), template.path.clone(), how)),
            Made::No => {
                refused_at.push(template.path.clone());
                if i == 0 {
                    first_refused = Some((control.clone(), read_back.clone()));
                }
                // A crash stopped the request and refused nothing, so there is no refusal to look for in the log.
                if let (Some(w), Answer::Answered(r)) = (around, answer_of(response.as_ref())) {
                    out.log_markers.bypass = Some((w, r.status));
                }
            }
            Made::Unclear(why) => unjudged.push((
                template.path.clone(),
                format!(
                    "sent as another site would send it, it could not be told whether it was \
                     taken: {why}"
                ),
            )),
        }
    }
    // The first create request refused from another site's Origin, sent once more as a sandboxed frame on any
    // site sends it: `Origin: null`, no `Referer`, and no token (backlog 0561, ADR-119). An app whose only guard is
    // an Origin allow-list that also takes `null`, for its own no-referrer forms, refuses the first and takes this.
    let mut null_refused = None;
    if let (Some((control, read_back)), Some(create)) = (&first_refused, creates.first())
        && accepted_at.is_empty()
    {
        let id = format!("{}-null-origin", create.id);
        let null_values = Values {
            marker: "sv-probe-forged-null-4c7e",
            csrf: Some(String::new()),
            ..Default::default()
        };
        let mut forged = request(&id, &create.template, &null_values, &cross);
        forged.headers.retain(|(n, _)| {
            !n.to_lowercase().contains("csrf") && !n.to_lowercase().contains("xsrf")
        });
        forged
            .headers
            .push(("Origin".to_owned(), "null".to_owned()));
        let response = http.send(&forged);
        match judge_forged(
            http,
            read_back.as_ref(),
            control,
            &response,
            &id,
            null_values.marker,
            session,
        ) {
            Made::Yes(how) => {
                accepted_at.push((
                    id,
                    format!("{} with `Origin: null`", create.template.path),
                    how,
                ));
            }
            Made::No => null_refused = Some(true),
            Made::Unclear(why) => out.steps.push(format!(
                "sent the create request at {} again with `Origin: null` and no token: not judged, {why}",
                create.template.path
            )),
        }
    }
    // The first create request refused without a token, sent once more with a token from another session (backlog
    // 0575, ADR-119): one a stranger is handed on the sign-in page, as another site can fetch for itself. An app that
    // checks a token is there and is one it made, but not that it is this session's, refuses the first and takes
    // this. Only where the token goes in the request's own fields: a header carrying it is one another site cannot
    // make a browser send.
    let mut other_token = OtherToken::NotAsked;
    if let (Some((control, read_back)), Some(create)) = (&first_refused, creates.first())
        && accepted_at.is_empty()
        && uses_csrf(&create.template)
    {
        other_token = match stranger_token(http, users) {
            None => OtherToken::NoneFound,
            Some(token) => {
                let id = format!("{}-other-token", create.id);
                let other_values = Values {
                    marker: "sv-probe-forged-other-6a3f",
                    csrf: Some(token),
                    ..Default::default()
                };
                let mut forged = request(&id, &create.template, &other_values, &cross);
                forged.headers.retain(|(n, _)| {
                    !n.to_lowercase().contains("csrf") && !n.to_lowercase().contains("xsrf")
                });
                forged
                    .headers
                    .push(("Origin".to_owned(), STRANGER.to_owned()));
                forged
                    .headers
                    .push(("Referer".to_owned(), format!("{STRANGER}/")));
                let response = http.send(&forged);
                match judge_forged(
                    http,
                    read_back.as_ref(),
                    control,
                    &response,
                    &id,
                    other_values.marker,
                    session,
                ) {
                    Made::Yes(how) => {
                        accepted_at.push((
                            id,
                            format!("{} with a token from another session", create.template.path),
                            how,
                        ));
                        OtherToken::Taken
                    }
                    Made::No => OtherToken::Refused,
                    Made::Unclear(why) => OtherToken::Unclear(why),
                }
            }
        };
    }
    match &other_token {
        OtherToken::NoneFound => out.steps.push(
            "asked for the sign-in page as a stranger for a token of another session: none was \
             found on it, so the create request was not sent with one"
                .to_owned(),
        ),
        OtherToken::Unclear(why) => out.steps.push(format!(
            "sent the create request again with a token from another session: not judged, {why}"
        )),
        _ => {}
    }
    for (path, why) in &unjudged {
        out.not_assessed.push((
            FORGERY.requirement_ids.join(", "),
            format!("Whether {path} takes a request from another site: {why}."),
        ));
    }
    if !accepted_at.is_empty() {
        // SameSite on the session cookie means a browser would not have sent it from another site,
        // which is a real defense — but not the check V3.5.1 asks for, so it lowers the severity
        // rather than removing the finding.
        let protected_by_same_site = !a.set_at_login.is_empty()
            && a.set_at_login
                .iter()
                .all(|c| matches!(c.same_site.as_deref(), Some("lax") | Some("strict")));
        out.findings.push(finding_on(
            accepted_at.iter().map(|(id, _, _)| id.clone()).collect(),
            &FORGERY,
            "A request from another site is accepted",
            if protected_by_same_site {
                Severity::Medium
            } else {
                Severity::High
            },
            format!(
                "Creating a record was accepted at {} when sent with {} \
                 from another site (an Origin of {STRANGER}, or `null` where it says so) and no \
                 anti-forgery token, or one from another session where it says so.{}",
                accepted_at
                    .iter()
                    .map(|(_, path, how)| format!("{path} (it {how})"))
                    .collect::<Vec<_>>()
                    .join(", "),
                carried_across(session),
                if protected_by_same_site {
                    " The session cookie's SameSite would stop a browser sending it from another \
                     site, which is why this is not rated higher."
                } else {
                    ""
                }
            ),
        ));
    } else if refused_at.is_empty() {
        // Nothing judged: each create request is in `not_assessed` above, with its reason.
    } else if session.bearer.is_some() {
        out.not_assessed.push((
            FORGERY.requirement_ids.join(", "),
            refused_without_the_token(&answers.join(", ")),
        ));
    } else {
        let untried = not_forged(users);
        out.verified.push(
            crate::Verified::new(
                FORGERY.rule_id,
                FORGERY.requirement_ids,
                format!(
                    "{} sent with {} from another origin and without a \
                     token, and refused at {}{}{}{}{}",
                    if refused_at.len() == 1 {
                        "a request that creates a record,".to_owned()
                    } else {
                        format!("{} requests that create records, each", refused_at.len())
                    },
                    if session.is_named_by_proxy() {
                        "the header the proxy adds for a signed-in user"
                    } else {
                        "a signed-in user's cookies"
                    },
                    refused_at.join(", "),
                    if null_refused == Some(true) {
                        "; the first sent again with `Origin: null`, as a sandboxed frame sends it, \
                         refused too"
                    } else {
                        ""
                    },
                    other_token.says(),
                    if untried.is_empty() {
                        String::new()
                    } else {
                        format!("; not sent this way: {}", untried.join(", "))
                    },
                    if unjudged.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "; not judged: {}",
                            unjudged
                                .iter()
                                .map(|(path, _)| path.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }
                ),
            )
            // Every create request named; one, a changing request not sent this way, or one that
            // could not be judged, is in part (ADR-053, Later); so is a token from another session not
            // shown refused, where the request carries one (backlog 0575).
            .in_part_if(
                refused_at.len() == 1
                    || !untried.is_empty()
                    || !unjudged.is_empty()
                    || other_token.left_open(),
            ),
        );
    }
}

/// The policy a `Referrer-Policy` header sets: the last value in it a browser knows, as the Fetch
/// standard reads a list.
fn referrer_policy(response: &ProbeResponse) -> Option<String> {
    const KNOWN: &[&str] = &[
        "no-referrer",
        "no-referrer-when-downgrade",
        "same-origin",
        "origin",
        "strict-origin",
        "origin-when-cross-origin",
        "strict-origin-when-cross-origin",
        "unsafe-url",
    ];
    response
        .headers
        .iter()
        .filter(|(k, _)| k == "referrer-policy")
        .flat_map(|(_, v)| v.split(','))
        .map(|p| p.trim().to_lowercase())
        .rfind(|p| KNOWN.contains(&p.as_str()))
}

/// Whether the app refuses its own create request as a browser sends it under the app's own
/// `Referrer-Policy: no-referrer`.
///
/// Under that policy the Fetch standard has a browser send `Origin: null`, and no `Referer`, with
/// every request that is not a GET or a HEAD, the app's own forms included. An app that also
/// refuses `Origin: null`, as a cross-site defense reasonably might, refuses its own forms in every
/// real browser, which a test client sending no Origin at all never sees. Asked only when a page
/// the create request is made from sends the policy as a header (a `<meta name="referrer">` is not
/// read), and judged only against a control: the same request, sent straight after it the way
/// the other checks send it, has to be taken, so a refusal is about the Origin and not about the
/// request.
pub(super) fn null_origin_check(
    http: &mut dyn Http,
    owned: &sv_manifest::OwnedSection,
    private: &[String],
    a: &SignedIn,
    out: &mut Outcome,
) {
    let mut session = a.session.clone();
    let own = fill(&owned.create.path, &Values::default());
    let mut policy = None;
    for path in std::iter::once(&own).chain(private.iter()) {
        let page = http.send(&get("null-origin-page", path, &session));
        if let Some(page) = page.filter(|p| (200..300).contains(&p.status)) {
            session.absorb(&page);
            policy = referrer_policy(&page).map(|p| (path.clone(), p));
            break;
        }
    }
    let Some((page, _)) = policy.filter(|(_, p)| p == "no-referrer") else {
        return;
    };
    let values = |marker| Values {
        marker,
        ..Default::default()
    };
    let (nulled, _) = send_template_as(
        http,
        "null-origin-create",
        &owned.create,
        &values("sv-probe-null-origin-5d3a"),
        &mut session,
        private,
        |r| {
            r.headers.retain(|(n, _)| {
                !n.eq_ignore_ascii_case("origin") && !n.eq_ignore_ascii_case("referer")
            });
            r.headers.push(("Origin".to_owned(), "null".to_owned()));
        },
    );
    let (control, _) = send_template(
        http,
        "null-origin-control",
        &owned.create,
        &values("sv-probe-null-origin-control-5d3a"),
        &mut session,
        private,
    );
    let refused = nulled
        .as_ref()
        .is_some_and(|r| (400..500).contains(&r.status));
    if refused && accepted(&control) {
        out.findings.push(finding_on(
            vec![
                "null-origin-page".to_owned(),
                "null-origin-control".to_owned(),
            ],
            &OWN_FORMS_REFUSED,
            "The app refuses its own forms in a real browser",
            Severity::Low,
            format!(
                "{page} sends `Referrer-Policy: no-referrer`, under which a browser sends \
                 `Origin: null` with a form. The create request sent that way, signed in and with \
                 its token, was refused ({}); sent straight after without an Origin, it was taken \
                 ({}).",
                status(&nulled),
                status(&control)
            ),
        ));
    } else if accepted(&nulled) {
        out.steps.push(format!(
            "{page} sends `Referrer-Policy: no-referrer`, and the create request sent as a browser \
             then sends it, with `Origin: null`, was taken ({})",
            status(&nulled)
        ));
    } else {
        out.steps.push(format!(
            "{page} sends `Referrer-Policy: no-referrer`; the create request sent with \
             `Origin: null` answered {} and without an Origin {}, which says nothing about the \
             Origin",
            status(&nulled),
            status(&control)
        ));
    }
}

/// Whether the create requests can be made in a form browsers send across sites without a CORS
/// preflight (V3.5.2).
///
/// A JSON request from another site makes the browser ask the app first, and an app that answers no
/// is safe from it; many apps rely on exactly that. But the same fields sent as `text/plain`, as a
/// form, or as multipart are "simple" requests a page on any site can send with the person's cookies
/// and no asking. Each goes out with another site's Origin and no token. Taken in any of the three
/// forms is a finding; refused in all three is credit, for that request. Only a 2xx is taken and only
/// a 4xx is refused: a redirect or a server error says neither, and credits nothing.
///
/// Every JSON create request stackvet.toml names is sent this way, the `owned` one first: V3.5.2 asks
/// it of sensitive functionality, not of one request (backlog 0232, part 3; ADR-053, Later). A
/// `creates` entry is first sent as the app's own page would send it, and judged only when that was
/// accepted, as the cross-site check does (backlog 0420). The credit is whole only when two or more
/// requests refused all three forms, none was left unjudged, and the manifest names no other changing
/// request, since those are not sent.
pub(super) fn simple_request_check(
    http: &mut dyn Http,
    users: &sv_manifest::UsersSection,
    owned: &sv_manifest::OwnedSection,
    owned_control: &OwnedControl,
    session: &Session,
    a: &SignedIn,
    out: &mut Outcome,
) {
    const ID: &str = "V3.5.2";
    // Each JSON create request, with the prefix its requests' ids start with. A form create request
    // is left out: a browser sends a form from another site without asking first anyway, so no
    // preflight is relied on there, and whether it is refused is the cross-site check's question.
    let creates: Vec<(bool, Create)> = creates_to_send(users, owned, "simple-request")
        .into_iter()
        .enumerate()
        .map(|(i, c)| (i == 0, c))
        .filter(|(_, c)| !c.template.json.is_empty())
        .collect();
    if creates.is_empty() {
        out.not_assessed.push((
            ID.to_owned(),
            "Every create request stackvet.toml names is a form, which a browser sends from another \
             site without asking the app first anyway, so no preflight is being relied on; whether \
             the app refuses it is the cross-site check's question (V3.5.1)."
                .to_owned(),
        ));
        return;
    }
    let Some(cross) = as_another_site_sends(session) else {
        out.not_assessed
            .push((ID.to_owned(), TOKEN_ONLY.to_owned()));
        return;
    };
    // (evidence id, path, form) for each form taken; the paths refused in all three; and each path
    // not judged, with why.
    let mut taken: Vec<(String, String, &str)> = Vec::new();
    let mut refused_at: Vec<String> = Vec::new();
    let mut unjudged: Vec<(String, String)> = Vec::new();
    for (is_owned, create) in &creates {
        let (prefix, template) = (&create.id, &create.template);
        let (control, read_back) =
            match control_for(http, users, session, create, *is_owned, owned_control) {
                Ok(found) => found,
                Err(why) => {
                    unjudged.push((template.path.clone(), why));
                    continue;
                }
            };
        let mut refused = 0;
        let mut unclear = Vec::new();
        let mut taken_here = Vec::new();
        for (n, name) in ["text/plain", "a form", "multipart"]
            .into_iter()
            .enumerate()
        {
            // A marker of its own for each form, so the record one made is not read back as another's.
            let marker = format!("sv-probe-simple-request-{n}-4e07");
            let values = Values {
                marker: &marker,
                csrf: Some(String::new()),
                ..Default::default()
            };
            let base = request(prefix, template, &values, &cross);
            let fields: Vec<(String, String)> = template
                .json
                .iter()
                .map(|(k, v)| (k.clone(), fill(v, &values)))
                .collect();
            let boundary = "sv-probe-boundary-5c1e";
            let (content_type, body) = match name {
                "text/plain" => (
                    "text/plain;charset=UTF-8".to_owned(),
                    base.body_text().into_owned(),
                ),
                "a form" => (
                    "application/x-www-form-urlencoded".to_owned(),
                    fields
                        .iter()
                        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
                        .collect::<Vec<_>>()
                        .join("&"),
                ),
                _ => (
                    format!("multipart/form-data; boundary={boundary}"),
                    fields
                        .iter()
                        .map(|(k, v)| {
                            format!(
                                "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n"
                            )
                        })
                        .chain(std::iter::once(format!("--{boundary}--\r\n")))
                        .collect(),
                ),
            };
            let mut simple = base.clone();
            simple.id = format!("{prefix}-{}", name.replace([' ', '/'], "-"));
            simple.headers.retain(|(n, _)| {
                let n = n.to_lowercase();
                n != "content-type" && !n.contains("csrf") && !n.contains("xsrf")
            });
            simple.headers.extend([
                ("Content-Type".to_owned(), content_type),
                ("Origin".to_owned(), STRANGER.to_owned()),
                ("Referer".to_owned(), format!("{STRANGER}/")),
            ]);
            simple.body = Some(body.into_bytes());
            let response = http.send(&simple);
            // Taken means the record was made, or the answer was the app's own request's (backlog 0560): a JSON
            // API that answers 200 with `{"error": ...}` to a body it cannot read took nothing.
            match response.as_ref().map(|r| r.status) {
                Some(400..=499) => refused += 1,
                Some(200..=399) => match judge_forged(
                    http,
                    read_back.as_ref(),
                    &control,
                    &response,
                    &simple.id,
                    &marker,
                    session,
                ) {
                    Made::Yes(_) => taken_here.push(name),
                    Made::No => refused += 1,
                    Made::Unclear(why) => unclear.push(format!("{name} ({why})")),
                },
                _ => unclear.push(format!("{name} ({})", status(&response))),
            }
        }
        out.steps.push(format!(
            "the create request at {} as another site could send it without a preflight: taken as \
             {}; refused {refused} of 3",
            template.path,
            if taken_here.is_empty() {
                "none".to_owned()
            } else {
                taken_here.join(", ")
            }
        ));
        if !taken_here.is_empty() {
            taken.extend(taken_here.into_iter().map(|name| {
                (
                    format!("{prefix}-{}", name.replace([' ', '/'], "-")),
                    template.path.clone(),
                    name,
                )
            }));
        } else if refused == 3 {
            refused_at.push(template.path.clone());
        } else {
            unjudged.push((
                template.path.clone(),
                format!(
                    "sent as another site could send it without a preflight, it got answers that \
                     neither took it nor refused it: {}",
                    unclear.join(", ")
                ),
            ));
        }
    }
    for (path, why) in &unjudged {
        out.not_assessed.push((
            ID.to_owned(),
            format!("The create request at {path}: {why}."),
        ));
    }
    if !taken.is_empty() {
        let protected_by_same_site = !a.set_at_login.is_empty()
            && a.set_at_login
                .iter()
                .all(|c| matches!(c.same_site.as_deref(), Some("lax") | Some("strict")));
        // The forms each path took, in the order sent: "/api/notes as text/plain and as a form".
        let mut by_path: Vec<(String, Vec<&str>)> = Vec::new();
        for (_, path, name) in &taken {
            match by_path.iter_mut().find(|(p, _)| p == path) {
                Some((_, names)) => names.push(name),
                None => by_path.push((path.clone(), vec![name])),
            }
        }
        out.findings.push(finding_on(
            taken.iter().map(|(id, _, _)| id.clone()).collect(),
            &SIMPLE_REQUEST,
            "A request another site can send without asking is accepted",
            if protected_by_same_site {
                Severity::Medium
            } else {
                Severity::High
            },
            format!(
                "The create request at {} was taken, with {}, an Origin \
                 of {STRANGER}, and no token. A browser sends those from any site without a \
                 preflight.{}",
                by_path
                    .iter()
                    .map(|(path, names)| format!(
                        "{path} when its fields came as {}",
                        names.join(" and as ")
                    ))
                    .collect::<Vec<_>>()
                    .join(", and at "),
                carried_across(session),
                if protected_by_same_site {
                    " The session cookie's SameSite would stop a browser sending it from another \
                     site, which is why this is not rated higher."
                } else {
                    ""
                }
            ),
        ));
    } else if refused_at.is_empty() {
        // Nothing judged: each create request is in `not_assessed` above, with its reason.
    } else if session.bearer.is_some() {
        out.not_assessed.push((
            ID.to_owned(),
            refused_without_the_token("in all three forms a browser sends without a preflight"),
        ));
    } else {
        let untried = not_forged(users);
        out.verified.push(
            crate::Verified::new(
                SIMPLE_REQUEST.rule_id,
                SIMPLE_REQUEST.requirement_ids,
                format!(
                    "{} sent from another origin in each of the three forms a browser sends \
                     without a preflight (text/plain, a form, multipart), and refused all three at \
                     {}{}{}",
                    if refused_at.len() == 1 {
                        "a JSON request that creates a record,".to_owned()
                    } else {
                        format!(
                            "{} JSON requests that create records, each",
                            refused_at.len()
                        )
                    },
                    refused_at.join(", "),
                    if untried.is_empty() {
                        String::new()
                    } else {
                        format!("; not sent this way: {}", untried.join(", "))
                    },
                    if unjudged.is_empty() {
                        String::new()
                    } else {
                        format!(
                            "; not judged: {}",
                            unjudged
                                .iter()
                                .map(|(path, _)| path.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }
                ),
            )
            // Every JSON create request named; one, a changing request not sent this way, or one
            // that could not be judged, is in part (ADR-053, Later).
            .in_part_if(refused_at.len() == 1 || !untried.is_empty() || !unjudged.is_empty()),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake_app::*;
    use super::super::tests::{bearer_ws_users, ws_findings, ws_run};
    use super::*;

    #[test]
    fn an_app_that_asks_for_no_referrer_and_refuses_origin_null_refuses_its_own_forms() {
        let o = run_against(
            Flaws {
                no_referrer: true,
                refuses_null_origin: true,
                ..Default::default()
            },
            &users(),
        );
        let f = o
            .findings
            .iter()
            .find(|f| f.rule_id == OWN_FORMS_REFUSED.rule_id)
            .expect("own forms refused");
        assert!(f.requirement_ids.is_empty(), "{:?}", f.requirement_ids);
        assert!(f.description.contains("/notes"), "{}", f.description);
        assert!(f.description.contains("refused (403)"), "{}", f.description);
        // The control was taken, which is what makes the refusal about the Origin.
        assert!(
            f.description.contains("it was taken (303)"),
            "{}",
            f.description
        );
        // No credit anywhere for a rule that has no requirement.
        assert!(!verified_ids(&o).contains(&OWN_FORMS_REFUSED.rule_id));
    }

    #[test]
    fn an_app_that_asks_for_no_referrer_and_takes_origin_null_is_fine() {
        // The request is sent with the page's token, as the app's own form would send it: a
        // request sent without it would be refused for the token, and read as a refusal of the
        // Origin.
        let o = run_against(
            Flaws {
                no_referrer: true,
                ..Default::default()
            },
            &users(),
        );
        assert!(o.findings.is_empty(), "{:#?}", o.findings);
        assert!(
            o.steps
                .iter()
                .any(|s| s.contains("no-referrer") && s.contains("was taken (303)")),
            "{:#?}",
            o.steps
        );
    }

    #[test]
    fn origin_null_is_not_asked_of_an_app_that_does_not_ask_for_no_referrer() {
        // Refusing `Origin: null` is sensible when no page of the app makes a browser send it.
        let o = run_against(
            Flaws {
                refuses_null_origin: true,
                ..Default::default()
            },
            &users(),
        );
        assert!(o.findings.is_empty(), "{:#?}", o.findings);
        assert!(
            !o.steps.iter().any(|s| s.contains("no-referrer")),
            "{:#?}",
            o.steps
        );
    }

    #[test]
    fn a_refusal_that_the_control_shares_is_not_about_the_origin() {
        // With the anti-forgery check broken the other way, nothing is taken: the refusal of the
        // `Origin: null` request says nothing, and the check says so rather than finding.
        let mut app = FakeApp::new(Flaws {
            no_referrer: true,
            refuses_null_origin: true,
            ..Default::default()
        });
        let acc = accounts();
        app.users
            .insert(acc.a.user.clone(), (acc.a.password.clone(), false));
        let mut steps = Vec::new();
        let a = sign_in(&mut app, &users(), "a", &acc.a, &mut steps).expect("signed in");
        let mut owned = users().owned.unwrap();
        // A create request the app never takes: it names no token field.
        owned.create.form.remove("csrf_token");
        let mut out = Outcome::default();
        null_origin_check(&mut app, &owned, &users().private, &a, &mut out);
        assert!(out.findings.is_empty(), "{:#?}", out.findings);
        assert!(
            out.steps
                .iter()
                .any(|s| s.contains("says nothing about the Origin")),
            "{:#?}",
            out.steps
        );
    }

    /// An app with one page and one form, for the `Origin: null` check alone: its page sends
    /// `policy`, and its form is taken with the token, from `Origin: null` only when `take_null`,
    /// and at all only when `take_any`.
    struct NullOriginApp {
        policy: &'static str,
        take_null: bool,
        take_any: bool,
        sent: Vec<ProbeRequest>,
    }

    impl Http for NullOriginApp {
        fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
            self.sent.push(r.clone());
            let respond = |status, headers: Vec<(String, String)>| ProbeResponse {
                id: String::new(),
                status,
                headers,
                body: "<input name='csrf_token' value='t0k'>".to_owned(),
            };
            if r.method == "GET" {
                return Some(respond(
                    200,
                    vec![("referrer-policy".to_owned(), self.policy.to_owned())],
                ));
            }
            let null = r.headers.iter().any(|(k, v)| k == "Origin" && v == "null");
            let token = r.body_text().contains("csrf_token=t0k");
            let taken = self.take_any && token && (self.take_null || !null);
            Some(respond(if taken { 303 } else { 403 }, vec![]))
        }
    }

    fn against_null_origin_app(
        policy: &'static str,
        take_null: bool,
        take_any: bool,
    ) -> (Outcome, Vec<ProbeRequest>) {
        let mut app = NullOriginApp {
            policy,
            take_null,
            take_any,
            sent: Vec::new(),
        };
        let a = SignedIn {
            session: Session::default(),
            set_at_login: Vec::new(),
            before_login: Vec::new(),
            landed: String::new(),
            answer: String::new(),
            limited: false,
        };
        let mut out = Outcome::default();
        null_origin_check(&mut app, &users().owned.unwrap(), &[], &a, &mut out);
        (out, app.sent)
    }

    #[test]
    fn the_origin_null_request_is_the_apps_own_form_as_a_browser_sends_it() {
        let (out, sent) = against_null_origin_app("no-referrer", false, true);
        assert_eq!(rule_ids(&out), [OWN_FORMS_REFUSED.rule_id]);
        let nulled = sent
            .iter()
            .find(|r| r.id == "null-origin-create")
            .expect("sent");
        assert!(
            nulled
                .headers
                .iter()
                .any(|(k, v)| k == "Origin" && v == "null"),
            "{:?}",
            nulled.headers
        );
        assert!(!nulled.headers.iter().any(|(k, _)| k == "Referer"));
        assert!(
            nulled.body_text().contains("csrf_token=t0k"),
            "{:?}",
            nulled.body
        );
        let (out, _) = against_null_origin_app("no-referrer", true, true);
        assert!(out.findings.is_empty(), "{:#?}", out.findings);
    }

    #[test]
    fn origin_null_is_asked_only_under_a_policy_that_ends_in_no_referrer() {
        // A later value a browser knows replaces the first, so this page's forms carry its origin.
        let (out, sent) = against_null_origin_app("no-referrer, same-origin", false, true);
        assert!(out.findings.is_empty(), "{:#?}", out.findings);
        assert!(!sent.iter().any(|r| r.id == "null-origin-create"));
    }

    #[test]
    fn an_app_that_takes_no_form_at_all_is_not_found_refusing_origin_null() {
        let (out, _) = against_null_origin_app("no-referrer", false, false);
        assert!(out.findings.is_empty(), "{:#?}", out.findings);
        assert!(
            out.steps
                .iter()
                .any(|s| s.contains("says nothing about the Origin")),
            "{:#?}",
            out.steps
        );
    }

    #[test]
    fn the_referrer_policy_is_the_last_value_a_browser_knows() {
        let with = |value: &str| ProbeResponse {
            id: String::new(),
            status: 200,
            headers: vec![("referrer-policy".to_owned(), value.to_owned())],
            body: String::new(),
        };
        assert_eq!(
            referrer_policy(&with("no-referrer")).as_deref(),
            Some("no-referrer")
        );
        assert_eq!(
            referrer_policy(&with("no-referrer, strict-origin-when-cross-origin")).as_deref(),
            Some("strict-origin-when-cross-origin")
        );
        assert_eq!(
            referrer_policy(&with("No-Referrer, made-up-policy")).as_deref(),
            Some("no-referrer")
        );
        assert_eq!(referrer_policy(&with("made-up-policy")), None);
    }

    /// `users()`, with the owned record behind a JSON API.
    pub(super) fn with_json_api() -> UsersSection {
        let mut u = users();
        u.owned = Some(sv_manifest::OwnedSection {
            limits: Vec::new(),
            create: RequestTemplate {
                method: "POST".into(),
                path: "/api/notes".into(),
                form: BTreeMap::new(),
                json: [("text".to_owned(), "{marker}".to_owned())].into(),
            },
            read: Some("/api/notes/{id}".into()),
            id_field: None,
            list: None,
            update: None,
            delete: None,
        });
        u
    }

    fn simple_request_named(o: &Outcome) -> Vec<String> {
        o.not_assessed
            .iter()
            .filter(|(ids, _)| ids.split(", ").any(|i| i == "V3.5.2"))
            .map(|(_, why)| why.clone())
            .collect()
    }

    #[test]
    fn a_json_api_that_takes_json_alone_is_credited_for_the_preflight_it_relies_on() {
        let o = run_against(Flaws::default(), &with_json_api());
        // One request, the one creating the `owned` record (ADR-053, Later).
        assert!(credited_in_part(&o, SIMPLE_REQUEST.rule_id));
        assert!(
            verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id),
            "{:?}\n{:?}",
            o.steps,
            o.not_assessed
        );
        assert!(!rule_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
        // The record really was made through the API, or none of this means anything.
        assert!(
            o.steps
                .iter()
                .any(|s| s.contains("created a record at /api/notes/")),
            "{:?}",
            o.steps
        );
    }

    #[test]
    fn each_simple_form_the_api_takes_is_named_in_the_finding() {
        for (flaws, says, not) in [
            (
                Flaws {
                    api_parses_any_type: true,
                    ..Default::default()
                },
                "text/plain",
                "multipart",
            ),
            (
                Flaws {
                    api_takes_forms: true,
                    ..Default::default()
                },
                "a form and as multipart",
                "text/plain",
            ),
        ] {
            let o = run_against(flaws, &with_json_api());
            let f = o
                .findings
                .iter()
                .find(|f| f.rule_id == SIMPLE_REQUEST.rule_id)
                .unwrap_or_else(|| panic!("{says}: no finding: {:?}", o.steps));
            assert!(f.description.contains(says), "{}", f.description);
            assert!(!f.description.contains(not), "{}", f.description);
            assert!(!verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
        }
    }

    #[test]
    fn an_api_that_checks_the_origin_is_credited_too() {
        let o = run_against(
            Flaws {
                api_parses_any_type: true,
                api_takes_forms: true,
                api_checks_origin: true,
                ..Default::default()
            },
            &with_json_api(),
        );
        assert!(
            verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id),
            "{:?}",
            o.steps
        );
        assert!(!rule_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
    }

    #[test]
    fn a_redirect_is_neither_taken_nor_refused_and_a_form_needs_no_preflight() {
        let o = run_against(
            Flaws {
                api_redirects_refusals: true,
                ..Default::default()
            },
            &with_json_api(),
        );
        assert!(!verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
        assert!(!rule_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
        assert!(
            simple_request_named(&o)
                .iter()
                .any(|w| w.contains("neither took it nor refused it")),
            "{:?}",
            o.not_assessed
        );
        // Two of the three refused and the third a redirect is not three refused.
        let o = run_against(
            Flaws {
                api_redirects_multipart: true,
                ..Default::default()
            },
            &with_json_api(),
        );
        assert!(
            !verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id),
            "{:?}",
            o.steps
        );
        assert!(
            simple_request_named(&o)
                .iter()
                .any(|w| w.contains("multipart (302 where the control answered 201)")),
            "{:?}",
            o.not_assessed
        );
        // The ordinary notes page takes a form, which no preflight ever guarded.
        let o = run_against(Flaws::default(), &users());
        assert!(!verified_ids(&o).contains(&SIMPLE_REQUEST.rule_id));
        assert!(
            simple_request_named(&o)
                .iter()
                .any(|w| w.contains("is a form")),
            "{:?}",
            o.not_assessed
        );
    }

    // --------------------------------------------------------------------------------------------
    // V4.4.2 for a private WebSocket

    fn origin_found(o: &Outcome) -> bool {
        rule_ids(o).contains(&WS_FOREIGN_ORIGIN.rule_id)
    }

    fn origin_credited(o: &Outcome) -> bool {
        verified_ids(o).contains(&WS_FOREIGN_ORIGIN.rule_id)
    }

    #[test]
    fn a_private_socket_that_checks_the_origin_is_credited() {
        let o = ws_run(Flaws::default());
        assert!(origin_credited(&o), "{:?}", o.steps);
        // One handshake from one foreign site (ADR-053, Later).
        assert!(credited_in_part(&o, WS_FOREIGN_ORIGIN.rule_id));
        assert!(!origin_found(&o));
        assert!(
            o.steps
                .iter()
                .any(|s| s.contains("signed in, from another site: refused")),
            "{:?}",
            o.steps
        );
    }

    #[test]
    fn a_private_socket_that_takes_any_origin_is_found() {
        let o = ws_run(Flaws {
            ws_any_origin: true,
            ..Default::default()
        });
        assert!(origin_found(&o), "{:?}", o.steps);
        assert!(!origin_credited(&o));
        // Only the origin is wrong: the session checks still hold.
        assert!(ws_findings(&o).is_empty(), "{:?}", o.findings);
    }

    #[test]
    fn a_socket_open_to_anybody_is_found_for_the_origin_too() {
        let o = ws_run(Flaws {
            ws_open: true,
            ..Default::default()
        });
        assert!(origin_found(&o), "{:?}", o.steps);
        assert!(!origin_credited(&o));
    }

    #[test]
    fn with_a_bearer_session_the_origin_is_still_asked() {
        let o = run_against(Flaws::default(), &bearer_ws_users());
        assert!(origin_credited(&o), "{:?}", o.steps);
        let o = run_against(
            Flaws {
                ws_any_origin: true,
                ..Default::default()
            },
            &bearer_ws_users(),
        );
        assert!(origin_found(&o), "{:?}", o.steps);
    }

    #[test]
    fn a_socket_refusing_everybody_is_not_asked_about_the_origin() {
        let o = ws_run(Flaws {
            ws_refuses_all: true,
            ..Default::default()
        });
        assert!(!origin_found(&o) && !origin_credited(&o), "{:?}", o.steps);
    }

    /// The JSON API, signed in to by a token in JSON that the app's page sends back in an
    /// `Authorization` header (gap analysis 2.1).
    fn with_token_api() -> UsersSection {
        let mut u = with_json_api();
        u.login = Some(RequestTemplate {
            method: "POST".into(),
            path: "/api/login".into(),
            form: BTreeMap::new(),
            json: [("email", "{user}"), ("password", "{password}")]
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        });
        u.token_field = Some("token".into());
        u.logout = None;
        u
    }

    fn why_not(o: &Outcome, id: &str) -> Vec<String> {
        o.not_assessed
            .iter()
            .filter(|(ids, _)| ids.split(", ").any(|i| i == id))
            .map(|(_, why)| why.clone())
            .collect()
    }

    #[test]
    fn an_app_signed_in_by_a_token_alone_is_not_said_to_take_requests_from_other_sites() {
        // Accepts any Origin, with no token of its own, in every form: had the forged requests kept
        // the `Authorization` header, both would be findings no other site could cause.
        let o = run_against(
            Flaws {
                api_parses_any_type: true,
                api_takes_forms: true,
                ..Default::default()
            },
            &with_token_api(),
        );
        // The token really signed in and made a record, or nothing here means anything.
        assert!(
            o.steps
                .iter()
                .any(|s| s.contains("created a record at /api/notes/")),
            "{:?}",
            o.steps
        );
        for rule in [FORGERY.rule_id, SIMPLE_REQUEST.rule_id] {
            assert!(!rule_ids(&o).contains(&rule), "{rule}: {:#?}", o.findings);
            assert!(!verified_ids(&o).contains(&rule), "{rule} credited");
        }
        for id in ["V3.5.1", "V3.5.2"] {
            assert!(
                why_not(&o, id)
                    .iter()
                    .any(|w| w.contains("`Authorization` header, with no cookie")),
                "{id}: {:?}",
                o.not_assessed
            );
        }
    }

    #[test]
    fn a_cookie_that_signs_in_beside_the_token_is_still_found_taking_them() {
        let o = run_against(
            Flaws {
                api_parses_any_type: true,
                token_login_sets_cookie: true,
                ..Default::default()
            },
            &with_token_api(),
        );
        let forged = o
            .findings
            .iter()
            .find(|f| f.rule_id == FORGERY.rule_id)
            .expect("the cookie alone signed the forged request in");
        assert!(
            forged.description.contains("cookies"),
            "{}",
            forged.description
        );
        assert!(
            rule_ids(&o).contains(&SIMPLE_REQUEST.rule_id),
            "{:?}",
            o.steps
        );
    }

    #[test]
    fn a_refusal_without_the_token_is_not_credited() {
        // The cookie beside the token, and an app that refuses other origins: refused, but a
        // refusal with the token left off may only mean the cookie signs nobody in.
        let o = run_against(
            Flaws {
                api_checks_origin: true,
                token_login_sets_cookie: true,
                ..Default::default()
            },
            &with_token_api(),
        );
        for (rule, id) in [
            (FORGERY.rule_id, "V3.5.1"),
            (SIMPLE_REQUEST.rule_id, "V3.5.2"),
        ] {
            assert!(!rule_ids(&o).contains(&rule), "{rule}: {:#?}", o.findings);
            assert!(!verified_ids(&o).contains(&rule), "{rule} credited");
            assert!(
                why_not(&o, id).iter().any(|w| w.contains("not credited")),
                "{id}: {:?}",
                o.not_assessed
            );
        }
    }
}

#[cfg(test)]
mod creates_tests;

#[cfg(test)]
mod control_tests;

#[cfg(test)]
mod simple_request_tests;

#[cfg(test)]
mod read_back_tests;

#[cfg(test)]
mod shared_token_tests;

#[cfg(test)]
mod null_origin_tests;

#[cfg(test)]
mod other_token_tests;
