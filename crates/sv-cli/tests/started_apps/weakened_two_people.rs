//! `sv weaken` asking for pages about one record as two people, on a real app in a real container (backlog 1075; ADR-196,
//! step one): a page kept to its owner, one shared, and those made to look shared that are not. The app is Python's own
//! server, so nothing is downloaded but the image.
//!
//! With no container backend, `sv weaken` must say nothing was assessed, and that is what is checked instead.

#![cfg(unix)]

use std::path::PathBuf;

const APP: &str = r#"import functools
import http.server
import json
import os
import re
import secrets
import urllib.parse

KEPT = "/tmp/kept.json"
SESSIONS = {}


class App:
    def __init__(self):
        self.pages = {}

    def route(self, path):
        def keep(view):
            self.pages[path] = view
            return view
        return keep


app = App()


def login_required(view):
    @functools.wraps(view)
    def wrapped(user, *record):
        return view(user, *record) if user else (302, "")
    return wrapped


def kept():
    """What the setup step wrote."""
    with open(KEPT) as file:
        return json.load(file)


def page(user, words):
    """With who is asking, and a code that is new at every request."""
    return 200, f"<p>Signed in as {user}</p><input value=\"{secrets.token_hex(16)}\"><p>{words}</p>"


@app.route("/health")
def health(user):
    return 200, "ok"


@app.route("/home")
@login_required
def home(user):
    return page(user, "home")


@app.route("/note/<code>")
@login_required
def note(user, code):
    note = kept()["notes"].get(code)
    return page(user, note["text"]) if note and note["owner"] == user else (404, "")


@app.route("/note/<code>/print")
@login_required
def print_note(user, code):
    note = kept()["notes"].get(code)
    return page(user, note["text"]) if note else (404, "")


@app.route("/note/<code>/mine")
@login_required
def mine(user, code):
    if code not in kept()["notes"]:
        return 404, ""
    return page(user, [n["text"] for n in kept()["notes"].values() if n["owner"] == user])


@app.route("/note/<code>/public")
def public(user, code):
    note = kept()["notes"].get(code)
    return (200, note["text"]) if note else (404, "")


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        cookie = (self.headers.get("Cookie") or "").removeprefix("session=")
        for written, view in app.pages.items():
            fits = re.fullmatch(re.sub("<[^>]*>", "([^/]+)", written), self.path)
            if fits:
                return self.say(*view(SESSIONS.get(cookie), *fits.groups()))
        self.say(404, "")

    def do_POST(self):
        sent = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode()
        form = dict(urllib.parse.parse_qsl(sent))
        user = form.get("email")
        if self.path != "/login" or kept()["people"].get(user) != form.get("password"):
            return self.say(200, "Try again")
        session = secrets.token_hex(16)
        SESSIONS[session] = user
        self.say(200, "", ("Set-Cookie", "session=" + session))

    def say(self, status, body, *headers):
        self.send_response(status)
        if status == 302:
            self.send_header("Location", "/login")
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body.encode())


if __name__ == "__main__":
    http.server.ThreadingHTTPServer(("0.0.0.0", int(os.environ["PORT"])), Handler).serve_forever()
"#;

/// Both people, and a note of the first's under a code that is new at every start.
const SEED: &str = r#"import json
import os
import uuid

code = str(uuid.uuid4())
people = {os.environ["SV_USER_" + who]: os.environ["SV_PASSWORD_" + who] for who in "AB"}
notes = {code: {"owner": os.environ["SV_USER_A"], "text": "it rained"}}
with open("/tmp/kept.json", "w") as kept:
    json.dump({"people": people, "notes": notes}, kept)
print("NOTE=" + code)
"#;

const TESTS: &str = "printf 'TAP version 13\\\\n1..1\\\\nok 1 - a\\\\n' > /sv-reports/results.tap";

fn app() -> (PathBuf, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-weakened-two-people-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), APP).unwrap();
    std::fs::write(app.join("seed.py"), SEED).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        format!(
            "manifest-version = 1\n[app]\nname = \"Two people\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
             image = \"python:3.12-slim\"\nstart = \"python app.py\"\nhealth = \"/health\"\n\
             test = \"{TESTS}\"\ntest-report = \"results.tap\"\n\
             env = {{ PYTHONDONTWRITEBYTECODE = \"1\" }}\nrecords = [\"/note/{{seed:NOTE}}\"]\n\
             [stack.run.users]\nseed = \"python seed.py\"\nprivate = [\"/home\"]\n\
             login = {{ path = \"/login\", form = {{ email = \"{{user}}\", password = \"{{password}}\" }} }}\n"
        ),
    )
    .unwrap();
    sv_run::test_support::assert_reaches_containers(&app);
    (dir, app)
}

#[test]
fn a_second_person_is_asked_about_only_where_they_are_shown_the_same_record() {
    let (dir, app) = app();
    let weaken = || {
        let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .arg("weaken")
            .arg(&app)
            .args(["--most", "1"])
            .env("XDG_STATE_HOME", dir.join("state"))
            .output()
            .expect("sv runs");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        let all = format!("{said}\n{}", String::from_utf8_lossy(&out.stderr));
        (out.status.code(), said, all)
    };
    let (status, said, all) = weaken();
    if sv_run::detect().is_err() {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert_eq!(status, Some(2), "{all}");
        assert!(said.contains("Not assessed"), "{all}");
        std::fs::remove_dir_all(&dir).ok();
        return;
    }
    println!("container backend present; asking as two people for real");
    assert!(
        said.contains(
            "A second person could open 1 page too, and was shown what its owner is shown:\n    /note/<code>/print\n  Is it \
             meant to be shared?"
        ),
        "{all}"
    );
    for line in [
        "The second person was turned away, and the owner was not: /note/<code>.",
        "was not the same page as its owner is shown: /note/<code>/mine.",
        "Opened for somebody not signed in too, so sv did not compare the two people: /note/<code>/public.",
    ] {
        assert!(said.contains(line), "{line}: {all}");
    }
    assert!(
        !said.contains("it rained") && !said.contains("example.test"),
        "{all}"
    );
    // The sign-in checks are tried after it, as before.
    assert!(said.contains("1 page tried:"), "{all}");

    // Made to fool it: a second person who was never made is turned away everywhere.
    std::fs::write(app.join("seed.py"), SEED.replace("in \"AB\"", "in \"A\"")).unwrap();
    let (_, said, all) = weaken();
    assert!(
        said.contains("sv could not tell: the second test user could not be signed in"),
        "{all}"
    );
    assert!(
        !said.contains("was turned away, and the owner was not"),
        "{all}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
