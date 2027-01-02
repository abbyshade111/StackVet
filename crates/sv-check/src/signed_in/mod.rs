//! What a signed-in user can do, asked of the running app.
//!
//! The probes in `probes.rs` sign in as nobody, so authorization, sessions and request forgery were
//! always *not assessed*. This asks as two ordinary users, A and B — and an admin, when the app's
//! `seed` command makes one — using what `[stack.run.users]` in stackvet.toml says about how to sign
//! up, sign in and out, and which pages and records belong to whom.
//!
//! # Every check establishes its own setup first
//!
//! A test whose setup can fail quietly is worse than no test: B being refused A's note proves nothing
//! if A could not read it either, and "logout ended the session" proves nothing if the session never
//! worked. So each check first shows the thing it relies on — A's session reaches a private page, A
//! can read what A created, the admin can open the admin page — and when it cannot, the check reports
//! *not assessed* with the reason, never a pass.
//!
//! # Judgment here, requests elsewhere
//!
//! Like `probes.rs`, this decides what to ask and how to read the answers; it talks to the app only
//! through [`Http`]. `sv-run` supplies one that speaks from inside the network fence, and the tests
//! supply a scripted app with each flaw switchable, which is how every rule here is shown to fire.
//!
//! # Where each check lives
//!
//! This file holds what every check shares: sessions and cookies, anti-forgery tokens, requests
//! filled from stackvet.toml's templates, signing in and up, and `run_with`, which asks each check
//! in turn. The one ordered list of them is in `suite.rs`, what is done around every one in
//! `guard.rs`, and what comes before the first in `start.rs`. The rules each check can raise are in
//! `rules.rs`. The checks themselves:
//!
//! - `signin.rs`: wrong-password limits (V6.3.1), `X-Forwarded-For`, default accounts, a password in
//!   an address, and signing out.
//! - `sessions.rs`: session cookies, ids, and timeouts, invented sessions, private pages and their
//!   caching, `Clear-Site-Data`, the fields a record gives back, and a private WebSocket's session
//!   and origin.
//! - `passwords.rs`: the password rules at sign-up (short, common, breached, context words, altered,
//!   long), the password field, changing a password, hints, and deleting an account.
//! - `reset.rs`: a forgotten-password reset, followed through the email it sends.
//! - `codes.rs`: signing in with an emailed code, and what the three email flows share for finding a
//!   code in an email.
//! - `limit.rs`: how the answers to wrong attempts past a stated limit are read, shared by the
//!   wrong-password (`signin.rs`) and wrong-code (`codes.rs`) checks.
//! - `activation.rs`: the activation code emailed at sign-up.
//! - `totp.rs`: two-factor codes from an authenticator app.
//! - `admin.rs`: the admin page and admin actions, a role given at sign-up, and records that belong
//!   to someone else.
//! - `forgery.rs`: cross-site request forgery, `Origin: null`, and forms another site can send
//!   without a preflight. The WebSocket origin check's tests are here too, beside the other origin
//!   tests; the check itself is in `sessions.rs`.
//! - `flows.rs`: steps of a multi-step flow taken out of order.
//! - `uploads.rs`: uploads and downloads.
//!
//! Each file's tests sit beside its checks. The tests here are the ones that exercise several areas
//! at once, and `fake_app.rs` is the scripted app they all drive.

use crate::finding::{Confidence, Finding, Severity};
use crate::probes::{ProbeRequest, ProbeResponse};
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use sv_manifest::{RequestTemplate, UploadSection, UsersSection};

mod account_changes;
mod activation;
mod admin;
mod archive_links;
mod archives;
mod burst;
mod business_limit;
mod codes;
mod control;
mod cross_site;
mod css_page;
mod email_role;
mod embed;
mod flows;
mod forgery;
mod guard;
mod image_metadata;
mod images;
mod injected;
mod input_limits;
mod limit;
mod oauth_client;
mod once;
mod owner_field;
mod passwords;
mod passwords_at_change;
mod pixel_flood;
mod proxy_header;
/// The rule of the finding that an app said to keep no session keeps one (`run_shows`).
pub const KEEPS_A_SESSION_RULE: &str = proxy_header::KEEPS_A_SESSION.rule_id;
pub mod recording;
mod redirects;
mod refused;
mod reset;
mod role_revoke;
mod rules;
mod saved_page;
mod scripts;
pub mod second_person;
mod sensitive;
mod sessions;
mod sessions_end;
mod signin;
mod sql;
mod start;
mod stored_markup;
mod suite;
mod tokens;
mod totp;
pub mod unset_keys;
mod uploads;
mod user_refusals;
use activation::*;
use admin::*;
use burst::*;
use business_limit::*;
use codes::*;
use email_role::*;
use flows::*;
use forgery::*;
use injected::*;
use input_limits::*;
use once::*;
use owner_field::*;
use passwords::*;
use passwords_at_change::password_rules_at_change;
use redirects::*;
use reset::*;
use rules::*;
pub(crate) use rules::{LOGOUT, Rule, finding, finding_on};
use saved_page::*;
use sessions::*;
use sessions_end::*;
use signin::*;
use sql::*;
use stored_markup::*;
use tokens::*;
use totp::*;
use uploads::*;
use user_refusals::*;

mod cookies;
mod each_upload;
pub(crate) use cookies::Session;
// The one reading of a `Set-Cookie` header, shared with the first look at the app (`crate::probes`).
pub(crate) use cookies::parse_set_cookie;
use cookies::*;

mod form_tokens;
use form_tokens::*;

mod requests;
use requests::*;
pub(crate) use requests::{
    SeedValues, ShortNames, create_owned, get, ok, seed_names, send_filled, short_name, status,
    wants_short_names,
};

mod answers;
pub(crate) use answers::rate_limited;
use answers::*;
pub use answers::{Answer, answer_of};

mod patient;
pub use patient::{MOST_WAITING, Patient, ask_anonymously, ask_anonymously_within};

/// Something that can put a request to the running app and bring back its answer.
pub trait Http {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse>;

    /// Sends these requests at once, each over its own connection, all started together rather
    /// than one after another, and gives back each answer in the order given. A request may be
    /// given more than once, to send copies of it. `None` when this way of reaching the app cannot
    /// send at the same instant: requests sent one after another cannot show a race, so a check
    /// that needs one is then not assessed.
    fn send_together(&mut self, _requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        None
    }

    /// Sends these requests one after another, each waiting for its answer before the next starts,
    /// as `send` would, but handed to the app's side in one go, and gives back each answer in the
    /// order given. The app sees what it would see from `send` called for each in turn; the run
    /// pays for one way into the fence rather than one each. `None` when this way of reaching the
    /// app cannot, and the caller sends them one by one.
    fn send_in_turn(&mut self, _requests: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        None
    }

    /// The emails the app has sent to this address during the run, oldest first, as text: `None`
    /// when the run has no mail sink to read them from. Waits a little for there to be at least
    /// `at_least` of them, since an app may send its mail after it has answered.
    fn mail(&mut self, _to: &str, _at_least: usize) -> Option<Vec<String>> {
        None
    }

    /// Now, in seconds since 1970, by the clock the app is also reading. A test's fake app keeps
    /// its own, so a check that has to wait for the next time step does not really wait.
    fn now(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }

    /// Waits this many seconds, by that same clock.
    fn wait(&mut self, seconds: u64) {
        std::thread::sleep(std::time::Duration::from_secs(seconds));
    }

    /// A line for the person watching a long wait, such as `--slow`'s, so a run that is waiting does not look stuck
    /// (backlog 0247). Nothing by default: a test's fake app has no one watching, and the real run prints it.
    fn say(&mut self, _line: &str) {}

    /// The prompt `sv` itself wrote for the question it is about to send as `id` (backlog 0623, ADR-082, Later). Only the
    /// AI suite calls this, with the string it composed, before any field the app's page fills in: never a request's
    /// body or headers. The recorder keeps it beside the answer; a wrapper passes it on; anything else lets it go.
    fn prompt(&mut self, _id: &str, _prompt: &str) {}

    /// Sends a request to the run's test OpenID Connect provider rather than to the app: `None`
    /// when the run has no provider. The path is the provider's own, query included.
    fn provider(&mut self, _request: &ProbeRequest) -> Option<ProbeResponse> {
        None
    }

    /// Has the run's headless browser do what `job` says, and gives back one answer per action:
    /// `None` when the run has no browser, or it did not finish. See `browser.rs`.
    fn browser(&mut self, _job: &crate::browser::Job) -> Option<Vec<serde_json::Value>> {
        None
    }

    /// Sends a request to the run's test model rather than to the app: `None` when the run has no
    /// test model. See `ai.rs`.
    fn model(&mut self, _request: &ProbeRequest) -> Option<ProbeResponse> {
        None
    }

    /// The test model's server as the app reaches it on the fenced network, such as
    /// `http://sv-1-model:9100`: `None` when the run has no test model that answered. A wrapper
    /// must pass this on, or the checks behind it read as having no test server.
    fn model_address(&mut self) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub password: String,
}

/// The accounts the run made: two ordinary users, and an admin when `seed` was asked for one.
#[derive(Debug, Clone)]
pub struct Accounts {
    pub a: Account,
    pub b: Account,
    pub admin: Option<Account>,
    /// Random hex, at least 32 characters, for the passwords the password checks sign up with.
    /// Made with the accounts so every run's are different and none can be guessed from the code.
    pub spare: String,
    /// A third account with two-factor sign-in, when stackvet.toml has a `totp` entry and a
    /// `seed` to enroll it. Never A or B: they have to keep signing in with a password alone.
    pub totp: Option<TotpAccount>,
    /// A secret for the admin's own two-factor sign-in, made with the accounts when there is an
    /// admin, a `totp` entry and a `seed`. `seed` is given it in base32 as `SV_ADMIN_TOTP_SECRET`
    /// and may enroll the admin with it; when the admin's sign-in then stops at the code step, the
    /// code is worked out from it. Held like the two-factor account's: never written anywhere but
    /// the app's container.
    pub admin_totp_secret: Option<Vec<u8>>,
    /// What `seed` printed as `NAME=value` lines, for the manifest's `{seed:NAME}` (backlog 0536, ADR-124): a value the
    /// app's own sign-up needs, such as an invite code, made inside the fence at run time. Held like the passwords:
    /// filled into the requests that cite it and taken out of everything the run writes down.
    pub seed_values: BTreeMap<String, String>,
}

/// An account `seed` enrolled in two-factor sign-in with a secret this run made.
#[derive(Debug, Clone)]
pub struct TotpAccount {
    pub account: Account,
    /// The raw secret. `seed` is given it in base32 as `SV_TOTP_SECRET`.
    pub secret: Vec<u8>,
}

/// What asking as a signed-in user showed.
#[derive(Debug, Default, Clone)]
pub struct Outcome {
    pub findings: Vec<Finding>,
    pub verified: Vec<crate::Verified>,
    /// What could not be asked, and why, in the words the report uses: requirement ids, reason.
    pub not_assessed: crate::skips::Skips,
    /// What happened, in order, for the run note: "signed in as A", "B was refused A's record".
    pub steps: Vec<String>,
    /// The strings the probes planted for the log check to look for afterwards. See `logs.rs`.
    pub log_markers: crate::logs::Markers,
    /// Every question this suite asked the app and what it answered, in order (ADR-082, part 1).
    pub exchanges: Vec<recording::Recorded>,
    /// The lines of the app's output the log checks read, each with what for (ADR-082).
    pub log_lines: Vec<crate::logs::KeptLine>,
    /// The last lines of the app's output when the log was read, at most `crate::logs::TAIL`.
    pub log_tail: Vec<String>,
    /// How long each named check took, and all the waiting for the app's limit on requests, in milliseconds, in the
    /// order run (backlog 0526): inside the suite, so counted in no total, and named so a slow check, or a limiter
    /// waited out, is told from a slow app.
    pub timings: Vec<(String, u64)>,
    /// The field names in the readable part of the first account's sign-in token, when it is a JWT (backlog 0497).
    /// Names only, never the values.
    pub token_fields: Option<crate::personal_fields::TokenFields>,
    /// The other sites the signed-in pages tried to reach in a real browser, which the fence stopped, by host name
    /// (backlog 0496). `None` when the browser did not list them; compared with `[capabilities] external-apis` by
    /// `crate::browser::undeclared_outside_services`.
    pub outside_hosts: Option<Vec<String>>,
    /// The sign-in codes and tokens the app's own authorization server issued to the test client (ADR-151), blanked
    /// from everything the run writes down once the suite is done (`script::keep_out`), as the seed's values are.
    pub issued: Vec<String>,
    /// The account made for the emailed-code checks could not sign in, as the first of them found (ADR-119). The later
    /// ones read it rather than signing in again.
    pub code_account_not_made: bool,
}

/// An origin the app has certainly never heard of, for the forgery check.
const STRANGER: &str = "https://sv-probe-stranger.invalid";

// ------------------------------------------------------------------------------------------------
// The suite

/// A user signed in, with what the sign-in showed.
pub(crate) struct SignedIn {
    pub(crate) session: Session,
    /// Cookies set by the sign-in response itself: the session cookies.
    set_at_login: Vec<Cookie>,
    /// Cookies the app had given before sign-in.
    before_login: Vec<(String, String)>,
    /// Where the sign-in answer left the browser, for a reason when the session turns out not to
    /// be signed in: "answered 200", or "sent the browser to /login/2fa".
    pub(crate) landed: String,
    /// The sign-in's answer in a sentence: its status, the fields sent (names only), and the words the page showed,
    /// for the reason when the session turns out not to be signed in (backlog 0527).
    pub(crate) answer: String,
    /// Whether the sign-in was answered by the app's rate limiter, after the wait [`Patient`] gives
    /// it: the limit on sign-in attempts refused `sv`, so nothing about the session says anything
    /// about the app's checks or stackvet.toml.
    pub(crate) limited: bool,
}

/// The session checks (V3.3.2, V3.3.4, V7.2.4) of a sign-in made some other way than the form, through another service
/// (backlog 0232, part B): `before_login` the cookies the app gave before it, `back` the answer that finished it, and
/// `evidence` the two requests a finding rests on.
pub(crate) fn provider_session_checks(
    http: &mut dyn Http,
    session: Session,
    before_login: Vec<(String, String)>,
    back: &ProbeResponse,
    works: bool,
    (private, evidence): (&str, [&str; 2]),
    out: &mut Outcome,
) {
    let a = SignedIn {
        session,
        set_at_login: set_cookies(back),
        before_login,
        landed: String::new(),
        answer: String::new(),
        limited: false,
    };
    // Which cookie carries the session, shown as the form's run shows it: the private page asked without the cookies
    // the sign-in set.
    let carried = sign_in_cookies_carry_session(http, &a, works.then_some(private));
    let found_before = out.findings.len();
    session_checks(&a, works, carried, evidence, out);
    // The same checks ran for the form's sign-in, under the same titles: these say which sign-in they are about,
    // so each has a review verdict of its own (backlog 0935, ADR-168). The form's keep their titles.
    for finding in &mut out.findings[found_before..] {
        finding.title =
            crate::finding::naming(&finding.title, "after a sign-in through the test provider");
    }
}

pub(crate) fn sign_in(
    http: &mut dyn Http,
    users: &UsersSection,
    who: &str,
    account: &Account,
    steps: &mut Vec<String>,
) -> Option<SignedIn> {
    // An app a proxy signs people in for has no form to fill in: the run is the proxy, and says who is asking as
    // the proxy would (ADR-171, point 6).
    if let Some(header) = users.identity_header.as_deref() {
        return Some(proxy_header::signed_in(header, who, account, steps));
    }
    let login = users.login.as_ref()?;
    let mut session = Session::default();
    // The sign-in page first, as a browser would: this is where a token and a pre-login session
    // cookie come from.
    let mut csrf = None;
    if let Some(page) = http.send(&get(&format!("login-page-{who}"), &login.path, &session)) {
        session.absorb(&page);
        csrf = csrf_token(&page, &session);
    }
    let before_login = session.cookies.clone();
    let values = Values {
        user: &account.user,
        password: &account.password,
        csrf,
        ..Default::default()
    };
    let (response, set_at_login) = send_template(
        http,
        &format!("login-{who}"),
        login,
        &values,
        &mut session,
        &[],
    );
    let response = response?;
    let token = if values.csrf.is_some() {
        ", with the page's anti-forgery token"
    } else {
        ""
    };
    // Only a yes or no is taken from the password (backlog 0527): a page that repeats it is not quoted.
    let repeats_password = refused::repeats_password(&response, account);
    let answer = refused::answer(login, &response, repeats_password);
    if response.status >= 400 {
        // Refused: why, in the page's words, is the one thing that lets the person fix it (backlog 0527).
        // A crash is not a refusal (ADR-021): 500 and up "failed".
        steps.push(format!(
            "signing in as {} {} ({}{token}): {}",
            who.to_uppercase(),
            if response.status >= 500 {
                "failed"
            } else {
                "was refused"
            },
            response.status,
            refused::sent_and_said(login, &response, repeats_password)
        ));
    } else {
        steps.push(format!(
            "signed in as {} ({}{token})",
            who.to_uppercase(),
            response.status,
        ));
    }
    if let Some(field) = &users.token_field {
        session.bearer = serde_json::from_str::<serde_json::Value>(&response.body)
            .ok()
            .and_then(|v| v.get(field).and_then(|t| t.as_str()).map(str::to_owned));
    }
    let landed = match response.header("location") {
        Some(to) if (300..400).contains(&response.status) => {
            // The path alone: what follows `?` may be a token of the app's own.
            let path = strip_origin(to);
            format!(
                "sent the browser to {}",
                path.split(['?', '#']).next().unwrap_or(path)
            )
        }
        _ => format!("answered {}", response.status),
    };
    Some(SignedIn {
        session,
        set_at_login,
        before_login,
        landed,
        answer,
        limited: rate_limited(&response).is_some(),
    })
}

/// A signed in again after the session timeouts were waited out (`sv run --slow`), shown to open
/// `confirm` as the first sign-in did, when there is one to open. `None`, with the checks that
/// needed A's session left not assessed and why, when the app did not answer or the new session
/// did not open the page: the run goes no further, as when the first sign-in fails.
fn sign_in_again(
    http: &mut dyn Http,
    users: &UsersSection,
    a: &Account,
    confirm: Option<&str>,
    out: &mut Outcome,
) -> Option<SignedIn> {
    let refused = |out: &mut Outcome, what: String| {
        out.not_assessed.skip(
            "V8.2.1, V8.2.2, V7.2.4, V7.4.1, V3.5.1, V3.3.2, V3.3.4, V14.3.2, V7.4.4",
            format!(
                "After waiting out the session timeouts, the first test user's earlier session had \
                 sat unused for the whole wait, so it was signed in again; {what}. The checks that \
                 needed a working session were not run, rather than run with one the app may have \
                 ended."
            ),
        );
    };
    let Some(fresh) = sign_in(http, users, "a-after-wait", a, &mut out.steps) else {
        refused(out, "the app did not answer that sign-in".to_owned());
        return None;
    };
    if let Some(path) = confirm {
        let response = http.send(&get("private-a-after-wait", path, &fresh.session));
        out.steps.push(format!(
            "signed in as A again after the wait and opened {path} ({})",
            status(&response)
        ));
        if !ok(&response) {
            refused(
                out,
                format!(
                    "the new session did not open {path} ({})",
                    status(&response)
                ),
            );
            return None;
        }
    }
    Some(fresh)
}

/// How many times one run signs in, at most, before the password-guessing check's wrong passwords
/// at the very end: the number the spec gives a builder, so an app's own limit on sign-in attempts
/// can be set to allow it in the copy `sv` runs. The busiest scripted run signs in 66 times
/// (`a_run_signs_in_no_more_often_than_the_spec_says`). One whose change of password takes no weak password signs in at most
/// 62 times, and one that takes a short one and then the last of the common ones, 70 (backlog 1055). It was 62 until then,
/// and 60 until the setup sweep (backlog 0559, ADR-119): a check that makes an account of its own signs in as it once to show it was made.
pub const SIGN_INS_IN_A_RUN: usize = 70;

/// The requirements whose checks need the first test user signed in.
const NEEDS_A_SESSION: &str =
    "V8.2.1, V8.2.2, V7.2.4, V7.4.1, V3.5.1, V3.3.2, V3.3.4, V14.3.2, V7.4.4, V2.2.1, V2.3.2";

/// What the report says when the app's limit on sign-in attempts refused `sv`'s own sign-ins
/// (`refused`, as request ids): the limit doing its job, not the app failing the checks it blocked,
/// and what to change so the next run gets through.
fn sign_in_limit_says(refused: &[String]) -> String {
    format!(
        "The app's limit on sign-in attempts refused `sv`'s own sign-in ({}) even after `sv` \
         waited as the app asked. That is the limit working, not the app failing these checks, and \
         not a mistake in stackvet.toml: the checks that needed that sign-in were not run, or \
         not credited. `sv` signs in up to {SIGN_INS_IN_A_RUN} times in one run, all from one \
         address, before the password-guessing check's wrong passwords at the end. Keep the copy \
         of the app `sv` runs stopping wrong passwords at the number `failed-sign-ins` declares, \
         as the real app does. If the app also has a limit that counts every sign-in, right \
         passwords too, let the copy `sv` runs allow that many of those (for example, through a \
         setting only the test copy is started with), keep the real limit everywhere else, and \
         run again.",
        refused.join(", ")
    )
}

/// What the sign-in limit's gap is listed under: the requirements whose credit was withheld, and the
/// first user's checks only when it was the first user's sign-in that was refused, since any other's
/// left those running on a session the limit let through (the review of 6 October, item 6). With no
/// requirement to name, it says so in words.
fn limit_gap_names(withheld: &[&str], refused: &[String]) -> String {
    let mut ids: Vec<&str> = withheld.to_vec();
    if refused.iter().any(|id| id == "login-a") {
        ids.extend(NEEDS_A_SESSION.split(", "));
    }
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        "The checks that needed that sign-in".to_owned()
    } else {
        ids.join(", ")
    }
}

/// Everything the signed-in probes can ask, given what stackvet.toml says.
///
/// `seeded` says whether `seed` already made the accounts; when it did not, they are made through the
/// app's own sign-up.
pub fn run(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    seeded: bool,
    policy: &sv_manifest::PolicySection,
) -> Outcome {
    run_with(http, users, accounts, seeded, policy, false)
}

/// `run`, and with `slow` also the checks that have to wait: the session timeouts the owner states,
/// waited out (`sv run --slow`).
///
/// Every request goes through [`Patient`], which waits out a rate limiter's answer once. When the
/// limiter was still answering after that, no refusal in the run can be told from the limiter's, so
/// nothing the run would have credited is: each credit becomes not assessed, naming the requests the
/// limiter kept answering. Findings stay, since hiding a real one is the worse fault, and the run
/// says which of them could rest on the limiter's refusal rather than the app's.
pub fn run_with(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    seeded: bool,
    policy: &sv_manifest::PolicySection,
    slow: bool,
) -> Outcome {
    run_within(
        http,
        users,
        accounts,
        seeded,
        // With no run's plan, no level 3 probe runs (ADR-161): the level is not known.
        Terms {
            policy,
            slow,
            level: 2,
            public_keys: &[],
        },
        &std::cell::Cell::new(0),
        None,
    )
}

/// What the run holds the app to, and what it knows of it besides stackvet.toml.
#[derive(Clone, Copy)]
pub struct Terms<'a> {
    pub policy: &'a sv_manifest::PolicySection,
    /// Wait out what the owner states takes time (`sv run --slow`).
    pub slow: bool,
    /// The ASVS level stackvet.toml holds the app to.
    pub level: u8,
    /// The public keys written in the app's own files (`public_key_files`, ADR-178).
    pub public_keys: &'a [String],
}

/// `run_with`, with the waiting for a limiter counted against `spent`, the run's one budget.
pub fn run_within(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    seeded: bool,
    terms: Terms<'_>,
    spent: &std::cell::Cell<u64>,
    oauth_client: Option<&sv_manifest::OauthClientSection>,
) -> Outcome {
    // A user name apart from the address (backlog 0599): short names for the whole run, on this thread.
    let _short = ShortNames::set(users.signup.as_ref().is_some_and(wants_short_names));
    // The seed's values (backlog 0536): cited as `{seed:NAME}`, filled on this thread only.
    let _seed = SeedValues::set(&accounts.seed_values);
    let mut patient = Patient::within(http, spent);
    patient.login_path = users
        .login
        .as_ref()
        .map(|login| login.path.split('?').next().unwrap_or_default().to_owned());
    let mut out = run_checks(&mut patient, users, accounts, seeded, terms, oauth_client);
    patient.settle(&mut out);
    out
}

/// What a limiter that kept answering after the wait means for `out` (ADR-021): said once; the
/// sign-ins it refused named; every credit not assessed, since a refusal may have been the
/// limiter's; the findings kept, with a note.
/// The waits for the app's limit on requests, said once in the steps and kept as one timing (backlog 0526): in the
/// three-tool trial of 14 October 2026 a suite took 129 s, its requests 7 s, and nothing said where the rest went.
fn settle_waits(waits: &[(String, u64)], out: &mut Outcome) {
    if waits.is_empty() {
        return;
    }
    let seconds: u64 = waits.iter().map(|(_, s)| s).sum();
    out.steps.push(format!(
        "waited {seconds} s in all for the app's limit on requests, {} time{}, as its answers asked, before asking \
         again: {}",
        waits.len(),
        if waits.len() == 1 { "" } else { "s" },
        waits
            .iter()
            .map(|(id, s)| format!("{id} ({s} s)"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.timings.push((
        "waiting for the app's limit on requests".to_owned(),
        seconds.saturating_mul(1000),
    ));
}

fn settle_limited(patient: &mut Patient<'_>, out: &mut Outcome) {
    if patient.still_limited.is_empty() {
        return;
    }
    let limited = patient.still_limited.join(", ");
    out.steps.push(format!(
        "the app's rate limiter was still answering after waiting as it asked: {limited}"
    ));
    // The sign-ins the limit refused, said once and plainly, under every requirement whose check
    // they kept from running or from being credited.
    let refused_sign_ins = std::mem::take(&mut patient.limited_sign_ins);
    if !refused_sign_ins.is_empty() {
        let withheld: Vec<&str> = out
            .verified
            .iter()
            .flat_map(|v| v.requirement_ids.iter().map(String::as_str))
            .collect();
        out.not_assessed.skip(
            limit_gap_names(&withheld, &refused_sign_ins),
            sign_in_limit_says(&refused_sign_ins),
        );
    }
    for credit in std::mem::take(&mut out.verified) {
        out.not_assessed.skip(
            crate::skips::Skips::about(&credit.requirement_ids, &credit.check_id),
            format!(
                "`{}` would have been credited ({}), but the app's rate limiter was still refusing \
                 requests after `sv` waited as it asked ({limited}), so a refusal here may be the \
                 limiter's rather than the app's own check. Run again with the limiter relaxed for \
                 the test run, or with a longer wait between requests.",
                credit.check_id, credit.scope
            ),
        );
    }
    if !out.findings.is_empty() {
        let mut ids: Vec<&str> = out
            .findings
            .iter()
            .flat_map(|f| f.requirement_ids.iter().map(String::as_str))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        out.not_assessed.skip(
            ids.join(", "),
            format!(
                "The app's rate limiter was still refusing requests after `sv` waited as it asked \
                 ({limited}). The findings above are kept, but one that rests on the app refusing \
                 something may be the limiter's refusal: read each against its evidence."
            ),
        );
    }
}

/// The passes the signed-in checks credit because the app refused something, and the requests
/// whose refusal earns each: an id, or the start of one when it ends in `-`. A server error (5xx),
/// or no answer at all, is read as "not 2xx" and so as refused wherever a refusal is read, which
/// credited a page that crashes for a stranger as refused to somebody not signed in. A crash is
/// not an answer to the question, so a pass here is withheld when any of its requests crashed.
///
/// `a_crash_never_turns_a_finding_into_a_pass` holds it: it runs the scripted app with its flaws
/// switched on, crashes each request a run sends, one at a time, and fails when a rule held back
/// without the crash is credited with it. It found requests this list first missed, of
/// five kinds. It can only try a rule some scenario holds back (finds at fault, or, for a rule
/// that is only ever credited, leaves open), and fails when
/// a rule listed here is not; a new check that credits a refusal needs its flaw added to a
/// scenario there.
const RESTS_ON_A_REFUSAL: &[(&str, &[&str])] = &[
    (PRIVATE_PAGE.rule_id, &["private-anonymous"]),
    // Ending sessions (backlog 0492): the wrong password refused, and the ended session refused after.
    (
        SESSIONS_END_WITHOUT_PASSWORD.rule_id,
        &["end-sessions-wrong", "private-end-2-after"],
    ),
    (
        ADMIN_END_SESSIONS_IGNORED.rule_id,
        &["private-end-target-after"],
    ),
    (ADMIN_PAGE.rule_id, &["login-a", "admin-a-", "admin-admin-"]),
    (ROLE_FIELD.rule_id, &["role-admin-"]),
    (
        EMAIL_ROLE_FIELD.rule_id,
        &["email-role-admin-", "email-role-change"],
    ),
    (
        OTHER_USERS_DATA.rule_id,
        &[
            "login-b",
            "owned-b",
            "owned-anonymous",
            // ADR-053: the lists the second user opens, the change and delete they send, and the
            // first user's read-back after each. A crashed change or delete is not one refused.
            "owned-b-list-",
            "owned-b-update",
            "owned-b-delete",
            "owned-a-after-",
            // Backlog 0560: the first user's read just before the delete; a crashed one leaves a delete not
            // judged rather than refused.
            "owned-a-before-delete",
            // ADR-053, Later: the first user's own request at a second record, which shows the
            // request reaches a route; a crashed control is not a control that worked.
            "owned-control-",
        ],
    ),
    // The `owned` create, and each `creates` entry forged after it (backlog 0232, part 3).
    (FORGERY.rule_id, &["forged-create", "forged-create-"]),
    // Each flow's fresh sign-ins as B, the first flow's `login-flow-b<i>` and each later one's
    // `login-flow-<k>-b<i>` (ADR-118).
    (STEP_SKIPPED.rule_id, &["login-flow-"]),
    (
        EMAIL_CODE_UNBOUND.rule_id,
        &["email-code-use-crossed", "email-code-private-crossed"],
    ),
    (
        EMAIL_CODE_REUSABLE.rule_id,
        &["email-code-use-again", "email-code-private-again"],
    ),
    (
        EMAIL_CODE_LONG_LIVED.rule_id,
        &["email-code-use-late", "email-code-private-late"],
    ),
    (
        EMAIL_CODE_GUESSING.rule_id,
        &[
            "email-code-use-guess-",
            "email-code-use-after-guesses",
            "email-code-private-after-guesses",
        ],
    ),
    (NO_BRUTE_FORCE_LIMIT.rule_id, &["guess-"]),
    (
        BREACHED_PASSWORD.rule_id,
        &["signup-breached", "login-breached", "private-breached"],
    ),
    (
        SHORT_PASSWORD.rule_id,
        &[
            "signup-short",
            "login-short",
            "private-short",
            // Where a password is changed (backlog 1055). The change known to work is on the way there: when it crashed, a
            // refusal at sign-up would otherwise stand for the change that was never tried.
            "signup-change",
            "login-change",
            "private-change",
            "login-right-current",
            "change-password-right-current",
            "login-changed",
            "private-changed",
            "change-password-to-short",
        ],
    ),
    (
        COMMON_PASSWORD.rule_id,
        &[
            "signup-common",
            "login-common",
            "private-common",
            // ADR-055: the two more common words.
            "signup-common-b",
            "login-common-b",
            "private-common-b",
            "signup-common-c",
            "login-common-c",
            "private-common-c",
            // Where a password is changed (backlog 1055). The change known to work is on the way there: when it crashed, a
            // refusal at sign-up would otherwise stand for the change that was never tried.
            "signup-change",
            "login-change",
            "private-change",
            "login-right-current",
            "change-password-right-current",
            "login-changed",
            "private-changed",
            "change-password-to-common",
            "change-password-to-common-b",
            "change-password-to-common-c",
        ],
    ),
    (
        CONTEXT_WORD_PASSWORD.rule_id,
        &["signup-context", "login-context", "private-context"],
    ),
    (
        ALTERED_PASSWORD.rule_id,
        &["login-case", "private-case", "login-cut", "private-cut"],
    ),
    (CHANGE_PASSWORD.rule_id, &["login-old", "private-old"]),
    (
        CHANGE_WITHOUT_CURRENT.rule_id,
        &[
            "change-password-wrong-current",
            "login-wrong-current",
            "login-changed",
            "private-changed",
        ],
    ),
    (CHANGE_ENDS_SESSIONS.rule_id, &["bystander-after"]),
    (DONE_TWICE.rule_id, &["once-"]),
    (CREATE_UNLIMITED.rule_id, &["burst-"]),
    (
        EMAIL_CHANGE_WITHOUT_PASSWORD.rule_id,
        &[
            "change-email-wrong-password",
            "login-email-wrong-password",
            "login-email-moved-wrong",
            "private-email-moved-wrong",
        ],
    ),
    (
        PHONE_CHANGE_WITHOUT_PASSWORD.rule_id,
        &["change-phone-wrong-password", "shows-phone-wrong-password"],
    ),
    (
        TWO_FACTOR_CHANGE_WITHOUT_PASSWORD.rule_id,
        &[
            "change-two-factor-wrong-password",
            "shows-two-factor-wrong-password",
        ],
    ),
    (
        RECOVERY_CHANGE_WITHOUT_PASSWORD.rule_id,
        &[
            "change-recovery-wrong-password",
            "shows-recovery-wrong-password",
        ],
    ),
    (
        SESSIONS_SURVIVE_DELETION.rule_id,
        &["delete-after", "login-deleted", "private-deleted"],
    ),
    (NO_IDLE_TIMEOUT.rule_id, &["timeout-idle-after"]),
    (
        NO_SESSION_LIFETIME.rule_id,
        &["timeout-busy-after-lifetime"],
    ),
    (SESSION_TOKEN_UNVERIFIED.rule_id, &["invented-session"]),
    (APP_TOKEN_UNSIGNED.rule_id, &["token-altered"]),
    (APP_TOKEN_ALG_NONE.rule_id, &["token-alg-none"]),
    (APP_TOKEN_EXPIRED.rule_id, &["token-expired"]),
    // Each private WebSocket path's handshakes, the first path's ids and each later one's with `-<k>`
    // after them (ADR-118). The signed-in handshake is each path's control: with several paths, one
    // whose control crashed would otherwise go unjudged while another path's refusal credits it.
    (
        WS_WITHOUT_SESSION.rule_id,
        &[
            "websocket-signed-in",
            "websocket-signed-in-",
            "websocket-no-session",
            "websocket-no-session-",
            "websocket-invented-session",
            "websocket-invented-session-",
        ],
    ),
    (
        WS_FOREIGN_ORIGIN.rule_id,
        &[
            "websocket-signed-in",
            "websocket-signed-in-",
            "websocket-foreign-origin",
            "websocket-foreign-origin-",
        ],
    ),
    (LOGOUT.rule_id, &["after-logout"]),
    (
        TOTP_OLD_CODE.rule_id,
        &["login-1", "totp-1", "totp-confirm-1"],
    ),
    (
        TOTP_REUSED.rule_id,
        &["login-3-", "totp-3-", "totp-confirm-3-"],
    ),
    (OVERSIZED_FILE.rule_id, &["upload-oversized"]),
    (CONTENT_MISMATCH.rule_id, &["upload-mismatched"]),
    (UPLOAD_SVG_SCRIPT.rule_id, &["upload-svg"]),
    (UPLOAD_PATH_TRAVERSAL.rule_id, &["upload-traversal"]),
    (UPLOAD_NOT_SCANNED.rule_id, &["upload-eicar"]),
    (ARCHIVE_UNCHECKED.rule_id, &["upload-archive-"]),
    (ARCHIVE_LINK.rule_id, &["upload-link-"]),
    (IMAGE_PIXEL_FLOOD.rule_id, &["upload-pixels"]),
    // Credits that rest on a refusal or an answer, named by the requests the check read (ADR-082,
    // backlog 229 part 1). A credit that reads its answers from a helper names every request it made.
    (ADMIN_ACTION.rule_id, &["admin-action-"]),
    (SIMPLE_REQUEST.rule_id, &["simple-request-"]),
    (
        COMPOSITION_RULES.rule_id,
        &["signup-lower", "login-lower", "private-lower"],
    ),
    (
        LONG_PASSWORD.rule_id,
        &["signup-long", "login-long", "private-long"],
    ),
    (UNMASKED_PASSWORD.rule_id, &["password-field-"]),
    (CHANGE_NOTIFIED.rule_id, &["change-password-right-current"]),
    (MAIL_HEADER_INJECTED.rule_id, &["reset-header-"]),
    (PRIVATE_PAGE_CACHING.rule_id, &["private-page-headers-"]),
    (PRIVATE_PAGE_HEADERS.rule_id, &["private-page-headers-"]),
    (SIGN_OUT_LINK.rule_id, &["private-page-headers-"]),
    (
        STATIC_SESSION.rule_id,
        &[
            "login-a",
            "login-a-again",
            "login-page-a-again",
            "static-again",
        ],
    ),
    (SESSION_COOKIE.rule_id, &["login-a"]),
    (SESSION_RENEWAL.rule_id, &["login-page-a", "login-a"]),
    (DOWNLOAD_NAME_INJECTED.rule_id, &["download-hostile"]),
    (UPLOAD_EXECUTED.rule_id, &["upload-code", "upload-code-"]),
    (
        UPLOAD_RENDERED.rule_id,
        &["upload-page-file", "upload-page-file-"],
    ),
];

/// The findings the signed-in checks raise because the app refused something, or answered two
/// requests differently, and the requests whose answer raises each. A crash on one of them reads
/// as the app refusing: a page that fails after signing out by a plain link reads as the session
/// ended, a sign-up with a lowercase or a long password that fails reads as the password refused,
/// a reset for nobody that fails reads as answered differently from one for a real account, and a
/// guess that fails may never have been counted by the app's limit. So a finding here is moved to
/// not assessed when any of its requests crashed.
///
/// `a_crash_on_a_correct_app_raises_no_finding` holds it: it crashes each request of a correct
/// app, one at a time, and fails on any finding that appears, listed here or not.
const RAISED_ON_A_REFUSAL: &[(&str, &[&str])] = &[
    (SIGN_OUT_ON_GET.rule_id, &["private-after-get-logout"]),
    // The other session refused after a request without the right password (backlog 0492).
    (
        SESSIONS_END_WITHOUT_PASSWORD.rule_id,
        &["private-end-2-after-wrong", "private-end-2-after"],
    ),
    (
        COMPOSITION_RULES.rule_id,
        &["signup-lower", "login-lower", "private-lower"],
    ),
    (
        LONG_PASSWORD.rule_id,
        &["signup-long", "login-long", "private-long"],
    ),
    (RESET_REVEALS_ACCOUNT.rule_id, &["reset-request-"]),
    (SIGNIN_REVEALS_ACCOUNT.rule_id, &["reveal-"]),
    (SIGNUP_REVEALS_ACCOUNT.rule_id, &["signup-reveal-"]),
    (NO_BRUTE_FORCE_LIMIT.rule_id, &["guess-"]),
];

/// Names on each signed-in credit the recorded answers its entry in `RESTS_ON_A_REFUSAL` lists, so a
/// credit names only answers that were actually sent (ADR-082, backlog 0229, part 1).
pub(crate) fn name_credits(verified: &mut [crate::Verified], exchanges: &[recording::Recorded]) {
    for credit in verified.iter_mut() {
        let Some((_, requests)) = RESTS_ON_A_REFUSAL
            .iter()
            .find(|(rule, _)| *rule == credit.check_id)
        else {
            continue;
        };
        credit.evidence = exchanges
            .iter()
            .map(|exchange| exchange.id.clone())
            .filter(|id| one_of(id, requests))
            .collect();
    }
}

/// Whether `id` is one of `requests`: equal to one, or the page fetched for its form's token
/// first (`signup-short-page`), or starting with one that ends in `-`. A request sent to an upload route after the
/// first is read without the end that route added (`upload-oversized-route-2`, backlog 0939).
fn one_of(id: &str, requests: &[&str]) -> bool {
    let id = each_upload::without_route(id);
    let id = id.strip_suffix("-page").unwrap_or(id);
    requests
        .iter()
        .any(|r| id == *r || (r.ends_with('-') && id.starts_with(r)))
}

/// Moves each pass that rests on a refusal, and each finding raised from one, to not assessed when
/// one of its requests crashed.
fn withhold_what_rests_on_a_crash(crashed: &[(String, String)], out: &mut Outcome) {
    if crashed.is_empty() {
        return;
    }
    let mut kept = Vec::new();
    for credit in std::mem::take(&mut out.verified) {
        let rests_on = RESTS_ON_A_REFUSAL
            .iter()
            .find(|(rule, _)| *rule == credit.check_id)
            .map_or(&[][..], |(_, requests)| *requests);
        let answers: Vec<String> = crashed
            .iter()
            .filter(|(id, _)| one_of(id, rests_on))
            .map(|(id, status)| format!("{id} ({status})"))
            .collect();
        if answers.is_empty() {
            kept.push(credit);
            continue;
        }
        out.not_assessed.skip(
            crate::skips::Skips::about(&credit.requirement_ids, &credit.check_id),
            format!(
                "`{}` would have been credited ({}) because the app did not let something \
                 through, but the app crashed or did not answer rather than refusing: {}. A crash \
                 is not an answer to whether it would have let it through, so this is not \
                 credited. Fix the error, and run it again.",
                credit.check_id,
                credit.scope,
                answers.join(", ")
            ),
        );
    }
    out.verified = kept;

    let mut kept = Vec::new();
    for finding in std::mem::take(&mut out.findings) {
        let rests_on = RAISED_ON_A_REFUSAL
            .iter()
            .find(|(rule, _)| *rule == finding.rule_id)
            .map_or(&[][..], |(_, requests)| *requests);
        let answers: Vec<String> = crashed
            .iter()
            .filter(|(id, _)| one_of(id, rests_on))
            .map(|(id, status)| format!("{id} ({status})"))
            .collect();
        if answers.is_empty() {
            kept.push(finding);
            continue;
        }
        out.not_assessed.skip(
            crate::skips::Skips::about(&finding.requirement_ids, &finding.rule_id),
            format!(
                "`{}` (\"{}\") would have been reported because the app seemed to refuse \
                 something, but the app crashed or did not answer rather than refusing: {}. A \
                 crash is not an answer, so this is neither reported nor credited. Fix the error, \
                 and run it again.",
                finding.rule_id,
                finding.title,
                answers.join(", ")
            ),
        );
    }
    out.findings = kept;
}

/// Asks every check of `suite::CHECKS` in turn, once `start::begin` has shown there is somebody signed in to ask as.
fn run_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    accounts: &Accounts,
    seeded: bool,
    terms: Terms<'_>,
    oauth_client: Option<&sv_manifest::OauthClientSection>,
) -> Outcome {
    let http = &mut guard::Counted {
        inner: http,
        asked: 0,
    };
    let mut out = Outcome::default();
    let Some(mut run) = start::begin(http, users, accounts, seeded, terms, oauth_client, &mut out)
    else {
        return out;
    };
    for check in suite::CHECKS {
        check.ask(http, &mut run, &mut out);
        // A's session sat unused through a check that waited, so A signs in afresh, and is shown working again.
        if std::mem::take(&mut run.sat_unused) {
            let confirm = run.confirm().map(str::to_owned);
            match sign_in_again(http, &run.users, &accounts.a, confirm.as_deref(), &mut out) {
                Some(fresh) => run.a = fresh,
                None => return out,
            }
        }
    }
    // What a run by a proxy's header left out, said once and by name.
    if let Some(ids) = &run.left_out {
        let (step, line) = proxy_header::left_out(ids, &run.users.unused_with_a_header());
        out.steps.extend(step);
        out.not_assessed.extend(line);
    }
    out
}

/// What a sign-up answered, in a sentence for a reason given later (backlog 0599): its status, the fields sent (names
/// only), and the words its page showed, unless the page repeats the password.
fn signed_up(
    signup: &RequestTemplate,
    response: Option<&ProbeResponse>,
    account: &Account,
) -> String {
    match response {
        None => "the sign-up of the first test user got no answer".to_owned(),
        Some(r) => format!(
            "the sign-up of the first test user answered {}; {}",
            r.status,
            refused::sent_and_said(signup, r, refused::repeats_password(r, account))
        ),
    }
}

/// Signs an account up through the app's own form.
/// Makes an account through `signup`, and — when the app activates accounts with an emailed code
/// (`activation`) — activates it, so every account a check signs up can sign in as that check
/// expects. Quietly: a check that needs to watch activation happen calls `sign_up_only`.
pub(crate) fn sign_up(
    http: &mut dyn Http,
    users: &UsersSection,
    signup: &RequestTemplate,
    who: &str,
    account: &Account,
) -> Option<ProbeResponse> {
    let Some(activation) = &users.activation else {
        return sign_up_only(http, signup, who, account);
    };
    let before = http.mail(&account.user, 0).map_or(0, |m| m.len());
    let answer = sign_up_only(http, signup, who, account);
    let code = code_patterns(
        activation.code_pattern.as_deref(),
        "activate|activation|verify|confirm|welcome",
    )
    .ok()
    .and_then(|patterns| {
        let mail = http.mail(&account.user, before + 1)?;
        mail.get(before..)?
            .last()
            .and_then(|m| reset_code(m, &patterns))
    });
    if let Some(code) = code {
        let values = Values {
            user: &account.user,
            code: &code,
            ..Default::default()
        };
        let mut session = Session::default();
        send_template(
            http,
            &format!("activate-{who}"),
            &activation.use_code,
            &values,
            &mut session,
            &[],
        );
    }
    answer
}

#[cfg(test)]
mod account_changes_left_out_tests;
#[cfg(test)]
mod account_changes_tests;
#[cfg(test)]
mod admin_actions_two_tests;
#[cfg(test)]
mod asked_tests;
#[cfg(test)]
mod attribute_tests;
#[cfg(test)]
mod blank_page_tests;
#[cfg(test)]
mod check_guard_tests;
#[cfg(test)]
mod crash_on_signup_tests;
#[cfg(test)]
mod email_role_tests;
#[cfg(test)]
mod evidence_points_tests;
#[cfg(test)]
mod failing_requirements_tests;
#[cfg(test)]
mod fake_app;
#[cfg(test)]
mod form_token_tests;
#[cfg(test)]
mod in_part_tests;
#[cfg(test)]
mod in_turn_tests;
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod log_bypass_tests;
#[cfg(test)]
mod log_codes_tests;
#[cfg(test)]
mod log_sign_ins_tests;
#[cfg(test)]
mod no_signup_right_password_tests;
#[cfg(test)]
mod non_ascii_tests;
#[cfg(test)]
mod oauth_client_auth_tests;
#[cfg(test)]
mod oauth_client_fake;
#[cfg(test)]
mod oauth_client_par_tests;
#[cfg(test)]
mod oauth_client_pkce_tests;
#[cfg(test)]
mod oauth_client_register_tests;
#[cfg(test)]
mod oauth_client_tests;
#[cfg(test)]
mod owner_field_tests;
#[cfg(test)]
mod page_cookie_tests;
#[cfg(test)]
mod private_pages_opened_tests;
#[cfg(test)]
mod proxy_header_asked_tests;
#[cfg(test)]
mod proxy_header_run_shows_tests;
#[cfg(test)]
mod proxy_header_tests;
#[cfg(test)]
mod resignup_tests;
#[cfg(test)]
mod saved_page_headers_tests;
#[cfg(test)]
mod saved_page_tests;
#[cfg(test)]
mod seed_values_tests;
#[cfg(test)]
mod sessions_end_tests;
#[cfg(test)]
mod short_names_tests;
#[cfg(test)]
mod sign_in_limit_advice_tests;
#[cfg(test)]
mod storage_check_tests;
#[cfg(test)]
mod stored_markup_tests;

#[cfg(test)]
mod business_limit_tests;
#[cfg(test)]
mod input_limits_tests;
#[cfg(test)]
mod timings_tests;
#[cfg(test)]
mod unset_keys_tests;

#[cfg(test)]
mod tests;

/// A rate limiter's answer is not the app's answer to the question (V8.2.1 and wherever a refusal
/// is read). Found on 28 September 2026: the private-page check read anything but 2xx as "refused",
/// so a limiter's 429 was credited as the app refusing a stranger, and the sign-out check read one
/// as a GET having ended a session.
#[cfg(test)]
mod rate_limit_tests;

#[cfg(test)]
mod crash_tests;

/// A single-page app's page shell is not its private page (gap analysis 2.2). Such an app sends
/// everybody the same page for every address and draws it in the browser from what it fetches
/// next, so `/account` answering 200 to a stranger was reported as a private page served to anyone,
/// and every check that needs the signed-in control then read "not assessed".
#[cfg(test)]
mod page_shell_tests;
#[cfg(test)]
mod passwords_at_change_tests;

#[cfg(test)]
mod setup_sweep_tests;
#[cfg(test)]
mod signin_form_on_200_tests;
#[cfg(test)]
mod user_refusals_tests;
#[cfg(test)]
mod withheld_naming_none_tests;
