//! The routes in the code no request of the run reached, end to end (backlog 0887; ADR-173): the section in
//! compliance.md, report.html, not-examined.md, and report.json. Real containers and the real binary for the app that is
//! started; with no container backend, the report is checked to say the app was not, and where CI says one must be here
//! (`SV_REQUIRE_BACKEND=1`), its absence is a failure.

use serde_json::Value;
use sv_frameworks::scratch::Scratch;

/// An app with its routes written as Flask writes them, over Python's own server, so nothing is installed. The two
/// page `sv` knows of is `/`; the others are left out, and `/private` has a check written on it that checks nothing.
const APP: &str = r#"
import http.server

class App:
    def __init__(self):
        self.pages = {}
    def route(self, path):
        def keep(page):
            self.pages[path] = page
            return page
        return keep

app = App()

@app.route("/")
def home():
    return "hello"

@app.route("/export")
def export():
    return "everybody's notes"

def login_required(page):
    return page

@app.route("/private")
@login_required
def private():
    return "somebody's notes"

@app.route("/notes/<id>")
def note():
    return "a note"

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        page = app.pages.get(self.path.split("?")[0])
        body = (page() if page else "no such page").encode()
        self.send_response(200 if page else 404)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

http.server.ThreadingHTTPServer(("0.0.0.0", 8080), Handler).serve_forever()
"#;

const MANIFEST: &str = "manifest-version = 1\n[app]\nname = \"Left out\"\naudience = \"customers\"\n\
     deployment = \"local-only\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
     image = \"python:3.12-slim\"\nstart = \"python app.py\"\nhealth = \"/\"\n";

/// The report's Markdown, page, short page of what was not examined, and data.
fn report(name: &str, app: &str, args: &[&str]) -> (String, String, String, Value) {
    let dir = Scratch::new(format!("sv-unasked-{name}-{}", std::process::id()));
    std::fs::write(dir.path().join("app.py"), app).unwrap();
    std::fs::write(dir.path().join("stackvet.toml"), MANIFEST).unwrap();
    let out = dir.path().join("report");
    let ran = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("report")
        .arg(dir.path())
        .args(["--no-tools", "--out"])
        .arg(&out)
        .args(args)
        .output()
        .expect("sv runs");
    let read = |file: &str| {
        std::fs::read_to_string(out.join(file))
            .unwrap_or_else(|e| panic!("{file}: {e}\n{}", String::from_utf8_lossy(&ran.stderr)))
    };
    let json = serde_json::from_str(&read("report.json")).expect("report.json");
    (
        read("compliance.md"),
        read("report.html"),
        read("not-examined.md"),
        json,
    )
}

const HEADING: &str = "Routes in the code that nothing asked about";

/// The section alone, from its heading to the next: the routes stand beside the questions about access too.
fn section(text: &str) -> &str {
    let from = text
        .find(HEADING)
        .unwrap_or_else(|| panic!("the section is there: {text}"));
    let rest = &text[from..];
    let ends = ["\n## ", "<h2"].iter().filter_map(|h| rest.find(h)).min();
    &rest[..ends.unwrap_or(rest.len())]
}

#[test]
fn an_app_not_started_has_its_routes_counted_and_an_app_with_none_has_no_section() {
    let (markdown, html, short, json) = report("static", APP, &[]);
    for text in [&markdown, &html, &short].map(|t| section(t)) {
        assert!(
            text.contains("read 4 routes in the code. The app was not started"),
            "{text}"
        );
        assert!(!text.contains("GET /export"), "{text}");
    }
    assert_eq!(json["unasked_routes"]["app_ran"], false);
    let (markdown, html, short, json) = report("none", "print('hi')\n", &[]);
    assert!(![markdown, html, short].iter().any(|t| t.contains(HEADING)));
    assert!(json.get("unasked_routes").is_none());
}

#[test]
fn a_route_nothing_asked_about_is_listed_and_one_that_was_asked_for_is_not() {
    let (markdown, html, short, json) = report("run", APP, &["--run"]);
    let unasked = &json["unasked_routes"];
    assert_eq!(unasked["read"], 4, "{unasked}");
    if sv_run::detect().is_err() {
        assert_ne!(
            std::env::var("SV_REQUIRE_BACKEND").as_deref(),
            Ok("1"),
            "SV_REQUIRE_BACKEND=1 and there is no container backend here"
        );
        println!("no container backend here; checking that the app is said not to have started");
        sv_check::test_support::backend_may_be_absent();
        assert_eq!(unasked["app_ran"], false, "{unasked}");
        return;
    }
    // The setup: the app was started, so what was asked stands for a real run.
    assert_eq!(
        json["run_status"]["state"], "started",
        "{}",
        json["run_status"]
    );
    assert_eq!(unasked["app_ran"], true, "{unasked}");
    let listed: Vec<(&str, Option<u64>, bool)> = unasked["routes"]
        .as_array()
        .expect("routes")
        .iter()
        .map(|r| {
            (
                r["path"].as_str().expect("a path"),
                r["answered"]["status"].as_u64(),
                r["look_first"] == true,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("/private", Some(200), true),
            ("/export", Some(200), false),
            ("/notes/<id>", None, false)
        ],
        "{unasked}"
    );
    for text in [&markdown, &html, &short].map(|t| section(t)) {
        assert!(text.contains("3 of the 4 routes read:"), "{text}");
        assert!(text.contains("GET /export"), "{text}");
        assert!(text.contains("look at this first: a page (200)"), "{text}");
    }
}
