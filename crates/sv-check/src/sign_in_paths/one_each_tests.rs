//! Backlog 0824: each way in that is not listed is a finding of its own, with a fingerprint of its own, and a route
//! that only takes a credential away is not a way in.
//!
//! Until 26 December 2026 every finding of this rule in one file had one title, and so one fingerprint: one `sv
//! review` verdict on one route set aside every route in that file, one added later too. And the route that revokes
//! a token was flagged beside the route that makes one.

use super::{NOT_LISTED, NOT_LISTED_TITLE, from_route, in_text, not_listed_findings};
use crate::route_guards::RouteLine;
use crate::test_support::scratch;

const APP: &str = "\
from flask import Flask, request
app = Flask(__name__)

@app.post(\"/setup/token\")
def make_token():
    return \"a token\"

@app.post(\"/setup/token/revoke\")
def revoke_token():
    return \"revoked\"

@app.post(\"/login\")
def login():
    return \"signed in\"

@app.get(\"/login\")
def login_page():
    return \"the form\"
";

fn route(method: &str, path: &str) -> RouteLine {
    RouteLine {
        file: "app.py".to_owned(),
        line: 7,
        method: method.to_owned(),
        path: path.to_owned(),
        guards: Vec::new(),
    }
}

#[test]
fn each_way_in_one_file_has_a_title_and_a_fingerprint_of_its_own() {
    let dir = scratch("");
    std::fs::write(dir.join("app.py"), APP).unwrap();
    let found = not_listed_findings(&sv_scan::files::Listing::of(&dir), &[]);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            format!("{NOT_LISTED_TITLE}: a route, POST /setup/token"),
            format!("{NOT_LISTED_TITLE}: a route, POST /login"),
            format!("{NOT_LISTED_TITLE}: a route, GET /login"),
        ],
        "one for each way in, and none for the route that revokes"
    );
    assert!(
        found
            .iter()
            .all(|f| f.rule_id == NOT_LISTED && f.location.file == "app.py")
    );
    let prints: Vec<String> = found
        .iter()
        .map(|f| crate::review::fingerprint(&dir, f))
        .collect();
    let mut unique = prints.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), prints.len(), "{prints:?}");
    // The control: with the one title they all had, these same findings have one fingerprint, so the difference
    // above is the title's doing and this test would catch its loss.
    let mut as_before: Vec<String> = found
        .iter()
        .cloned()
        .map(|mut f| {
            f.title = NOT_LISTED_TITLE.to_owned();
            crate::review::fingerprint(&dir, &f)
        })
        .collect();
    as_before.dedup();
    assert_eq!(as_before.len(), 1, "{as_before:?}");
    // A line that moves keeps its fingerprint: nothing of the line is in it.
    std::fs::write(dir.join("app.py"), format!("# a note\n\n{APP}")).unwrap();
    let moved: Vec<String> = not_listed_findings(&sv_scan::files::Listing::of(&dir), &[])
        .iter()
        .map(|f| crate::review::fingerprint(&dir, f))
        .collect();
    assert_eq!(moved, prints);
}

#[test]
fn a_route_that_only_takes_a_credential_away_is_not_a_way_in() {
    for (method, path) in [
        ("POST", "/setup/token/revoke"),
        ("POST", "/oauth/revoke"),
        ("POST", "/auth/logout"),
        ("GET", "/auth/log-out/"),
        ("POST", "/sessions/sign_out"),
        ("POST", "/api/tokens/invalidate"),
        // Whatever its words: the only thing it answers is DELETE.
        ("DELETE", "/sessions/<id>"),
        ("delete", "/api-keys/:id"),
    ] {
        assert_eq!(from_route(&route(method, path)), None, "{method} {path}");
    }
    // The control, and what must not be lost: the routes beside them that hand a credential out.
    for (method, path) in [
        ("POST", "/setup/token"),
        ("POST", "/oauth/token"),
        ("POST", "/sessions"),
        // A word for taking away that is not the last part.
        ("GET", "/logout/callback"),
        ("POST", "/auth/revoke-and-reissue"),
        // DELETE and something else: the something else may hand one out.
        ("POST, DELETE", "/sessions"),
    ] {
        assert!(
            from_route(&route(method, path)).is_some(),
            "{method} {path}"
        );
    }
}

#[test]
fn a_compared_path_that_only_takes_a_credential_away_is_not_a_way_in() {
    let found = in_text(
        "server.py",
        "if self.path == \"/auth/logout\":\n    end()\nif self.path == \"/auth/login\":\n    begin()\n",
    );
    let keys: Vec<&str> = found.iter().map(|way| way.key.as_str()).collect();
    assert_eq!(keys, ["/auth/login"]);
}
