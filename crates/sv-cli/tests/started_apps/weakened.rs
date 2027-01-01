//! `sv weaken` on a real app in a real container (backlog 1056, ADR-190): a page its tests hold, one they do not, one that
//! crashes without its check, and one that something else guards too. And pages about one record (backlog 1089, ADR-192),
//! among them three made to look open that are not. The app is Python's own server with a decorator
//! written as Flask's is, so nothing is downloaded but the image.
//!
//! With no container backend, `sv weaken` must say nothing was assessed, and that is what is checked instead.

#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const APP: &str = r#"import functools
import http.server
import os
import re
import secrets


class App:
    def __init__(self):
        self.pages = {}

    def route(self, path):
        def keep(view):
            self.pages[path] = view
            return view
        return keep

    def answer(self, path, user):
        for written, view in self.pages.items():
            fits = re.fullmatch(re.sub("<[^>]*>", "([^/]+)", written), path)
            if fits:
                try:
                    return view(user, *fits.groups())
                except Exception:
                    return 500, ""
        return 404, ""


app = App()


def login_required(view):
    @functools.wraps(view)
    def wrapped(user, *record):
        return view(user, *record) if user else (302, "")
    return wrapped


@app.route("/health")
def health(user):
    return 200, "ok"


@app.route("/held")
@login_required
def held(user):
    return 200, "held"


@app.route("/loose")
@login_required
def loose(user):
    return 200, "loose"


@app.route("/mine")
@login_required
def mine(user):
    return 200, "for " + user["name"]


@app.route("/twice")
@login_required
def twice(user):
    return (200, "twice") if user else (403, "")


def note(code):
    """What the setup step wrote."""
    try:
        with open("/tmp/note-" + code) as kept:
            return kept.read()
    except OSError:
        return None


def not_loaded():
    """All is well by its status, on a page that is never the same twice."""
    return 200, "<input value=\"" + secrets.token_urlsafe(24) + "\"> The note could not be loaded"


@app.route("/note/<uuid:code>/edit")
@login_required
def edit_note(user, code):
    return (200, "edit " + note(code)) if note(code) else (404, "")


@app.route("/draft/<int:id>/edit")
@login_required
def edit_draft(user, id):
    return not_loaded()


@app.route("/shared/<uuid:code>")
@login_required
def shared(user, code):
    return (200, note(code)) if note(code) and user else not_loaded()


@app.route("/gone/<int:id>")
@login_required
def gone(user, id):
    return 404, ""


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        status, body = app.answer(self.path, None)
        self.send_response(status)
        if status == 302:
            self.send_header("Location", "/login")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body.encode())


if __name__ == "__main__":
    http.server.ThreadingHTTPServer(("0.0.0.0", int(os.environ["PORT"])), Handler).serve_forever()
"#;

const TESTS: &str = r#"import sys

from app import app

ann = {"name": "ann"}
results = [
    ("held sends a stranger to sign in", app.answer("/held", None)[0] == 302),
    ("loose shows a person the page", app.answer("/loose", ann)[0] == 200),
    ("mine is for the person", app.answer("/mine", ann)[1] == "for ann"),
]
with open("/sv-reports/results.tap", "w") as out:
    out.write(f"TAP version 13\n1..{len(results)}\n")
    for n, (name, ok) in enumerate(results, 1):
        out.write(f"{'ok' if ok else 'not ok'} {n} - {name}\n")
sys.exit(not all(ok for _, ok in results))
"#;

/// A note under a code that is new at every start, kept inside the container.
const SEED: &str = r#"import uuid

code = str(uuid.uuid4())
with open("/tmp/note-" + code, "w") as kept:
    kept.write("it rained")
print("NOTE=" + code)
"#;

/// In Cargo's scratch folder beside the build, which every Mac backend shares (see `killed_run.rs`), with a home of its
/// own beside it for the copies.
fn app() -> (PathBuf, PathBuf) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-weakened-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), APP).unwrap();
    std::fs::write(app.join("check_app.py"), TESTS).unwrap();
    std::fs::write(app.join("seed.py"), SEED).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Weakened\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
         image = \"python:3.12-slim\"\nstart = \"python app.py\"\nhealth = \"/health\"\n\
         test = \"python check_app.py\"\ntest-report = \"results.tap\"\n\
         env = { PYTHONDONTWRITEBYTECODE = \"1\" }\nseed = \"python seed.py\"\n\
         records = [\"/note/{seed:NOTE}\", \"/shared/{seed:NOTE}\", \"/draft/1\", \"/gone/1\"]\n",
    )
    .unwrap();
    sv_run::test_support::assert_reaches_containers(&app);
    (dir, app)
}

fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.clone(), std::fs::read(&path).unwrap()))
        .collect()
}

#[test]
fn each_page_of_a_real_app_gets_the_answer_its_tests_give() {
    let (dir, app) = app();
    let before = files(&app);
    let weaken = || {
        sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .arg("weaken")
            .arg(&app)
            .args(["--most", "20"])
            .env("XDG_STATE_HOME", dir.join("state"))
            .output()
            .expect("sv runs")
    };
    let out = weaken();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let all = format!("{said}\n{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(files(&app), before, "the app's own folder changed: {all}");
    if sv_run::detect().is_err() {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert_eq!(out.status.code(), Some(2), "{all}");
        assert!(said.contains("Not assessed"), "{all}");
        std::fs::remove_dir_all(&dir).ok();
        return;
    }
    println!("container backend present; weakening the app for real");
    assert_eq!(out.status.code(), Some(0), "{all}");
    let after = |page: &str| {
        let from = said
            .find(&format!("\n{page}: "))
            .unwrap_or_else(|| panic!("nothing about {page}: {all}"));
        let rest = &said[from + 1..];
        rest[..rest.find("\n\n").unwrap_or(rest.len())].to_owned()
    };
    let held = after("/held");
    assert!(
        held.starts_with("/held: a test failed.")
            && held.contains("anybody could open this page")
            && held.contains("\"held sends a stranger to sign in\""),
        "{all}"
    );
    let loose = after("/loose");
    assert!(
        loose.starts_with("/loose: no test noticed.")
            && loose.contains("anybody could open this page")
            && loose.contains("all 3 of your tests still passed"),
        "{all}"
    );
    let mine = after("/mine");
    assert!(
        mine.starts_with("/mine: no test noticed.") && mine.contains("this page crashed"),
        "{all}"
    );
    let twice = after("/twice");
    assert!(
        twice.starts_with("/twice: could not tell.")
            && twice.contains("Something else may guard this one too"),
        "{all}"
    );
    let note = after("/note/<uuid:code>/edit");
    assert!(
        note.contains("no test noticed.") && note.contains("anybody could open this page"),
        "{all}"
    );
    // A record that is not there, on a page that says all is well; and one that is there, which something else guards.
    for page in ["/draft/1/edit", "/shared/<uuid:code>"] {
        let nothing = after(page);
        assert!(
            nothing.contains("could not tell.")
                && nothing.contains("it read the same for a record that sv made up"),
            "{page}: {all}"
        );
    }
    let gone = after("/gone/1");
    assert!(
        gone.contains("could not tell.") && gone.contains("the app said there is no such page"),
        "{all}"
    );
    let left: Vec<_> = std::fs::read_dir(dir.join("state/stackvet/weaken"))
        .expect("the copies' folder")
        .collect();
    assert!(left.is_empty(), "a copy was left: {left:?}");

    // Made to fool it: a command that runs no test, prints that 42 passed, and leaves a report with nothing in it
    // (backlog 1097).
    let settings = app.join("stackvet.toml");
    let named = std::fs::read_to_string(&settings).unwrap();
    let empty = named.replace(
        "test = \"python check_app.py\"",
        "test = \"echo 42 passed; : > /sv-reports/results.tap\"",
    );
    assert_ne!(named, empty, "the setup: another test command");
    std::fs::write(&settings, empty).unwrap();
    let out = weaken();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(
        said.contains("names no test that passed. Either no test ran")
            && !said.contains("no test noticed"),
        "{said}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
