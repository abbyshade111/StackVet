//! Whether a value the app reads from an address reaches a template (V1.3.7), a command line (V1.2.5), or a file's path
//! (V5.3.2) as something other than text (backlog 0894, ADR-178).
//!
//! As the SQL probe is (ADR-038): only requests that read (GET), with A's session, at the same places, and only on the copy
//! of the app `sv` started. Only ever a finding: a few values in a few addresses are not every place an app builds one.

use super::sql::{Spot, encode_value};
use super::*;

/// How one kind of code is told apart from text: a sum in each way that kind of code would work it out.
struct Sums {
    rule: &'static Rule,
    /// In a request's id.
    id: &'static str,
    title: &'static str,
    /// What was added, in the step.
    what: &'static str,
    /// Each way of writing it, with `{sum}` where the sum goes.
    forms: &'static [&'static str],
}

const TEMPLATE: Sums = Sums {
    rule: &TEMPLATE_INJECTION,
    id: "template",
    title: "A value in a web address is run as part of a template",
    what: "a sum written as four template languages write one",
    forms: &["{{{sum}}}", "${{sum}}", "<%= {sum} %>", "#{{sum}}"],
};

/// The shell only prints. The first is worked out wherever the value stands, inside double quotes too; the second ends the
/// command before it; and the third closes a single quote first.
const COMMAND: Sums = Sums {
    rule: &COMMAND_INJECTION,
    id: "command",
    title: "A value in a web address is run as part of a command",
    what: "a sum written as a command line writes one",
    forms: &["$(({sum}))", ";echo $(({sum}));", "';echo $(({sum}));'"],
};

/// Two made-up numbers of five digits as a sum, and what they come to: nine or ten digits that no page holds by chance.
/// `None` when the system has no randomness to give.
fn made_up_sum() -> Option<(String, String)> {
    let bytes = crate::signed::random(4).ok()?;
    let number = |at: usize| 20_011 + u64::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let (a, b) = (number(0), number(2));
    Some((format!("{a}*{b}"), (a * b).to_string()))
}

/// Asks for `spot` holding `value`, and gives back the answer's text, whatever its status: a page of the app's own error
/// that holds what the probe looks for shows as much as any other.
fn text_of(http: &mut dyn Http, session: &Session, id: &str, spot: &Spot, value: &str) -> String {
    let path = spot.template.replacen("{}", &encode_value(value), 1);
    http.send(&get(id, &path, session))
        .map(|answer| answer.body)
        .unwrap_or_default()
}

/// Adds a sum to `spot` in each of the forms of `sums`, until one is worked out: its product in the answer, twice, with new
/// numbers the second time, and not when the same numbers were sent as plain text, as a page that works sums out on purpose
/// would have it.
fn sum_check(
    http: &mut dyn Http,
    session: &Session,
    (spot, prefix): (&Spot, &str),
    sums: &Sums,
    out: &mut Outcome,
) {
    let mut found = None;
    for (n, form) in sums.forms.iter().enumerate() {
        let id = |part: &str| format!("{prefix}-{}-{}-{part}", sums.id, n + 1);
        let mut worked_out = |part: &str, form: &str| {
            let (sum, product) = made_up_sum()?;
            let value = format!("{}{}", spot.value, form.replacen("{sum}", &sum, 1));
            Some(text_of(http, session, &id(part), spot, &value).contains(&product))
        };
        if worked_out("first", form) == Some(true)
            && worked_out("again", form) == Some(true)
            && worked_out("plain", " {sum}") == Some(false)
        {
            found = Some((*form, [id("first"), id("again"), id("plain")]));
            break;
        }
    }
    out.steps.push(format!(
        "added {} to {}: {}",
        sums.what,
        spot.place,
        if found.is_some() {
            "the answer held what it comes to"
        } else {
            "never worked out in the answer"
        }
    ));
    if let Some((form, evidence)) = found {
        out.findings.push(finding_on(
            evidence.into(),
            sums.rule,
            &crate::finding::naming(sums.title, &spot.named),
            Severity::Critical,
            format!(
                "With `{}` added to {}, A and B being two made-up numbers, the app's answer held what they come to, and did \
                 so again with two new ones. The same numbers sent as plain text were not worked out.",
                form.replacen("{sum}", "A*B", 1),
                spot.place
            ),
        ));
    }
}

/// The ways to a file from wherever the app looks: climbing, climbing in a form that is still a climb once `../` has been
/// taken out of it, and whole.
const CLIMBS: [&str; 3] = [
    "../../../../../../../../../../",
    "....//....//....//....//....//....//....//....//....//....//",
    "/",
];

/// Whether `text` holds the first line every system's list of accounts has: `root`, its password's place, and two zeros.
fn holds_the_account_list(text: &str) -> bool {
    text.match_indices("root:").any(|(at, start)| {
        text[at + start.len()..]
            .split_once(':')
            .is_some_and(|(password, rest)| password.len() <= 1 && rest.starts_with("0:0:"))
    })
}

/// Puts the way to `/etc/passwd`, which every ordinary container has, where `spot`'s value was. A finding when its first
/// line comes back, and comes back neither for the same way to a file that is not there, as an app that always shows it would
/// have it, nor for the file's name in plain words or with a letter missing, as a search that found somebody's note about it
/// would, by its words or by any part of them.
fn path_check(
    http: &mut dyn Http,
    session: &Session,
    (spot, prefix): (&Spot, &str),
    out: &mut Outcome,
) {
    let mut found = None;
    for (n, climb) in CLIMBS.iter().enumerate() {
        let id = |part: &str| format!("{prefix}-path-{}-{part}", n + 1);
        let mut shown = |part: &str, value: &str| {
            holds_the_account_list(&text_of(http, session, &id(part), spot, value))
        };
        if shown("file", &format!("{climb}etc/passwd"))
            && !shown("missing", &format!("{climb}etc/sv-is-not-there"))
            && !shown("words", "etc passwd")
            && !shown("part", "tc/passwd")
        {
            found = Some((*climb, ["file", "missing", "words", "part"].map(id)));
            break;
        }
    }
    out.steps.push(format!(
        "put the way to a file outside the app's folder where the value of {} goes: {}",
        spot.place,
        if found.is_some() {
            "the answer held the file"
        } else {
            "never answered with the file"
        }
    ));
    if let Some((climb, evidence)) = found {
        out.findings.push(finding_on(
            evidence.into(),
            &FILE_OUTSIDE_FOLDER,
            &crate::finding::naming(
                "A value in a web address opens files outside the app's folder",
                &spot.named,
            ),
            Severity::Critical,
            format!(
                "With `{climb}etc/passwd` in place of {}, the app answered with that file, the system's list of accounts, \
                 from the container `sv` ran it in. The same way to a file that is not there did not show it, nor did the \
                 file's name in plain words.",
                spot.place
            ),
        ));
    }
}

/// The three checks, at each place `sql::spots` finds. Each is asked unchanged first, and left alone when that is not a
/// success: a page that does not answer an ordinary value says nothing about another.
pub(super) fn injection_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    a: &SignedIn,
    record: Option<&str>,
    out: &mut Outcome,
) {
    for (k, (spot, _)) in sql::spots(users, record).iter().enumerate() {
        let prefix = format!("inject-{}", k + 1);
        let plain = spot.template.replacen("{}", &encode_value(&spot.value), 1);
        let answer = http.send(&get(&format!("{prefix}-unchanged"), &plain, &a.session));
        if !answer.is_some_and(|r| (200..300).contains(&r.status)) {
            out.steps.push(format!(
                "asked for {} unchanged: not a success, so no template, command, or path was tried there",
                spot.place
            ));
            continue;
        }
        let at = (spot, prefix.as_str());
        sum_check(http, &a.session, at, &TEMPLATE, out);
        sum_check(http, &a.session, at, &COMMAND, out);
        path_check(http, &a.session, at, out);
    }
}

#[cfg(test)]
#[path = "injected_tests.rs"]
mod tests;
