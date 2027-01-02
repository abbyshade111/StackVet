//! Each page about one record, asked for as the person whose record it is and as a second person, with nothing taken out of
//! the app (backlog 1075; ADR-196, step one). For `sv weaken`, which puts what comes of it as a question: some records
//! are meant to be shared, and `sv` cannot know which. It credits nothing and is no finding.
//!
//! # What an answer rests on
//!
//! - **Both are shown to be signed in.** Each opens a private page that a stranger cannot. The second opens it again at the
//!   end, since a session that ended halfway is turned away from everything after it.
//! - **The owner is shown the record before the second person asks, and after.** An address may delete what it names on a
//!   plain `GET`: gone is not turned away.
//! - **Shown means unlike the page of a made-up record** (`weaken::made_up`), and what both were shown must be part of that.
//! - **The same means the same all through,** but for each person's own name, and for what is new at every request.
//! - **A page that opened is never said to have turned anybody away,** whatever is written on it.

use super::*;
use crate::weaken::{Page, made_up};
use sv_manifest::UsersSection;

/// A page about a record, and the same page at one that is not there, as sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtRecord {
    pub address: String,
    pub made_up: String,
}

/// What came of asking for one page as both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The second person was shown the page its owner is shown, and a stranger was not.
    Same,
    /// It opened for the second person, and was not the page its owner is shown.
    Otherwise,
    /// The second person was turned away, and the owner was not.
    TurnedAway,
    /// It opened for somebody not signed in.
    Anybody,
    /// The first person was not shown a record there, before or after.
    NotToTheOwner,
    /// The second person, or the stranger, got no answer to go by: a crash, a rate limiter, or silence.
    NoAnswer,
}

/// What stackvet.toml lacks for this, in words; `None` when it has all of it.
pub fn missing(users: Option<&UsersSection>) -> Option<&'static str> {
    let Some(users) = users else {
        return Some("stackvet.toml names no test users (`[stack.run.users]`)");
    };
    if users.login.is_none() && users.identity_header.is_none() {
        return Some("`[stack.run.users]` in stackvet.toml does not say how to sign in (`login`)");
    }
    if users.seed.is_none() && users.signup.is_none() && users.identity_header.is_none() {
        return Some(
            "`[stack.run.users]` in stackvet.toml has neither `seed` nor `signup`, so nothing makes the test users",
        );
    }
    users.private.is_empty().then_some(
        "`[stack.run.users]` in stackvet.toml names no page that only a signed-in person can open (`private`), which is \
         how sv sees that a sign-in worked",
    )
}

/// Asks for `pages` as both test users, or says why that could not be done. One answer for each page, in order.
pub fn ask(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    pages: &[AtRecord],
) -> Result<Vec<Shown>, String> {
    if let Some(why) = missing(Some(users)) {
        return Err(why.to_owned());
    }
    if accounts.a.user == accounts.b.user {
        return Err("the two test users have one name".to_owned());
    }
    let Some(private) = users.private.first() else {
        return Ok(Vec::new());
    };
    let _short = ShortNames::set(users.signup.as_ref().is_some_and(wants_short_names));
    let _seed = SeedValues::set(&accounts.seed_values);
    let mut http = Patient::new(http);
    let http: &mut dyn Http = &mut http;
    let nobody = Session::default();
    if Page::of(
        http.send(&get("second-private-stranger", private, &nobody))
            .as_ref(),
    ) == Page::Opened
    {
        return Err(format!(
            "{private}, the first page under `private`, opens for somebody not signed in too, so it cannot show that \
             anybody is signed in"
        ));
    }
    if users.seed.is_none()
        && let Some(signup) = &users.signup
    {
        for (who, account) in [("a", &accounts.a), ("b", &accounts.b)] {
            sign_up(http, users, signup, who, account);
        }
    }
    let mut signed_in = |who: &str, account: &Account, name: &str| {
        sign_in(http, users, who, account, &mut Vec::new())
            .map(|signed_in| signed_in.session)
            .filter(|session| opens(http, private, session))
            .ok_or_else(|| {
                format!(
                    "the {name} test user could not be signed in: {private} did not open for them afterward, or has a box \
                     for a password on it. An account that is asked for a second step, such as a code, is not signed in \
                     by a password alone. `sv run` says more about why"
                )
            })
    };
    let a = signed_in("a", &accounts.a, "first")?;
    let b = signed_in("b", &accounts.b, "second")?;

    // An address that says it takes something away is asked for last, so that the others still have their record.
    let mut order: Vec<usize> = (0..pages.len()).collect();
    order.sort_by_key(|n| takes_away(&pages[*n].address));
    let names = names(accounts);
    let mut out = vec![Shown::NoAnswer; pages.len()];
    for n in order {
        out[n] = one(http, n, &pages[n], [&a, &b, &nobody], &names);
    }
    if !opens(http, private, &b) {
        return Err(format!(
            "the second test user was no longer signed in at the end: {private} had stopped opening for them"
        ));
    }
    Ok(out)
}

fn opens(http: &mut dyn Http, private: &str, session: &Session) -> bool {
    Page::of(http.send(&get("second-private", private, session)).as_ref()) == Page::Opened
}

/// Whether an address has a word in it for taking something away.
fn takes_away(address: &str) -> bool {
    let address = address.to_lowercase();
    address.split(|c: char| !c.is_alphanumeric()).any(|word| {
        matches!(
            word,
            "delete" | "destroy" | "remove" | "revoke" | "archive" | "leave" | "cancel"
        )
    })
}

fn one(
    http: &mut dyn Http,
    n: usize,
    page: &AtRecord,
    [a, b, nobody]: [&Session; 3],
    names: &[String],
) -> Shown {
    let mut ask = |who: &str, path: &str, session: &Session| {
        // Kept whole: the record may be far down the page.
        let id = format!("{}second-{who}:{n}", crate::probes::WHOLE_ID);
        http.send(&get(&id, path, session))
    };
    let stranger = ask("stranger", &page.address, nobody);
    let before = ask("owner", &page.address, a);
    let second = ask("person", &page.address, b);
    let after = ask("owner-after", &page.address, a);
    let not_there = [1, 2].map(|time| ask(&format!("made-up-{time}"), &page.made_up, a));

    let shown_to_owner = |answer: &Option<ProbeResponse>| {
        Page::of(answer.as_ref()) == Page::Opened
            && !made_up::shows_no_record(
                answer.as_ref(),
                [not_there[0].as_ref(), not_there[1].as_ref()],
                (&page.address, &page.made_up),
            )
    };
    if Page::of(stranger.as_ref()) == Page::Opened {
        return Shown::Anybody;
    }
    if !shown_to_owner(&before) || !shown_to_owner(&after) {
        return Shown::NotToTheOwner;
    }
    let (Some(before), Some(after), Some(made_up)) = (&before, &after, &not_there[0]) else {
        return Shown::NotToTheOwner;
    };
    // Whether a stranger is turned away is half of the question: without an answer, it was not asked.
    if stranger.is_none_or(|s| s.status >= 500 || rate_limited(&s).is_some()) {
        return Shown::NoAnswer;
    }
    let Some(second) = second.filter(|s| rate_limited(s).is_none()) else {
        return Shown::NoAnswer;
    };
    match second.status {
        200..=299 if made_up::same_page([before, after], &second, made_up, names) => Shown::Same,
        200..=299 => Shown::Otherwise,
        300..=399 | 401 | 403 | 404 | 410 => Shown::TurnedAway,
        _ => Shown::NoAnswer,
    }
}

/// What either person may be called on a page: the name they sign in with, the part of it before `@`, and the short one.
/// The longest first, so that no name is cut by one inside it.
fn names(accounts: &Accounts) -> Vec<String> {
    let mut out: Vec<String> = [&accounts.a, &accounts.b]
        .into_iter()
        .flat_map(|account| {
            let user = &account.user;
            let before = user.split('@').next().unwrap_or(user);
            [user.clone(), before.to_owned(), short_name(user)]
        })
        .filter(|name| !name.is_empty())
        .collect();
    out.sort_by_key(|name| std::cmp::Reverse(name.len()));
    out
}

#[cfg(test)]
#[path = "second_person_tests.rs"]
mod tests;
