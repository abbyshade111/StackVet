//! A highly sensitive action asks for the password again (V7.5.3), asked only at level 3 (ADR-161, ADR-163).
//!
//! Each action stackvet.toml names under `sensitive` is sent with a wrong password and then with the right one, each
//! from a sign-in of its own and with a marker of its own, and the entry's `check` page is read after each. The wrong
//! password's marker showing is the finding. Its never showing counts only beside the right password's showing:
//! otherwise an action that never works would read as one that refuses. An entry that asks for no password anywhere
//! is sent once, and its marker showing is the same finding.
//!
//! Only the page decides: an answer's status says nothing about whether the action took. A request answered with a
//! server error, the rate limiter, or nothing at all leaves the action not judged, so a crash cannot read as a refusal
//! (the crash guard, `crash_tests`).

use super::*;

const REQUIREMENT: &str = "V7.5.3";

/// What one try of an action showed on its `check` page.
enum Tried {
    Shown,
    NotShown,
    /// Not known, and why, in words that follow the action's name.
    Unknown(String),
}

/// Whether the request was answered by the app itself: not a server error, the rate limiter, or silence.
fn answered(answer: &Option<ProbeResponse>) -> bool {
    answer_of(answer.as_ref()).answered().is_some()
}

/// One try of `action` as `account`, giving `password` wherever it asks for one: a sign-in of its own, shown working by
/// opening `private` (an action sent by nobody signed in is refused for that alone: the crash guard found the credit
/// that let through), `confirm` first when there is one, the action with `marker`, and then the `check` page, read
/// again from a new sign-in when the session no longer opens it (an app may sign the person out after a wrong
/// password).
fn attempt(
    http: &mut dyn Http,
    users: &UsersSection,
    action: &sv_manifest::SensitiveAction,
    (account, password, marker): (&Account, &str, &str),
    (id, private): (&str, &str),
    steps: &mut Vec<String>,
) -> Tried {
    let Some(signed_in) = sign_in(http, users, id, account, steps) else {
        return Tried::Unknown(
            "could not be tried: the sign-in before it got no answer".to_owned(),
        );
    };
    let mut session = signed_in.session;
    let opened = http.send(&get(&format!("{id}-signed-in"), private, &session));
    if !ok(&opened) {
        return Tried::Unknown(format!(
            "could not be tried: after the sign-in before it, {private} answered {}, so the session was not shown \
             signed in",
            status(&opened)
        ));
    }
    let values = Values {
        user: &account.user,
        password,
        marker,
        ..Default::default()
    };
    if let Some(confirm) = &action.confirm {
        let given = send_template(
            http,
            &format!("{id}-confirm"),
            confirm,
            &values,
            &mut session,
            &users.private,
        )
        .0;
        if !answered(&given) {
            return Tried::Unknown(format!(
                "could not be judged: its `confirm` request, at {}, was answered {}",
                confirm.path,
                status(&given)
            ));
        }
    }
    let request = action.request();
    let sent = send_template(
        http,
        &format!("{id}-action"),
        &request,
        &values,
        &mut session,
        &users.private,
    )
    .0;
    if !answered(&sent) {
        return Tried::Unknown(format!(
            "could not be judged: it was answered {}",
            status(&sent)
        ));
    }
    let mut page = http.send(&get(&format!("{id}-check"), &action.check, &session));
    if !ok(&page) {
        if let Some(again) = sign_in(http, users, &format!("{id}-again"), account, steps) {
            page = http.send(&get(
                &format!("{id}-check-again"),
                &action.check,
                &again.session,
            ));
        }
    }
    match &page {
        Some(p) if (200..300).contains(&p.status) => {
            if p.body.contains(marker) {
                Tried::Shown
            } else {
                Tried::NotShown
            }
        }
        _ => Tried::Unknown(format!(
            "could not be judged: its `check` page, {}, answered {}",
            action.check,
            status(&page)
        )),
    }
}

pub(super) fn sensitive_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    confirm: Option<&str>,
    out: &mut Outcome,
) {
    let not_assessed = |out: &mut Outcome, why: String| {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!("A highly sensitive action asking for the password again: {why}"),
        ));
    };
    if users.sensitive.is_empty() {
        return not_assessed(
            out,
            "stackvet.toml names no action the app counts as highly sensitive. Add each under `[stack.run.users]` as \
             `[[stack.run.users.sensitive]]`, with `{password}` where the app asks for the password again, \
             `{marker}` in a field, and `check`, a private page where the marker shows once the action has taken."
                .to_owned(),
        );
    }
    let Some(confirm) = confirm else {
        return not_assessed(
            out,
            "no private page was shown opening for a signed-in user, so a sign-in could not be shown working first."
                .to_owned(),
        );
    };
    let spare = &accounts.spare;
    if spare.len() < 32 {
        return not_assessed(
            out,
            "the run had no spare values to make passwords from.".to_owned(),
        );
    }
    let account = match &users.signup {
        Some(signup) => {
            let account = Account {
                user: format!("sensitive.{}", accounts.a.user),
                password: format!("Se-{}-aZ9!", &spare[2..26]),
            };
            sign_up(http, users, signup, "sensitive", &account);
            account
        }
        None => accounts.a.clone(),
    };
    if !super::passwords::account_works(http, users, "sensitive", &account, confirm, &mut out.steps)
    {
        return not_assessed(
            out,
            format!(
                "the account it is tried with, {}, could not be shown signed in (it did not open {confirm}).",
                account.user
            ),
        );
    }
    let wrong = format!("Wr-{}-aZ9!", &spare[6..30]);
    let tag = &spare[..8];

    let mut taken = Vec::new();
    let mut taken_ids = Vec::new();
    let mut credited = Vec::new();
    let mut unjudged = Vec::new();
    for (i, action) in users.sensitive.iter().enumerate() {
        let label = format!("{} {}", action.method, action.path);
        if !action.asks_password() {
            let marker = format!("sv-sensitive-{tag}-{i}-plain");
            let id = format!("sensitive-{i}");
            match attempt(
                http,
                users,
                action,
                (&account, &account.password, &marker),
                (&id, confirm),
                &mut out.steps,
            ) {
                Tried::Shown => {
                    taken_ids.push(format!("{id}-action"));
                    taken.push(format!(
                        "{label} took with no password asked for again: its marker showed on {}",
                        action.check
                    ));
                }
                Tried::NotShown => unjudged.push(format!(
                    "{label} carries no `{{password}}`, neither in it nor in a `confirm`, and sent once it did not show \
                     on {}, so it was not shown working at all",
                    action.check
                )),
                Tried::Unknown(why) => unjudged.push(format!("{label} {why}")),
            }
            continue;
        }
        let wrong_marker = format!("sv-sensitive-{tag}-{i}-wrong");
        let wrong_id = format!("sensitive-{i}-wrong");
        match attempt(
            http,
            users,
            action,
            (&account, &wrong, &wrong_marker),
            (&wrong_id, confirm),
            &mut out.steps,
        ) {
            Tried::Shown => {
                taken_ids.push(format!("{wrong_id}-action"));
                taken.push(format!(
                    "{label} took with a wrong password: its marker showed on {}",
                    action.check
                ));
                continue;
            }
            Tried::Unknown(why) => {
                unjudged.push(format!("{label}, sent with a wrong password, {why}"));
                continue;
            }
            Tried::NotShown => {}
        }
        let right_marker = format!("sv-sensitive-{tag}-{i}-right");
        match attempt(
            http,
            users,
            action,
            (&account, &account.password, &right_marker),
            (&format!("sensitive-{i}-right"), confirm),
            &mut out.steps,
        ) {
            Tried::Shown => credited.push(label),
            Tried::NotShown => unjudged.push(format!(
                "{label} did not show on {} with the wrong password, nor with the right one, so the refusal says \
                 nothing: the action may not work as stackvet.toml writes it. If the app asks for a one-time code \
                 rather than the password, `sv` does not try that yet",
                action.check
            )),
            Tried::Unknown(why) => unjudged.push(format!("{label}, sent with the right password, {why}")),
        }
    }

    if !taken.is_empty() {
        out.findings.push(finding_on(
            taken_ids,
            &SENSITIVE_WITHOUT_SIGN_IN,
            "A highly sensitive action is taken without the password asked for again",
            Severity::Medium,
            format!(
                "Signed in as {}: {}. An app that counts a sign-in made a moment earlier as fresh enough still leaves \
                 the gap: whoever has the session can take the action, so ask again just before it.",
                account.user,
                taken.join("; ")
            ),
        ));
    }
    for why in &unjudged {
        not_assessed(out, format!("{why}."));
    }
    if taken.is_empty() && unjudged.is_empty() && !credited.is_empty() {
        out.verified.push(
            crate::Verified::new(
                SENSITIVE_WITHOUT_SIGN_IN.rule_id,
                SENSITIVE_WITHOUT_SIGN_IN.requirement_ids,
                format!(
                    "the action{} stackvet.toml names as highly sensitive ({}), each refused with a wrong password and \
                     taken with the right one, as {}; whether these are all the app's highly sensitive actions is the \
                     owner's word",
                    if credited.len() == 1 { "" } else { "s" },
                    credited.join(", "),
                    account.user
                ),
            )
            .in_part(),
        );
    }
}

#[cfg(test)]
#[path = "sensitive_tests.rs"]
mod tests;
