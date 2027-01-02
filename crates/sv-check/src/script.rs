//! The run's script: which suites are asked of the running app, in which order, and as whom, once
//! the app is up behind the fence.
//!
//! Until 8 October 2026 this lived in `crates/sv-run/src/docker.rs`, in the middle of the 568-line
//! function that also made the network, started the helpers and the app, and tore it all down, so
//! `sv-run` depended on `sv-check` (the reverse of the stated layering) and the order of the suites
//! could be tried only with Docker. Now the script is here, written against [`Services`]: what the
//! harness alone can do (a way to the app with the helpers it has, the helpers' readiness, the app's
//! log, a second copy of the app with the kill switch on, a seed, a look at whether the app is still
//! up), and nothing about containers. Its tests run it against a fake harness and show the order.
//! The Docker-only residue, the fence, the limits, the install step, the teardown, and the app's own
//! tests inside its container, stays in `sv-run` (the architecture assessment of 8 October 2026,
//! item 4, second half).

mod database_lost;
pub use database_lost::{DatabaseLost, Stopped};

use crate::probes::{ProbeRequest, ProbeResponse};
use crate::running::Liveness;
use crate::signed_in::{Accounts, Http, Patient};
use std::cell::Cell;
use sv_manifest::{
    AiSection, FetchSection, McpServerSection, OidcSection, PolicySection, UsersSection,
};

/// What the manifest says the run can ask, and how, as the harness read it.
pub struct Plan<'a> {
    pub users: Option<&'a UsersSection>,
    pub policy: &'a PolicySection,
    pub oidc: Option<&'a OidcSection>,
    /// A client registered with the app's own authorization server (ADR-151).
    pub oauth_client: Option<&'a sv_manifest::OauthClientSection>,
    pub ai: Option<&'a AiSection>,
    pub mcp_server: Option<&'a McpServerSection>,
    pub fetch: Option<&'a FetchSection>,
    pub health_path: &'a str,
    /// Wait out the session timeouts the owner states (`sv run --slow`).
    pub slow: bool,
    /// The accounts this run made for its users, when it has users.
    pub accounts: Option<&'a Accounts>,
    /// The token the app's MCP server was told to accept, when it takes one.
    pub mcp_token: Option<&'a str>,
    /// The ASVS level stackvet.toml holds the app to (`target_level`, ADR-130): the level 3 probes run only at 3
    /// (ADR-161).
    pub level: u8,
    /// The public keys written in the app's own files, for the check of its own sign-in token (ADR-178).
    pub public_keys: &'a [String],
}

/// Which copy of the app a way to it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The app as started.
    App,
    /// The second copy, with the kill switch on (C9.6.1), while it runs.
    SwitchedOff,
    /// A copy started as the first was, with nothing changed, while the test provider's published details name
    /// another issuer, and then again once they are right (V10.5.3, ADR-127, Later, 21 November 2026).
    Again,
}

/// Whether a way to the app is given the test model, and which way: as the suites did before the
/// script moved here, some take the model only when it answers, and the kill-switch check takes it
/// as started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    #[default]
    None,
    /// The model, when the run has one and it answers its health check.
    IfAnswering,
    /// The model, when the run has one, answering or not.
    AsStarted,
}

/// Which helpers a way to the app is given. Each only when the run has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct With {
    pub mail: bool,
    /// The test identity provider, when it answers its health check.
    pub provider: bool,
    pub browser: bool,
    pub model: Model,
}

/// What only the harness can do for the script. `sv-run` implements it over Docker; the tests here
/// implement it over nothing, and record the order.
pub trait Services {
    /// A way to send requests to `target`, given these helpers, for as long as a suite runs.
    fn http<'s>(&'s self, target: Target, with: With) -> Box<dyn Http + 's>;
    /// The test model's address on the fenced network, when the run has one and it answers.
    fn model_canary(&self) -> Option<String>;
    /// The app's log so far, read after the questions whose events it should hold.
    fn app_log(&self) -> String;
    /// Runs the manifest's seed command in `target`, with the accounts in its environment: what it printed as
    /// `NAME=value` lines, for the manifest's `{seed:NAME}` (backlog 0536), or why it failed.
    fn seed(
        &self,
        target: Target,
        seed: &str,
        accounts: &Accounts,
    ) -> Result<std::collections::BTreeMap<String, String>, String>;
    /// Starts the second copy of the app with `setting` on, and waits until it answers.
    fn start_switched_off(&self, setting: &str) -> bool;
    /// Removes the second copy.
    fn remove_switched_off(&self);
    /// Starts a copy of the app as the first was started, under its own name ([`Target::Again`]), and waits until
    /// it answers. None by default: a harness that cannot start one leaves V10.5.3 not assessed, and says so.
    fn start_again(&self) -> bool {
        false
    }
    /// Removes that copy, if it is there.
    fn remove_again(&self) {}
    /// Whether the app is still up and answering, `after` what was just asked (V16.5.4).
    fn liveness(&self, after: &str) -> Liveness;
    /// The databases started beside the app that are no longer running, or `None` when each still is. None by default:
    /// a harness that starts no database has none to lose.
    fn databases_stopped(&self) -> Option<Stopped> {
        None
    }
    /// Told as each suite begins, in a few words, so a person watching a long run sees it move
    /// (backlog 226, part 2, item 15). Nothing by default.
    fn starting(&self, _suite: &str) {}
}

/// What the script came to, in the order it was asked.
#[derive(Debug, Default)]
pub struct Outcome {
    pub probe_responses: Vec<ProbeResponse>,
    pub probes_rate_limited: Vec<String>,
    pub signed_in: Option<crate::signed_in::Outcome>,
    pub oidc: Option<crate::signed_in::Outcome>,
    pub mcp_server: Option<crate::signed_in::Outcome>,
    pub fetch: Option<crate::signed_in::Outcome>,
    pub ai: Option<crate::signed_in::Outcome>,
    pub liveness: Vec<Liveness>,
    /// The database that did not last the run, when one did not. What was asked by then and since is not used
    /// (`database_lost`); when it was lost after [`ANONYMOUS`], nothing here is.
    pub database_lost: Option<DatabaseLost>,
    /// How long each suite took, in milliseconds, in the order asked: from its start to the next
    /// one's, the last to the end of the script (backlog 226, part 2, item 13).
    pub timings: Vec<(&'static str, u64)>,
}

/// What the suites that ask as a signed-in user are given: the second test user, so nothing after
/// them depends on the first's session.
fn as_second_user<'a>(
    plan: &Plan<'a>,
) -> Option<(&'a UsersSection, &'a crate::signed_in::Account)> {
    plan.users
        .zip(plan.accounts)
        .map(|(users, accounts)| (users, &accounts.b))
}

/// The first group of questions, which the rest build on.
pub const ANONYMOUS: &str = "the questions asked as somebody not signed in";

/// The script, once the app is up: the anonymous questions; whether the app is still up; the
/// signed-in suites; sign-in through the test provider; the app as an MCP server; the feature that
/// fetches an address; the AI feature, with the kill switch tried on a second copy; and whether the
/// app is still up after all of that, when any of it was asked. After each, whether every database started beside the app
/// is still running: what a suite showed when one is not is thrown away, and nothing more is asked. Each suite runs only when the
/// manifest says how, and says so itself when it cannot.
pub fn run(services: &dyn Services, plan: &Plan, probes: &[ProbeRequest]) -> Outcome {
    let mut out = Outcome::default();
    // One budget of waiting for a rate limiter for the whole run (`MOST_WAITING`), shared by every
    // suite, so the run cannot wait five minutes in each of them (ADR-021, Later, 8 October 2026).
    let spent = Cell::new(0);
    // Each suite as it begins: said to the harness, and its start kept for its time.
    let begun: std::cell::RefCell<Vec<(&'static str, std::time::Instant)>> = Default::default();
    let begin = |suite: &'static str| {
        services.starting(suite);
        begun.borrow_mut().push((suite, std::time::Instant::now()));
    };

    // 4. The probes, while the app is up and the fence is in place. A request that gets no
    //    answer is left out rather than recorded as an empty response: "the app said nothing"
    //    and "the app has no Content-Security-Policy" are not the same sentence. So is one the
    //    app's rate limiter was still answering after waiting as it asked: its page is not the
    //    app's (`ask_anonymously`).
    {
        begin(ANONYMOUS);
        let mut http = services.http(Target::App, With::default());
        let (responses, limited) =
            crate::signed_in::ask_anonymously_within(http.as_mut(), probes, &spent);
        out.probe_responses = responses;
        out.probes_rate_limited = limited;
    }
    out.liveness.push(services.liveness(ANONYMOUS));
    // Looked at after the app is: an app that stops when its database does is then not taken for one a question stopped.
    let mut lost: Option<DatabaseLost> = None;
    let look = |lost: &mut Option<DatabaseLost>, after: &'static str| {
        *lost = services.databases_stopped().map(|stopped| DatabaseLost {
            after,
            while_asking: true,
            stopped,
        });
    };
    look(&mut lost, ANONYMOUS);
    if lost.is_some() {
        out.database_lost = lost;
        return out;
    }
    // A suite's own results, or what is left of them when a database had stopped by the end of it.
    let keep = |lost: &mut Option<DatabaseLost>, after: &'static str, asked| {
        look(lost, after);
        match &*lost {
            Some(lost) => lost.thrown_away(asked),
            None => asked,
        }
    };

    // 4b. As signed-in users, when stackvet.toml says how. After the anonymous probes, so
    //     those see the app as a stranger first; before the tests, which may change its data.
    out.signed_in = plan.users.zip(plan.accounts).map(|(users, accounts)| {
        let suite = "the questions asked as the test users";
        begin(suite);
        let asked = signed_in(services, plan, users, accounts, &spent);
        keep(&mut lost, suite, asked)
    });

    // 4c. Signing in through the test provider, when the app signs in through another service.
    //     A provider that never came up leaves the way to it empty, and the check says so.
    // 4c, 4c', 4c'': each with a rate limiter's answer waited out, as the signed-in suites have
    //     it (`Patient`); until 8 October 2026 these three took the app's answers as they came.
    out.oidc = plan.oidc.map(|section| {
        if let Some(lost) = &lost {
            return lost.not_asked(crate::oidc::IDS);
        }
        let suite = "signing in through the test provider";
        begin(suite);
        // A browser too, when the run has one: the storage left after signing out of this way in (backlog 0629).
        let browser = plan.users.is_some_and(|u| u.browser.is_some());
        let mut http = services.http(
            Target::App,
            With {
                provider: true,
                browser,
                ..With::default()
            },
        );
        let mut patient = Patient::within(http.as_mut(), &spent);
        let mut out = crate::oidc::run(&mut patient, section);
        if browser {
            crate::oidc::browser_storage(&mut patient, section, &mut out);
        }
        patient.settle(&mut out);
        // Last, since it starts a copy of the app of its own: the provider's published details wrong from the
        // copy's start (V10.5.3, backlog 0620).
        crate::oidc::wrong_metadata(services, section, &spent, &mut out);
        keep(&mut lost, suite, out)
    });

    // 4c'. The app as an MCP server, when stackvet.toml says where it answers.
    out.mcp_server = plan.mcp_server.map(|section| {
        if let Some(lost) = &lost {
            return lost.not_asked(&crate::mcp_server::asked(section));
        }
        begin("the app as an MCP server");
        let mut http = services.http(Target::App, With::default());
        let mut patient = Patient::within(http.as_mut(), &spent);
        let mut out = crate::mcp_server::run(&mut patient, section, plan.mcp_token);
        patient.settle(&mut out);
        keep(&mut lost, "asking the app as an MCP server", out)
    });

    // 4c''. A feature that fetches an address a person gives it, pointed at the test model's
    //      server, which records each fetch.
    out.fetch = plan.fetch.map(|section| {
        if let Some(lost) = &lost {
            return lost.not_asked(crate::fetch::asked(section));
        }
        begin("the feature that fetches an address");
        let canary = services.model_canary();
        let mut http = services.http(
            Target::App,
            With {
                model: Model::IfAnswering,
                ..With::default()
            },
        );
        let context = crate::fetch::Context {
            signed_in: as_second_user(plan),
            canary: canary.as_deref(),
        };
        let mut patient = Patient::within(http.as_mut(), &spent);
        let mut out = crate::fetch::run(&mut patient, section, &context);
        patient.settle(&mut out);
        keep(&mut lost, "asking the feature that fetches an address", out)
    });

    // 4d. The AI feature, through the test model, when stackvet.toml says how to reach it.
    //     Last of the questions, as the second test user when it needs one: nothing after it
    //     depends on that user's session. Not through `Patient`: the suite waits a limiter out
    //     itself where an answer matters, and its rate check (C11.2.2) sets out to make the app
    //     refuse, which a wait and a second try would unmake.
    out.ai = plan.ai.map(|section| {
        if let Some(lost) = &lost {
            return lost.not_asked(crate::ai::ALL);
        }
        begin("the AI feature");
        let asked = ai(services, plan, section);
        keep(&mut lost, "asking the AI feature", asked)
    });

    // Still up after everything else it was asked, while the sidecar can still ask it. Not looked at when a database has
    // stopped: whether the app is up then says nothing about what it was asked.
    if lost.is_none()
        && (out.signed_in.is_some()
            || out.oidc.is_some()
            || out.ai.is_some()
            || out.mcp_server.is_some()
            || out.fetch.is_some())
    {
        let after = "the signed-in, sign-in, and AI questions as well";
        out.liveness.push(services.liveness(after));
        look(&mut lost, "the last look at whether the app was still up");
    }
    out.database_lost = lost;
    let ended = std::time::Instant::now();
    let begun = begun.into_inner();
    out.timings = begun
        .iter()
        .enumerate()
        .map(|(i, (suite, at))| {
            let until = begun.get(i + 1).map_or(ended, |(_, next)| *next);
            let took = until.saturating_duration_since(*at).as_millis();
            (*suite, u64::try_from(took).unwrap_or(u64::MAX))
        })
        .collect();
    out
}

/// The signed-in suites: the seed, when there is one, then everything the probes can ask, then
/// what the app wrote down about it.
fn signed_in(
    services: &dyn Services,
    plan: &Plan,
    users: &UsersSection,
    accounts: &Accounts,
    spent: &Cell<u64>,
) -> crate::signed_in::Outcome {
    let mut http = crate::signed_in::recording::Recording::new(services.http(
        Target::App,
        With {
            mail: true,
            browser: true,
            model: Model::IfAnswering,
            ..With::default()
        },
    ));
    if !users.problems().is_empty() {
        // Nothing is run or asked; the suite says what is missing.
        return crate::signed_in::run(&mut http, users, accounts, true, plan.policy);
    }
    // What the seed printed for `{seed:NAME}` goes to the run on the accounts (backlog 0536).
    let with_values;
    let (seeded, accounts) = match &users.seed {
        Some(seed) => match services.seed(Target::App, seed, accounts) {
            Ok(values) => {
                with_values = Accounts {
                    seed_values: values,
                    ..accounts.clone()
                };
                (true, &with_values)
            }
            Err(why) => {
                return crate::signed_in::Outcome {
                    not_assessed: crate::skips::Skips::of(
                        "V8.2.1, V8.2.2, V7.2.4, V7.4.1, V3.5.1, V3.3.2, V3.3.4",
                        why,
                    ),
                    ..Default::default()
                };
            }
        },
        None => (false, accounts),
    };
    let mut out = crate::signed_in::run_within(
        &mut http,
        users,
        accounts,
        seeded,
        crate::signed_in::Terms {
            policy: plan.policy,
            slow: plan.slow,
            level: plan.level,
            public_keys: plan.public_keys,
        },
        spent,
        plan.oauth_client,
    );
    out.exchanges = http.finish();
    crate::signed_in::name_credits(&mut out.verified, &out.exchanges);

    // Last of all, and only after everything the probes do: whether the app wrote any of it
    // down. Reading the log earlier would be reading it before the events happened.
    let log = services.app_log();
    let logged = crate::logs::evaluate(&out.log_markers, &log);
    out.findings.extend(logged.findings);
    out.verified.extend(logged.verified);
    out.not_assessed.extend(logged.not_assessed);
    out.steps.extend(logged.steps);
    out.log_lines = logged.lines;
    out.log_tail = crate::logs::tail(&log);
    keep_out(&accounts.seed_values, &mut out);
    keep_out_issued(&mut out);
    out
}

/// The codes and tokens the app's own authorization server issued (ADR-151) taken out of everything the run writes
/// down: they work only in the copy of the app the run started, and are keys all the same.
pub fn keep_out_issued(out: &mut crate::signed_in::Outcome) {
    let issued: std::collections::BTreeMap<String, String> = std::mem::take(&mut out.issued)
        .into_iter()
        .enumerate()
        .map(|(i, value)| (i.to_string(), value))
        .collect();
    blank(&issued, ISSUED_SHOWN, out);
}

/// What the run writes down in place of a sign-in code or token the app's own authorization server issued.
pub const ISSUED_SHOWN: &str = "[a code or token the app issued]";

/// What the run writes down: what it shows in place of a value the seed printed.
pub const SEED_VALUE_SHOWN: &str = "[a value the seed printed]";

/// Each value the seed printed taken out of everything the run writes down, as the passwords are (backlog 0536,
/// ADR-124): an app may echo an invite code back in a page, and its log may name it. A value shorter than four
/// characters is not looked for, since it would match ordinary text.
pub fn keep_out(
    values: &std::collections::BTreeMap<String, String>,
    out: &mut crate::signed_in::Outcome,
) {
    blank(values, SEED_VALUE_SHOWN, out);
}

/// Each of `values` taken out of everything the run writes down, with `shown` in its place.
fn blank(
    values: &std::collections::BTreeMap<String, String>,
    shown: &str,
    out: &mut crate::signed_in::Outcome,
) {
    let secrets: Vec<&str> = values
        .values()
        .map(String::as_str)
        .filter(|v| v.chars().count() >= 4)
        .collect();
    if secrets.is_empty() {
        return;
    }
    let clean = |text: &mut String| {
        for secret in &secrets {
            if text.contains(secret) {
                *text = text.replace(secret, shown);
            }
        }
    };
    out.steps.iter_mut().for_each(clean);
    out.log_tail.iter_mut().for_each(clean);
    out.not_assessed.reasons_mut().for_each(clean);
    for finding in &mut out.findings {
        clean(&mut finding.title);
        clean(&mut finding.description);
    }
    for credit in &mut out.verified {
        clean(&mut credit.scope);
    }
    for exchange in &mut out.exchanges {
        clean(&mut exchange.path);
        clean(&mut exchange.body);
        for (_, value) in &mut exchange.headers {
            clean(value);
        }
    }
    for kept in &mut out.log_lines {
        clean(&mut kept.line);
    }
}

/// The AI feature's suite, then what the app logged about it, then the kill switch on a second
/// copy of the app (C9.6.1), so the first and the declared tests are left as they were.
fn ai(services: &dyn Services, plan: &Plan, section: &AiSection) -> crate::signed_in::Outcome {
    let context = crate::ai::Context {
        signed_in: as_second_user(plan),
        policy: plan.policy,
        health: plan.health_path,
        seeded: plan.users.is_some_and(|u| u.seed.is_some()),
        owner: plan.accounts.map(|accounts| &accounts.a),
    };
    // Recorded as the signed-in suite is, so each finding can name the questions that showed it (backlog 0381).
    let (mut outcome, markers) = {
        let mut http = crate::signed_in::recording::Recording::new(services.http(
            Target::App,
            With {
                model: Model::IfAnswering,
                ..With::default()
            },
        ));
        let (mut outcome, markers) = crate::ai::run(&mut http, section, &context);
        outcome.exchanges = http.finish();
        (outcome, markers)
    };
    // Then what the app wrote down about it, read after the questions, as the signed-in suite
    // reads its own markers.
    let log = services.app_log();
    crate::ai::logged(&markers, &log, &mut outcome);

    let started = match &section.kill_switch {
        Some(switch) if markers.model_reached => {
            services.start_switched_off(switch)
                && match (section.signed_in, plan.users, plan.accounts) {
                    (true, Some(users), Some(accounts)) => users.seed.as_ref().is_none_or(|seed| {
                        services.seed(Target::SwitchedOff, seed, accounts).is_ok()
                    }),
                    _ => true,
                }
        }
        _ => false,
    };
    {
        let mut http = services.http(
            Target::SwitchedOff,
            With {
                model: Model::AsStarted,
                ..With::default()
            },
        );
        crate::ai::kill_switch(
            http.as_mut(),
            section,
            &context,
            &markers,
            started,
            &mut outcome,
        );
    }
    services.remove_switched_off();
    outcome
}

#[cfg(test)]
mod database_lost_tests;
#[cfg(test)]
mod progress_tests;

#[cfg(test)]
mod issued_keep_out_tests;
#[cfg(test)]
mod oidc_browser_tests;
#[cfg(test)]
mod seed_keep_out_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A harness over nothing: every request goes unanswered, and every call is written down.
    struct Nothing {
        calls: RefCell<Vec<String>>,
    }

    struct Quiet;
    impl Http for Quiet {
        fn send(&mut self, _request: &ProbeRequest) -> Option<ProbeResponse> {
            None
        }
    }

    impl Services for Nothing {
        fn http<'s>(&'s self, target: Target, with: With) -> Box<dyn Http + 's> {
            self.calls
                .borrow_mut()
                .push(format!("http {target:?} {with:?}"));
            Box::new(Quiet)
        }
        fn model_canary(&self) -> Option<String> {
            self.calls.borrow_mut().push("model_canary".to_owned());
            None
        }
        fn app_log(&self) -> String {
            self.calls.borrow_mut().push("app_log".to_owned());
            String::new()
        }
        fn seed(
            &self,
            target: Target,
            _seed: &str,
            _accounts: &Accounts,
        ) -> Result<std::collections::BTreeMap<String, String>, String> {
            self.calls.borrow_mut().push(format!("seed {target:?}"));
            Ok(Default::default())
        }
        fn start_switched_off(&self, _setting: &str) -> bool {
            self.calls
                .borrow_mut()
                .push("start_switched_off".to_owned());
            false
        }
        fn remove_switched_off(&self) {
            self.calls
                .borrow_mut()
                .push("remove_switched_off".to_owned());
        }
        fn liveness(&self, after: &str) -> Liveness {
            self.calls.borrow_mut().push(format!("liveness: {after}"));
            Liveness {
                after: after.to_owned(),
                status: "running".to_owned(),
                restarts: 0,
                exit_code: 0,
                out_of_memory: false,
                answered: true,
                turned_away: None,
                not_asked: None,
            }
        }
    }

    fn accounts() -> Accounts {
        let account = |role: &str| crate::signed_in::Account {
            user: format!("sv-{role}@example.test"),
            password: format!("Sv-{role}-aZ9!"),
        };
        Accounts {
            a: account("a"),
            b: account("b"),
            admin: None,
            spare: "0123456789abcdef0123456789abcdef".to_owned(),
            totp: None,
            admin_totp_secret: None,
            seed_values: Default::default(),
        }
    }

    fn first_words(calls: &[String]) -> Vec<String> {
        calls
            .iter()
            .map(|c| c.split(' ').take(2).collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn with_nothing_in_the_manifest_only_the_anonymous_questions_and_one_look_are_made() {
        let harness = Nothing {
            calls: RefCell::new(Vec::new()),
        };
        let policy = PolicySection::default();
        let plan = Plan {
            users: None,
            policy: &policy,
            oidc: None,
            oauth_client: None,
            ai: None,
            mcp_server: None,
            fetch: None,
            health_path: "/",
            slow: false,
            accounts: None,
            mcp_token: None,
            level: 2,
            public_keys: &[],
        };
        let out = run(&harness, &plan, &[]);
        assert_eq!(
            harness.calls.borrow().as_slice(),
            [
                "http App With { mail: false, provider: false, browser: false, model: None }",
                "liveness: the questions asked as somebody not signed in",
            ]
        );
        assert!(out.signed_in.is_none() && out.oidc.is_none() && out.ai.is_none());
        assert!(out.mcp_server.is_none() && out.fetch.is_none());
        assert_eq!(out.liveness.len(), 1);
    }

    #[test]
    fn every_suite_the_manifest_asks_for_runs_in_its_order_and_the_app_is_looked_at_again_after() {
        let harness = Nothing {
            calls: RefCell::new(Vec::new()),
        };
        let (users, policy) = (UsersSection::default(), PolicySection::default());
        let (oidc, ai) = (OidcSection::default(), AiSection::default());
        let (mcp, fetch) = (McpServerSection::default(), FetchSection::default());
        let accounts = accounts();
        let plan = Plan {
            users: Some(&users),
            policy: &policy,
            oidc: Some(&oidc),
            oauth_client: None,
            ai: Some(&ai),
            mcp_server: Some(&mcp),
            fetch: Some(&fetch),
            health_path: "/health",
            slow: false,
            accounts: Some(&accounts),
            mcp_token: Some("t"),
            level: 2,
            public_keys: &[],
        };
        let out = run(&harness, &plan, &[]);
        let calls = harness.calls.borrow();
        // The setup: every suite was asked, each saying for itself what it could not do.
        assert!(out.signed_in.is_some() && out.oidc.is_some() && out.mcp_server.is_some());
        assert!(out.fetch.is_some() && out.ai.is_some());
        assert_eq!(out.liveness.len(), 2, "{calls:?}");
        // The order: anonymous first, then a look; signed in (with the mail server, the browser,
        // and the model when it answers); the provider; the MCP server; the fetch (the model's
        // address first); the AI feature, its log, the kill switch's copy (the model as started),
        // which is removed; then the second look.
        assert_eq!(
            calls.as_slice(),
            [
                "http App With { mail: false, provider: false, browser: false, model: None }",
                "liveness: the questions asked as somebody not signed in",
                "http App With { mail: true, provider: false, browser: true, model: IfAnswering }",
                "http App With { mail: false, provider: true, browser: false, model: None }",
                "http App With { mail: false, provider: false, browser: false, model: None }",
                "model_canary",
                "http App With { mail: false, provider: false, browser: false, model: IfAnswering }",
                "http App With { mail: false, provider: false, browser: false, model: IfAnswering }",
                "app_log",
                "http SwitchedOff With { mail: false, provider: false, browser: false, model: AsStarted }",
                "remove_switched_off",
                "liveness: the signed-in, sign-in, and AI questions as well",
            ],
            "{:?}",
            first_words(&calls)
        );
    }

    /// A harness whose app answers every request with its rate limiter, asking for a second's
    /// wait, and writes down what was sent and waited.
    struct Limited {
        sent: RefCell<Vec<String>>,
        waited: RefCell<u64>,
    }

    struct LimiterOnly<'a>(&'a Limited);
    impl Http for LimiterOnly<'_> {
        fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
            self.0.sent.borrow_mut().push(request.id.clone());
            Some(ProbeResponse {
                id: request.id.clone(),
                status: 429,
                headers: vec![("Retry-After".to_owned(), "1".to_owned())],
                body: "slow down".to_owned(),
            })
        }
        fn wait(&mut self, seconds: u64) {
            *self.0.waited.borrow_mut() += seconds;
        }
    }

    impl Services for Limited {
        fn http<'s>(&'s self, _target: Target, _with: With) -> Box<dyn Http + 's> {
            Box::new(LimiterOnly(self))
        }
        fn model_canary(&self) -> Option<String> {
            None
        }
        fn app_log(&self) -> String {
            String::new()
        }
        fn seed(
            &self,
            _: Target,
            _: &str,
            _: &Accounts,
        ) -> Result<std::collections::BTreeMap<String, String>, String> {
            Ok(Default::default())
        }
        fn start_switched_off(&self, _: &str) -> bool {
            false
        }
        fn remove_switched_off(&self) {}
        fn liveness(&self, after: &str) -> Liveness {
            Liveness {
                after: after.to_owned(),
                status: "running".to_owned(),
                restarts: 0,
                exit_code: 0,
                out_of_memory: false,
                answered: true,
                turned_away: None,
                not_asked: None,
            }
        }
    }

    #[test]
    fn the_mcp_suite_waits_a_limiter_out_once_and_says_when_it_kept_answering() {
        // Until 8 October 2026 the OIDC, MCP, and fetch suites took a limiter's answer as the
        // app's. Now each goes through `Patient`: the request is sent again after the wait the
        // app asks for, and a limiter that keeps answering is said, as the signed-in suites say it.
        let harness = Limited {
            sent: RefCell::new(Vec::new()),
            waited: RefCell::new(0),
        };
        let policy = PolicySection::default();
        let mcp = McpServerSection {
            path: "/mcp".to_owned(),
            ..McpServerSection::default()
        };
        let plan = Plan {
            users: None,
            policy: &policy,
            oidc: None,
            oauth_client: None,
            ai: None,
            mcp_server: Some(&mcp),
            fetch: None,
            health_path: "/",
            slow: false,
            accounts: None,
            mcp_token: None,
            level: 2,
            public_keys: &[],
        };
        let out = run(&harness, &plan, &[]);
        let sent = harness.sent.borrow();
        // The setup: the suite asked, and was answered by the limiter each time.
        let first = sent.iter().filter(|id| *id == "mcp-initialize").count();
        assert_eq!(first, 2, "sent once, waited, sent once more: {sent:?}");
        assert!(*harness.waited.borrow() >= 1, "waited as the app asked");
        let mcp = out.mcp_server.expect("the MCP suite ran");
        assert!(
            mcp.steps
                .iter()
                .any(|s| s.contains("rate limiter was still answering")),
            "{:?}",
            mcp.steps
        );
        assert!(
            mcp.verified.is_empty(),
            "nothing is credited behind a limiter"
        );
    }

    #[test]
    fn the_run_waits_for_a_limiter_at_most_once_over_all_its_suites() {
        // One budget (`MOST_WAITING`) for the run: with the limiter answering everything, the
        // MCP and fetch suites together wait no longer than one suite alone may.
        let harness = Limited {
            sent: RefCell::new(Vec::new()),
            waited: RefCell::new(0),
        };
        let policy = PolicySection::default();
        let mcp = McpServerSection {
            path: "/mcp".to_owned(),
            ..McpServerSection::default()
        };
        let fetch = FetchSection::default();
        let plan = Plan {
            users: None,
            policy: &policy,
            oidc: None,
            oauth_client: None,
            ai: None,
            mcp_server: Some(&mcp),
            fetch: Some(&fetch),
            health_path: "/",
            slow: false,
            accounts: None,
            mcp_token: None,
            level: 2,
            public_keys: &[],
        };
        let _ = run(&harness, &plan, &[]);
        assert!(
            *harness.waited.borrow() <= crate::signed_in::MOST_WAITING,
            "waited {} seconds over the run",
            harness.waited.borrow()
        );
    }

    #[test]
    fn the_kill_switch_copy_is_started_only_when_the_model_was_reached() {
        // With a harness that answers nothing the model is never reached, so the copy is never
        // started: the test above shows no `start_switched_off`. This holds the other half: the
        // suite is still asked about the switch, and told the copy did not start.
        let harness = Nothing {
            calls: RefCell::new(Vec::new()),
        };
        let policy = PolicySection::default();
        let ai = AiSection {
            kill_switch: Some("AI_DISABLED=1".to_owned()),
            ..AiSection::default()
        };
        let plan = Plan {
            users: None,
            policy: &policy,
            oidc: None,
            oauth_client: None,
            ai: Some(&ai),
            mcp_server: None,
            fetch: None,
            health_path: "/",
            slow: false,
            accounts: None,
            mcp_token: None,
            level: 2,
            public_keys: &[],
        };
        let out = run(&harness, &plan, &[]);
        let calls = harness.calls.borrow();
        assert!(
            !calls.iter().any(|c| c == "start_switched_off"),
            "{calls:?}"
        );
        assert!(
            calls.iter().any(|c| c == "remove_switched_off"),
            "{calls:?}"
        );
        let ai = out.ai.unwrap();
        assert!(
            ai.not_assessed
                .iter()
                .any(|(ids, _)| ids.contains("C9.6.1")),
            "{:?}",
            ai.not_assessed
        );
    }
}
