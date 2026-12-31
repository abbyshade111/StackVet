//! What a run keeps when a database started beside the app stops partway (backlog 1050).

use super::*;
use crate::finding::Location;
use std::cell::RefCell;

/// A harness whose app says yes to everything, and whose database is gone from the look numbered `gone_at` on (from 1).
struct Beside {
    gone_at: usize,
    looks: Cell<usize>,
    said: RefCell<Vec<String>>,
}

struct Yes;
impl Http for Yes {
    fn send(&mut self, request: &ProbeRequest) -> Option<ProbeResponse> {
        Some(ProbeResponse {
            id: request.id.clone(),
            status: 200,
            headers: vec![("content-type".to_owned(), "text/html".to_owned())],
            body: "ok".to_owned(),
        })
    }
}

impl Services for Beside {
    fn http<'s>(&'s self, _target: Target, _with: With) -> Box<dyn Http + 's> {
        Box::new(Yes)
    }
    fn model_canary(&self) -> Option<String> {
        None
    }
    fn app_log(&self) -> String {
        String::new()
    }
    fn seed(
        &self,
        _target: Target,
        _seed: &str,
        _accounts: &Accounts,
    ) -> Result<std::collections::BTreeMap<String, String>, String> {
        Ok(Default::default())
    }
    fn start_switched_off(&self, _setting: &str) -> bool {
        false
    }
    fn remove_switched_off(&self) {}
    fn liveness(&self, after: &str) -> Liveness {
        self.said.borrow_mut().push("(is the app up)".to_owned());
        Liveness {
            after: after.to_owned(),
            status: "running".to_owned(),
            restarts: 0,
            exit_code: 0,
            out_of_memory: false,
            answered: true,
            turned_away: None,
        }
    }
    fn databases_stopped(&self) -> Option<Stopped> {
        self.said
            .borrow_mut()
            .push("(are the databases up)".to_owned());
        self.looks.set(self.looks.get() + 1);
        (self.looks.get() >= self.gone_at).then(|| Stopped {
            said: "PostgreSQL had stopped (its container is `exited`, exit code 1)".to_owned(),
            out_of_memory: false,
        })
    }
    fn starting(&self, suite: &str) {
        self.said.borrow_mut().push(suite.to_owned());
    }
}

const SIGNED_IN: &str = "the questions asked as the test users";

/// A run that asks everything, with the database gone from the look numbered `gone_at`, and what happened in order.
fn with_the_database_gone_at(gone_at: usize) -> (Outcome, Vec<String>) {
    let harness = Beside {
        gone_at,
        looks: Cell::new(0),
        said: RefCell::new(Vec::new()),
    };
    let (users, policy) = (UsersSection::default(), PolicySection::default());
    let (oidc, ai) = (OidcSection::default(), AiSection::default());
    let (mcp, fetch) = (McpServerSection::default(), FetchSection::default());
    let account = |role: &str| crate::signed_in::Account {
        user: format!("sv-{role}@example.test"),
        password: format!("Sv-{role}-aZ9!"),
    };
    let accounts = Accounts {
        a: account("a"),
        b: account("b"),
        admin: None,
        spare: "0123456789abcdef0123456789abcdef".to_owned(),
        totp: None,
        admin_totp_secret: None,
        seed_values: Default::default(),
    };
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
    (out, harness.said.into_inner())
}

fn suites(said: &[String]) -> Vec<&str> {
    said.iter()
        .map(String::as_str)
        .filter(|s| !s.starts_with('('))
        .collect()
}

#[test]
fn with_every_database_up_nothing_is_thrown_away_and_each_suite_is_looked_at() {
    let (out, said) = with_the_database_gone_at(usize::MAX);
    assert_eq!(out.database_lost, None);
    assert_eq!(suites(&said).len(), 6, "{said:?}");
    // After each of the six, and once more after the app was last seen up.
    let looks = said.iter().filter(|s| *s == "(are the databases up)");
    assert_eq!(looks.count(), 7, "{said:?}");
    assert_eq!(out.liveness.len(), 2);
    let whole = format!("{:?}", (&out.signed_in, &out.oidc, &out.ai, &out.fetch));
    assert!(!whole.contains("PostgreSQL"), "{whole}");
}

#[test]
fn one_gone_after_the_first_questions_ends_it_there() {
    let (out, said) = with_the_database_gone_at(1);
    let lost = out.database_lost.expect("it was lost");
    assert_eq!((lost.after, lost.while_asking), (ANONYMOUS, true));
    assert_eq!(suites(&said), [ANONYMOUS]);
    assert!(out.signed_in.is_none() && out.ai.is_none());
}

#[test]
fn one_gone_after_a_later_group_costs_that_group_and_the_rest() {
    let (out, said) = with_the_database_gone_at(2);
    assert_eq!(out.database_lost.as_ref().map(|l| l.after), Some(SIGNED_IN));
    assert_eq!(
        suites(&said),
        [ANONYMOUS, SIGNED_IN],
        "the rest are not asked"
    );
    assert_eq!(out.liveness.len(), 1, "nor is the app looked at again");
    let left = [
        (&out.signed_in, "so nothing these questions showed is used"),
        (&out.oidc, "so this was not asked"),
        (&out.mcp_server, "so this was not asked"),
        (&out.fetch, "so this was not asked"),
        (&out.ai, "so this was not asked"),
    ];
    for (outcome, so) in left {
        let outcome = outcome.as_ref().expect("said, and not left out");
        assert!(outcome.findings.is_empty() && outcome.verified.is_empty());
        let [(ids, why)] = &outcome.not_assessed[..] else {
            panic!("one reason for all: {:?}", outcome.not_assessed)
        };
        assert!(ids.starts_with('V') || ids.starts_with('C'), "{ids}");
        assert!(
            why.starts_with(
                "After the questions asked as the test users, PostgreSQL had stopped ("
            ) && why.contains(so),
            "{why}"
        );
    }
}

/// The app is looked at first and its databases after: one that went with its database is then never taken for one that a
/// question stopped.
#[test]
fn the_databases_are_looked_at_after_the_app_is() {
    let (out, said) = with_the_database_gone_at(7);
    let lost = out.database_lost.expect("it was lost");
    assert_eq!(lost.after, "the last look at whether the app was still up");
    assert!(lost.while_asking);
    let ends = &said[said.len() - 2..];
    assert_eq!(ends, ["(is the app up)", "(are the databases up)"]);
    let first = said.iter().position(|s| s.starts_with('(')).unwrap();
    assert_eq!(
        said[first..first + 2],
        ["(is the app up)", "(are the databases up)"]
    );
    // What the groups showed stands: every database was up at the end of each.
    let whole = format!("{:?}", (&out.signed_in, &out.oidc, &out.ai, &out.fetch));
    assert!(!whole.contains("PostgreSQL"), "{whole}");
}

fn finding_on(requirement: &str) -> crate::Finding {
    crate::finding::found(crate::Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: "probe.made-up".to_owned(),
        title: "Made up".to_owned(),
        severity: crate::Severity::High,
        confidence: crate::Confidence::High,
        location: Location::running_app(),
        secret: None,
        requirement_ids: vec![requirement.to_owned()],
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
    })
}

/// A pass earned from an app that had lost its database is the thing to fear most: its error page read as a refusal.
#[test]
fn a_pass_and_a_finding_alike_become_not_assessed_and_the_record_is_kept() {
    let lost = DatabaseLost {
        after: SIGNED_IN,
        while_asking: true,
        stopped: Stopped {
            said: "Redis had stopped (its container is `exited`, exit code 0)".to_owned(),
            out_of_memory: false,
        },
    };
    let asked = crate::signed_in::Outcome {
        findings: vec![finding_on("V8.2.2")],
        verified: vec![crate::Verified::new(
            "probe.made-up",
            &["V8.2.1", "V8.2.2"],
            "refused".to_owned(),
        )],
        not_assessed: vec![("V7.2.4, V8.2.1".to_owned(), "an older reason".to_owned())],
        steps: vec!["signed in as A".to_owned()],
        log_tail: vec!["the app's last words".to_owned()],
        issued: vec!["a-code-it-gave".to_owned()],
        ..Default::default()
    };
    let left = lost.thrown_away(asked);
    assert!(left.findings.is_empty() && left.verified.is_empty() && left.steps.is_empty());
    let [(ids, why)] = &left.not_assessed[..] else {
        panic!("{:?}", left.not_assessed)
    };
    assert_eq!(ids, "V8.2.2, V8.2.1, V7.2.4", "each once");
    assert!(!why.contains("an older reason"), "{why}");
    assert_eq!(left.log_tail, ["the app's last words"]);
    assert_eq!(
        left.issued,
        ["a-code-it-gave"],
        "what must be blanked from the record still is"
    );
}

#[test]
fn what_to_do_speaks_of_memory_only_when_that_was_why() {
    let lost = |out_of_memory| DatabaseLost {
        after: SIGNED_IN,
        while_asking: true,
        stopped: Stopped {
            said: String::new(),
            out_of_memory,
        },
    };
    assert!(lost(true).advice().contains("colima start --memory 4"));
    assert!(!lost(false).advice().contains("memory"));
}
