//! The rules for a new password, asked where a password is changed (V6.2.1 and V6.2.4; backlog 1055, ADR-055).
//!
//! `passwords.rs` asks them at sign-up. An app checks a new password in two places, and one that forgets the second lets
//! everybody go around the first: V6.2.4 names both. So once a change of password is known to work, the same account
//! asks to change to a short password, to three common ones, and last to a random one of the common ones' shape.
//!
//! **What a refusal rests on.** Not what the app answers: an app can say yes and change nothing. The changes are asked one
//! after another in one session, each giving the same current password. When the last one, the random one, then signs
//! in, that current password was still the right one, so none before it had taken, and changes were still being taken. An
//! app that takes only so many changes, or whose session ended, refuses the random one too, and nothing is said for it.
//!
//! It costs an app that refuses them one sign-in, since an app may limit those (`SIGN_INS_IN_A_RUN`).

use super::passwords::{COMMON, COMMON_MORE, account_works, signed_in_works};
use super::*;

const COMMON_LABELS: [&str; 3] = ["to-common", "to-common-b", "to-common-c"];

/// What a round of changes showed.
enum Round {
    /// The change to the password at this place took, and those before it were refused.
    Took(usize),
    /// None took, and a random password of the common ones' shape did.
    AllRefused,
    /// None took, nor did the random one of their shape, and a long one of every kind did.
    OnlyStrongTook,
    /// No change was taken any more.
    NoneTook,
    /// The account signs in with no password known here.
    Lost,
}

struct Asking<'a> {
    http: &'a mut dyn Http,
    users: &'a UsersSection,
    change: &'a RequestTemplate,
    confirm: &'a str,
    like_common: String,
    strong: String,
}

impl Asking<'_> {
    fn ask(&mut self, label: &str, account: &Account, new: &str, session: &mut Session) {
        let values = Values {
            user: &account.user,
            password: &account.password,
            new_password: new,
            ..Default::default()
        };
        let pages = &self.users.private;
        let id = format!("change-password-{label}");
        send_template(self.http, &id, self.change, &values, session, pages);
    }

    fn works(&mut self, label: &str, user: &str, password: &str, steps: &mut Vec<String>) -> bool {
        let account = Account {
            user: user.to_owned(),
            password: password.to_owned(),
        };
        account_works(self.http, self.users, label, &account, self.confirm, steps)
    }

    /// Asks for each of `tries`, then for the random one, and finds which took.
    fn round(
        &mut self,
        tries: &[(&'static str, String)],
        account: &Account,
        session: &mut Session,
        steps: &mut Vec<String>,
    ) -> Round {
        let (like_common, strong) = (self.like_common.clone(), self.strong.clone());
        for (label, password) in tries {
            self.ask(label, account, password, session);
        }
        self.ask("to-like-common", account, &like_common, session);
        steps.push(format!(
            "asked to change the password to {} that should be refused, and then to a random one",
            tries.len()
        ));
        let user = &account.user;
        if self.works("to-like-common", user, &like_common, steps) {
            return Round::AllRefused;
        }
        if self.works("kept", user, &account.password, steps) {
            self.ask("to-strong", account, &strong, session);
            return if self.works("to-strong", user, &strong, steps) {
                Round::OnlyStrongTook
            } else {
                Round::NoneTook
            };
        }
        tries
            .iter()
            .position(|(label, password)| self.works(label, user, password, steps))
            .map_or(Round::Lost, Round::Took)
    }
}

/// Asks the two rules of an account whose password was just changed through `change`: `account` has the password it now
/// has, and `session` is signed in with it.
pub(super) fn password_rules_at_change(
    http: &mut dyn Http,
    users: &UsersSection,
    change: &RequestTemplate,
    (account, session): (&Account, Session),
    confirm: &str,
    spare: &str,
    out: &mut Outcome,
) {
    let mut asking = Asking {
        http,
        users,
        change,
        confirm,
        like_common: spare[16..28].to_owned(),
        strong: format!("N4-{}-aZ9!", &spare[1..25]),
    };
    let short = format!("T{}aZ9!", &spare[4..6]);
    let words = [COMMON, COMMON_MORE[0], COMMON_MORE[1]];
    let common = COMMON_LABELS.into_iter().zip(words.map(str::to_owned));
    let (mut account, mut session) = (account.clone(), session);
    let mut tries = vec![("to-short", short.clone())];
    tries.extend(common);

    let mut round = asking.round(&tries, &account, &mut session, &mut out.steps);
    let short_took = matches!(round, Round::Took(0));
    if short_took {
        found(
            &SHORT_PASSWORD,
            "A password shorter than 8 characters is accepted when a password is changed",
            "to-short",
            format!(
                "The app let an account change its password to the 7-character password `{short}` \
                 and sign in with it."
            ),
            out,
        );
        // The rest once more, from the password it has now.
        tries.remove(0);
        account.password = short;
        let again = signed_in_works(
            asking.http,
            users,
            "after-short",
            &account,
            confirm,
            &mut out.steps,
        );
        round = match again {
            Some(fresh) => {
                session = fresh;
                asking.round(&tries, &account, &mut session, &mut out.steps)
            }
            None => Round::Lost,
        };
    }

    let short_refused = format!(
        "a 7-character password when a password is changed, refused where {} was accepted",
        match round {
            Round::OnlyStrongTook => "a 32-character one",
            _ => "a 12-character one",
        }
    );
    match round {
        Round::Took(at) => {
            let (label, word) = &tries[at];
            found(
                &COMMON_PASSWORD,
                "A common password is accepted when a password is changed",
                label,
                format!(
                    "The app let an account change its password to `{word}`, which is among the \
                     3000 most common passwords, and sign in with it."
                ),
                out,
            );
        }
        Round::AllRefused => refused(
            &COMMON_PASSWORD,
            format!(
                "`{}`, `{}`, and `{}`, three of the 3000 most common passwords, when a password is \
                 changed, each refused where a random password of the same length and kinds of \
                 character was accepted",
                words[0], words[1], words[2]
            ),
            out,
        ),
        Round::OnlyStrongTook => out.not_assessed.push((
            "V6.2.4".to_owned(),
            "Whether a common password is refused when a password is changed: the app refused \
             three, and also a random password of the same length and kinds of character, so the \
             refusals cannot be told apart from another rule."
                .to_owned(),
        )),
        Round::NoneTook => out.not_assessed.push((
            ids_left(short_took),
            "Whether a short or a common password is refused when a password is changed: after the \
             first change the app took no other, not even to a strong random password, so its \
             refusals say nothing about the passwords."
                .to_owned(),
        )),
        Round::Lost => {
            // Which one took could not be told, so a credit from sign-up would hide that one did.
            out.verified
                .retain(|v| ![SHORT_PASSWORD.rule_id, COMMON_PASSWORD.rule_id].contains(&&*v.check_id));
            out.not_assessed.push((
                ids_left(short_took),
                "Whether a short or a common password is refused when a password is changed: after \
                 asking for several, one of them a random one that should be taken, the account \
                 signed in with none of them and no longer with the password it had."
                    .to_owned(),
            ));
        }
    }
    if !short_took && !matches!(round, Round::NoneTook | Round::Lost) {
        refused(&SHORT_PASSWORD, short_refused, out);
    }
}

/// The requirements nothing is known of here yet.
fn ids_left(short_took: bool) -> String {
    let ids = if short_took {
        "V6.2.4"
    } else {
        "V6.2.1, V6.2.4"
    };
    ids.to_owned()
}

/// A finding, beside what sign-up showed: one finding for the rule, and no credit beside it.
fn found(rule: &Rule, title: &str, label: &str, what: String, out: &mut Outcome) {
    out.verified.retain(|v| v.check_id != rule.rule_id);
    let ids = vec![
        format!("change-password-{label}"),
        format!("private-{label}"),
    ];
    match out.findings.iter_mut().find(|f| f.rule_id == rule.rule_id) {
        Some(at_sign_up) => {
            at_sign_up.description = format!("{} {what}", at_sign_up.description);
            at_sign_up.evidence.extend(ids);
        }
        None => out
            .findings
            .push(finding_on(ids, rule, title, Severity::Medium, what)),
    }
}

/// A credit in part, said beside what sign-up showed. None where sign-up took one: the finding is what counts.
pub(super) fn refused(rule: &Rule, what: String, out: &mut Outcome) {
    if out.findings.iter().any(|f| f.rule_id == rule.rule_id) {
        return;
    }
    match out.verified.iter_mut().find(|v| v.check_id == rule.rule_id) {
        Some(at_sign_up) => at_sign_up.scope = format!("{}; and {what}", at_sign_up.scope),
        // Never whole: a password can be set in other places, a reset among them.
        None => out
            .verified
            .push(crate::Verified::new(rule.rule_id, rule.requirement_ids, what).in_part()),
    }
}
