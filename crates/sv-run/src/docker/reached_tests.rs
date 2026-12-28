//! What the running app was asked and answered is written down at every way of asking it, and nothing else is (backlog
//! 0887; ADR-173). The `docker` here runs the scripts that would run behind the fence on this computer, with an `nc` that
//! answers for the app, so they are the real ones and no container is needed.

use super::*;
use sv_check::browser::{Action, Job};
use sv_check::probes::ProbeRequest;
use sv_check::signed_in::Http;

/// A backend whose `docker` runs what follows the image, or answers for the browser's driver.
fn backend(test: &str) -> DockerBackend {
    let dir = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-reached-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    // `/gone` gets no answer; anything else a page.
    sv_check::test_support::executable(
        &dir.join("nc"),
        "#!/bin/sh\n\
         while [ \"$1\" != -e ]; do shift; done; shift\n\
         asked=$(\"$@\" 2>/dev/null </dev/null)\n\
         case \"$asked\" in *' /gone '*) exit 1;; esac\n\
         printf 'HTTP/1.1 201 Created\\r\\nContent-Length: 2\\r\\n\\r\\nhi' >&2\n",
    );
    let docker = dir.join("docker");
    sv_check::test_support::executable(
        &docker,
        "#!/bin/sh\n\
         case \"$*\" in *SV_JOB=*) echo '[{\"status\":200,\"path\":\"/seen\"}]'; exit 0;; esac\n\
         while [ $# -gt 0 ] && [ \"$1\" != sh ]; do shift; done\n\
         PATH=\"$(dirname \"$0\"):$PATH\"; export PATH\n\
         exec \"$@\"\n",
    );
    DockerBackend {
        binary: docker.to_string_lossy().into_owned(),
        ..DockerBackend::new()
    }
}

fn request(method: &str, path: &str) -> ProbeRequest {
    ProbeRequest {
        id: format!("{method}{path}"),
        method: method.to_owned(),
        path: path.to_owned(),
        headers: Vec::new(),
        body: None,
    }
}

#[test]
fn every_way_of_asking_the_app_writes_down_what_it_answered() {
    let backend = backend("ways");
    let via = Via::FreshContainer("net");
    let mut http = DockerHttp {
        backend: &backend,
        via: &via,
        app: "app",
        port: 8080,
        mail: None,
        provider: Some("provider"),
        browser: Some("browser"),
        model: Some("model"),
        on_step: None,
    };
    let status = |r: Option<sv_check::probes::ProbeResponse>| r.map(|r| r.status);
    assert_eq!(status(http.send(&request("GET", "/one"))), Some(201));
    assert_eq!(status(http.send(&request("GET", "/gone"))), None);
    let two = [request("POST", "/two"), request("GET", "/gone")];
    let three = [request("PUT", "/three"), request("GET", "/three")];
    let together = http.send_together(&two).expect("sent together");
    let statuses: Vec<_> = together.into_iter().map(status).collect();
    assert_eq!(statuses, [Some(201), None]);
    let in_turn = http.send_in_turn(&three).expect("sent in turn");
    let statuses: Vec<_> = in_turn.into_iter().map(status).collect();
    assert_eq!(statuses, [Some(201), Some(201)]);
    let page = Job {
        actions: vec![Action::Goto("/seen".to_owned())],
    };
    assert_eq!(http.browser(&page).map(|a| a.len()), Some(1));
    // Asked of the stand-ins and not of the app.
    assert_eq!(
        status(http.provider(&request("GET", "/provider"))),
        Some(201)
    );
    assert_eq!(status(http.model(&request("GET", "/model"))), Some(201));

    let reached: Vec<String> = backend
        .take_reached()
        .into_iter()
        .map(|r| format!("{} {} {}", r.method, r.path, r.status))
        .collect();
    assert_eq!(
        reached,
        [
            "GET /one 201",
            "GET /seen 200",
            "GET /three 201",
            "POST /two 201",
            "PUT /three 201"
        ]
    );
    assert!(backend.take_reached().is_empty(), "taken once");
}

#[test]
fn the_routes_nothing_asked_about_are_asked_for_after_everything_that_is_judged() {
    // Read from the source, as `level_tests` reads its own: a run is a Docker run, which a test without Docker cannot
    // reach. A route nobody named may stop the app, so the app's own tests and each thing kept of the run come first.
    let source = include_str!("../docker.rs");
    let at = |what: &str| {
        let mut found = source.match_indices(what);
        let first = found
            .next()
            .unwrap_or_else(|| panic!("`{what}` is there"))
            .0;
        assert!(found.next().is_none(), "`{what}` is there once");
        first
    };
    let asked = at("sv_check::unasked_routes::ask(");
    for before in [
        "} = sv_check::script::run(",
        "let resources = self.resource_readings(&app);",
        "let tests = plan.test.as_ref()",
        "let short_answers_log = if short_answers.is_empty()",
        "let sidecar_lost = self.sidecar_lost();",
        "let reached = self.take_reached();",
    ] {
        assert!(at(before) < asked, "`{before}` comes first");
    }
    assert!(
        asked < at("for left in guard.finish()"),
        "while the app is there"
    );
}
