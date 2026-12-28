//! Backlog 0939: every upload route after the first sends its requests under ids of its own, so what a route found
//! points at the requests that route sent. Until 27 December 2026 two routes sent under the same ids, and the
//! report, which takes the first request kept under an id, quoted the first route's answer for a finding on the
//! second.

use super::super::fake_app::*;
use super::super::recording::{Recorded, Recording};
use super::*;

fn route(path: &str) -> UploadSection {
    UploadSection {
        path: path.into(),
        field: "file".into(),
        ..Default::default()
    }
}

fn asking(id: &str, path: &str) -> ProbeRequest {
    ProbeRequest {
        id: id.into(),
        method: "POST".into(),
        path: path.into(),
        headers: Vec::new(),
        body: None,
    }
}

/// A stand-in that answers every request with 200 and the request's path, under the id the request came with, and
/// keeps what it was asked: each request as (id, path), and each other thing it was asked for by name.
#[derive(Default)]
struct Kept {
    sent: Vec<(String, String)>,
    also: Vec<String>,
}

impl Kept {
    fn answer(&mut self, r: &ProbeRequest) -> ProbeResponse {
        self.sent.push((r.id.clone(), r.path.clone()));
        ProbeResponse {
            id: r.id.clone(),
            status: 200,
            headers: Vec::new(),
            body: r.path.clone(),
        }
    }
}

impl Http for Kept {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        Some(self.answer(r))
    }
    fn send_together(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        Some(rs.iter().map(|r| Some(self.answer(r))).collect())
    }
    fn send_in_turn(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        Some(rs.iter().map(|r| Some(self.answer(r))).collect())
    }
    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.also.push(format!("mail {to} {at_least}"));
        Some(vec!["a letter".to_owned()])
    }
    fn now(&mut self) -> u64 {
        self.also.push("now".to_owned());
        7
    }
    fn wait(&mut self, seconds: u64) {
        self.also.push(format!("wait {seconds}"));
    }
    fn say(&mut self, line: &str) {
        self.also.push(format!("say {line}"));
    }
    fn prompt(&mut self, id: &str, prompt: &str) {
        self.also.push(format!("prompt {id} {prompt}"));
    }
    fn provider(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.also.push(format!("provider {}", r.id));
        Some(ProbeResponse {
            id: r.id.clone(),
            status: 204,
            headers: Vec::new(),
            body: String::new(),
        })
    }
    fn browser(&mut self, job: &crate::browser::Job) -> Option<Vec<serde_json::Value>> {
        self.also.push(format!("browser {}", job.actions.len()));
        Some(vec![serde_json::json!("looked")])
    }
    fn model(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.also.push(format!("model {}", r.id));
        Some(ProbeResponse {
            id: r.id.clone(),
            status: 201,
            headers: Vec::new(),
            body: String::new(),
        })
    }
    fn model_address(&mut self) -> Option<String> {
        self.also.push("model_address".to_owned());
        Some("http://sv-1-model:9100".to_owned())
    }
}

/// A check as the upload checks are: it sends one file under a fixed id and is credited for it, and on the routes
/// `at_fault` names it reports a finding that points at that request and at one sent before the routes were run.
fn sends_one(
    at_fault: &'static [&'static str],
) -> impl FnMut(&mut dyn Http, &UploadSection, &mut Outcome) {
    move |http: &mut dyn Http, r: &UploadSection, out: &mut Outcome| {
        let answer = http
            .send(&asking("upload-oversized", &r.path))
            .expect("the stand-in answers");
        // The check reads its answer as it always has: under the id it asked with, from the route it asked.
        assert_eq!(answer.id, "upload-oversized");
        assert_eq!(answer.body, r.path);
        out.verified.push(
            crate::Verified::new("check.x", &["V5.2.1"], "a file".to_owned())
                .with_evidence(vec!["upload-oversized".to_owned()]),
        );
        if at_fault.contains(&r.path.as_str()) {
            out.findings.push(finding_on(
                vec!["upload-oversized".to_owned(), "login-a".to_owned()],
                &OVERSIZED_FILE,
                "A file larger than the stated limit was accepted",
                Severity::Medium,
                "it was kept".to_owned(),
            ));
        }
    }
}

/// The request the report quotes for `id`: the first kept under it, as `what_was_seen` in `sv-report` takes it.
fn quoted<'a>(kept: &'a [Recorded], id: &str) -> &'a Recorded {
    kept.iter()
        .find(|e| e.id == id)
        .unwrap_or_else(|| panic!("nothing was kept under `{id}`: {kept:#?}"))
}

/// `routes` run through `sends_one` over a connection that keeps each exchange as a real run does, after one
/// request sent before any route: the outcome and what was kept.
fn run_keeping(routes: &[&str], at_fault: &'static [&'static str]) -> (Outcome, Vec<Recorded>) {
    let mut http = Recording::new(Box::new(Kept::default()));
    http.send(&asking("login-a", "/login"));
    let routes: Vec<UploadSection> = routes.iter().map(|p| route(p)).collect();
    let mut out = Outcome::default();
    on_each_upload(&mut http, &routes, |_| true, &mut out, sends_one(at_fault));
    (out, http.finish())
}

#[test]
fn a_finding_on_the_second_route_points_at_the_second_routes_request() {
    let (out, kept) = run_keeping(&["/a", "/b"], &["/b"]);
    assert_eq!(out.findings.len(), 1, "{:#?}", out.findings);
    let finding = &out.findings[0];
    assert!(finding.title.ends_with("`/b`"), "{}", finding.title);
    // The setup: the id the check wrote is the first route's request, which is what the finding pointed at.
    assert_eq!(quoted(&kept, "upload-oversized").path, "/a");
    assert_eq!(finding.evidence, ["upload-oversized-route-2", "login-a"]);
    assert_eq!(quoted(&kept, &finding.evidence[0]).path, "/b");
    // A request sent before the routes were run is the one it always was.
    assert_eq!(quoted(&kept, &finding.evidence[1]).path, "/login");
}

#[test]
fn a_finding_on_the_first_of_two_routes_keeps_the_id_it_had() {
    let (out, kept) = run_keeping(&["/a", "/b"], &["/a"]);
    assert_eq!(out.findings.len(), 1, "{:#?}", out.findings);
    assert_eq!(out.findings[0].evidence, ["upload-oversized", "login-a"]);
    assert_eq!(quoted(&kept, "upload-oversized").path, "/a");
}

#[test]
fn a_credit_every_route_gave_names_each_routes_own_request() {
    let (out, kept) = run_keeping(&["/a", "/b", "/c"], &[]);
    assert_eq!(out.verified.len(), 1, "{:#?}", out.verified);
    let evidence = &out.verified[0].evidence;
    assert_eq!(
        evidence,
        &[
            "upload-oversized",
            "upload-oversized-route-2",
            "upload-oversized-route-3"
        ]
    );
    let paths: Vec<&str> = evidence
        .iter()
        .map(|id| quoted(&kept, id).path.as_str())
        .collect();
    assert_eq!(paths, ["/a", "/b", "/c"]);
}

#[test]
fn one_route_sends_the_ids_it_always_did() {
    let (out, kept) = run_keeping(&["/only"], &["/only"]);
    let ids: Vec<&str> = kept.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["login-a", "upload-oversized"]);
    assert_eq!(out.findings[0].evidence, ["upload-oversized", "login-a"]);
    assert_eq!(out.verified[0].evidence, ["upload-oversized"]);
}

#[test]
fn requests_sent_at_once_and_in_turn_are_renamed_and_answered_as_asked() {
    let mut kept = Kept::default();
    let mut out = Outcome::default();
    on_each_upload(
        &mut kept,
        &[route("/a"), route("/b")],
        |_| true,
        &mut out,
        |http: &mut dyn Http, r: &UploadSection, out: &mut Outcome| {
            let pair = [asking("burst-1", &r.path), asking("burst-2", &r.path)];
            let at_once = http.send_together(&pair).expect("sent at once");
            let in_turn = http.send_in_turn(&pair).expect("sent in turn");
            for answers in [at_once, in_turn] {
                let ids: Vec<String> = answers.into_iter().flatten().map(|a| a.id).collect();
                assert_eq!(ids, ["burst-1", "burst-2"]);
            }
            out.findings.push(finding_on(
                vec!["burst-2".to_owned()],
                &OVERSIZED_FILE,
                "Found",
                Severity::Low,
                String::new(),
            ));
        },
    );
    let sent: Vec<(&str, &str)> = kept
        .sent
        .iter()
        .map(|(id, path)| (id.as_str(), path.as_str()))
        .collect();
    assert_eq!(
        sent,
        [
            ("burst-1", "/a"),
            ("burst-2", "/a"),
            ("burst-1", "/a"),
            ("burst-2", "/a"),
            ("burst-1-route-2", "/b"),
            ("burst-2-route-2", "/b"),
            ("burst-1-route-2", "/b"),
            ("burst-2-route-2", "/b"),
        ]
    );
    assert_eq!(out.findings[0].evidence, ["burst-2"]);
    assert_eq!(out.findings[1].evidence, ["burst-2-route-2"]);
}

#[test]
fn everything_that_is_not_a_request_to_the_app_is_passed_on_as_it_is() {
    let mut kept = Kept::default();
    let mut routed = Routed {
        inner: &mut kept,
        suffix: route_suffix(1),
        sent: BTreeSet::new(),
    };
    assert_eq!(
        routed.mail("a@example.test", 2),
        Some(vec!["a letter".to_owned()])
    );
    assert_eq!(routed.now(), 7);
    routed.wait(3);
    routed.say("waiting");
    routed.prompt("ask-1", "the words");
    let elsewhere = asking("provider-1", "/token");
    assert_eq!(
        routed.provider(&elsewhere).map(|a| (a.id, a.status)),
        Some(("provider-1".to_owned(), 204))
    );
    assert_eq!(
        routed.model(&elsewhere).map(|a| (a.id, a.status)),
        Some(("provider-1".to_owned(), 201))
    );
    assert_eq!(
        routed.browser(&crate::browser::Job {
            actions: Vec::new()
        }),
        Some(vec![serde_json::json!("looked")])
    );
    assert_eq!(
        routed.model_address().as_deref(),
        Some("http://sv-1-model:9100")
    );
    // Neither the provider nor the test model is the app, so neither request is one this route sent to it.
    assert!(routed.sent.is_empty(), "{:?}", routed.sent);
    assert_eq!(
        kept.also,
        [
            "mail a@example.test 2",
            "now",
            "wait 3",
            "say waiting",
            // Kept beside the answer to the request with this id, so under the id that request goes out with.
            "prompt ask-1-route-2 the words",
            "provider provider-1",
            "model provider-1",
            "browser 0",
            "model_address",
        ]
    );
    assert!(kept.sent.is_empty(), "{:?}", kept.sent);
}

#[test]
fn only_an_end_a_later_route_added_is_taken_off_an_id() {
    for (id, written) in [
        ("upload-oversized-route-2", "upload-oversized"),
        ("upload-oversized-page-route-12", "upload-oversized-page"),
        ("upload-code-1-route-3", "upload-code-1"),
        ("a-route-2-route-3", "a-route-2"),
        // Not one: no number, more than a number, or nothing a route adds.
        ("upload-oversized", "upload-oversized"),
        ("upload-code-1", "upload-code-1"),
        ("upload-route-", "upload-route-"),
        ("upload-route-2b", "upload-route-2b"),
        ("upload-route-2-2", "upload-route-2-2"),
    ] {
        assert_eq!(without_route(id), written, "{id}");
    }
    assert_eq!(route_suffix(0), "");
    assert_eq!(route_suffix(1), "-route-2");
    // What a crash is matched by: the lists name requests as the checks write them.
    let one_of = super::super::one_of;
    assert!(one_of("upload-oversized-route-2", &["upload-oversized"]));
    assert!(one_of(
        "upload-oversized-page-route-2",
        &["upload-oversized"]
    ));
    assert!(one_of("upload-archive-zip-route-2", &["upload-archive-"]));
    assert!(!one_of("upload-mismatched-route-2", &["upload-oversized"]));
    assert!(!one_of("upload-oversized-2", &["upload-oversized"]));
}

/// The stand-in app, noting each request as (id, path) and answering 500 to the one whose id is `crash`.
struct Watched {
    app: FakeApp,
    crash: Option<&'static str>,
    sent: Vec<(String, String)>,
}

impl Http for Watched {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        self.sent.push((r.id.clone(), r.path.clone()));
        if self.crash == Some(r.id.as_str()) {
            return Some(ProbeResponse {
                id: r.id.clone(),
                status: 500,
                headers: Vec::new(),
                body: "Internal Server Error".into(),
            });
        }
        self.app.send(r)
    }
    fn send_together(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        for r in rs {
            self.sent.push((r.id.clone(), r.path.clone()));
        }
        self.app.send_together(rs)
    }
    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.app.mail(to, at_least)
    }
    fn now(&mut self) -> u64 {
        self.app.now()
    }
    fn wait(&mut self, seconds: u64) {
        self.app.wait(seconds);
    }
}

const FIRST: &str = "/upload";
/// The same route to the stand-in app, which reads a path without its query, and a second one to the suite.
const SECOND: &str = "/upload?album=2";

/// The whole suite against the stand-in app with two upload routes.
fn run_two_routes(flaws: Flaws, crash: Option<&'static str>) -> (Outcome, Vec<(String, String)>) {
    let mut users = users();
    let first = UploadSection {
        path: FIRST.into(),
        field: "file".into(),
        form: [("csrf_token".to_owned(), "{csrf}".to_owned())].into(),
        serves_at: Some("/files/{name}".into()),
        max_bytes: Some(UPLOAD_LIMIT as u64),
        ..Default::default()
    };
    users.upload = vec![
        first.clone(),
        UploadSection {
            path: SECOND.into(),
            ..first
        },
    ];
    let acc = accounts();
    let mut app = FakeApp::new(flaws);
    for (account, admin) in [(&acc.a, false), (&acc.b, false)] {
        app.users
            .insert(account.user.clone(), (account.password.clone(), admin));
    }
    let admin = acc.admin.clone().expect("the test accounts have an admin");
    app.users.insert(admin.user, (admin.password, true));
    let mut http = Watched {
        app,
        crash,
        sent: Vec::new(),
    };
    let out = super::super::run_within(
        &mut http,
        &users,
        &acc,
        true,
        super::super::Terms {
            policy: &Default::default(),
            slow: false,
            level: 2,
            public_keys: &[],
        },
        &std::cell::Cell::new(0),
        None,
    );
    (out, http.sent)
}

#[test]
fn in_a_whole_run_each_routes_finding_points_at_a_request_sent_to_that_route() {
    let (out, sent) = run_two_routes(
        Flaws {
            oversized_upload_ok: true,
            ..Default::default()
        },
        None,
    );
    let found: Vec<&Finding> = out
        .findings
        .iter()
        .filter(|f| f.rule_id == OVERSIZED_FILE.rule_id)
        .collect();
    assert_eq!(
        found.len(),
        2,
        "the setup: both routes took the file: {:#?}",
        out.findings
    );
    for (finding, path) in found.iter().zip([FIRST, SECOND]) {
        assert!(
            finding.title.contains("at the upload route"),
            "{}",
            finding.title
        );
        assert!(!finding.evidence.is_empty(), "{finding:#?}");
        for id in &finding.evidence {
            let to: Vec<&str> = sent
                .iter()
                .filter(|(sent_id, _)| sent_id == id)
                .map(|(_, to)| to.as_str())
                .collect();
            assert_eq!(to, [path], "`{id}`, which \"{}\" points at", finding.title);
        }
    }
    // And no id at all went to both routes.
    let ids_to = |path: &str| -> BTreeSet<&str> {
        sent.iter()
            .filter(|(_, to)| to == path)
            .map(|(id, _)| id.as_str())
            .collect()
    };
    let (first, second) = (ids_to(FIRST), ids_to(SECOND));
    assert!(
        first.len() > 3 && second.len() == first.len(),
        "{first:?}\n{second:?}"
    );
    assert!(
        first.is_disjoint(&second),
        "{:?}",
        first.intersection(&second)
    );
    assert!(
        second.iter().all(|id| id.ends_with("-route-2")),
        "{second:?}"
    );
    assert!(first.iter().all(|id| without_route(id) == *id), "{first:?}");
}

#[test]
fn a_crash_on_the_second_routes_request_still_withholds_the_credit() {
    let credited = |o: &Outcome| {
        o.verified
            .iter()
            .any(|v| v.check_id == OVERSIZED_FILE.rule_id)
    };
    let (whole, sent) = run_two_routes(Flaws::default(), None);
    assert!(
        credited(&whole),
        "the setup: with no crash both routes refuse, and it is credited: {:#?}",
        whole.not_assessed
    );
    assert!(
        sent.iter()
            .any(|(id, to)| id == "upload-oversized-route-2" && to == SECOND),
        "the setup: the request to crash is sent: {sent:?}"
    );
    let (out, _) = run_two_routes(Flaws::default(), Some("upload-oversized-route-2"));
    assert!(!credited(&out), "{:#?}", out.verified);
    assert!(
        out.not_assessed
            .iter()
            .any(|(ids, why)| ids.contains("V5.2.1")
                && why.contains("crashed or did not answer")
                && why.contains("upload-oversized-route-2 (500)")),
        "{:#?}",
        out.not_assessed
    );
}
