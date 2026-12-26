//! An app that takes who is signed in from a trusted proxy's header says so in stackvet.toml, and is asked only about
//! what it keeps itself (backlog 0823, ADR-171). Through the program: an app that only reads the header is not asked
//! about passwords or sessions, and an app made to look like one, with a password form behind the same two lines, is
//! asked about both and told why.

use std::path::Path;
use sv_frameworks::scratch::Scratch;

const MANIFEST: &str = "manifest-version = 1\n[app]\nname = \"Header app\"\n\n[capabilities]\nauth = true\n\n\
    [stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";

const HEADER_ONLY: &str = "from flask import Flask, request, abort\n\napp = Flask(__name__)\n\n\
    def who():\n    login = request.headers.get('Tailscale-User-Login')\n    if not login:\n        abort(401)\n    \
    return login\n\n@app.get('/')\ndef index():\n    return 'hello ' + who()\n";

/// An app folder holding `manifest` and `files`, removed when the guard is dropped.
fn app(name: &str, manifest: &str, files: &[(&str, &str)]) -> Scratch {
    let guard = Scratch::new(format!("sv-proxy-identity-{name}-{}", std::process::id()));
    let root = guard.path();
    std::fs::write(root.join("stackvet.toml"), manifest).unwrap();
    std::fs::write(root.join("requirements.txt"), "flask==3.0.3\n").unwrap();
    for (path, contents) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    guard
}

fn sv(args: &[&str]) -> (Option<i32>, String) {
    let done = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .env_remove("SV_ADVISORY_DIR")
        .output()
        .expect("sv runs");
    (
        done.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&done.stdout),
            String::from_utf8_lossy(&done.stderr)
        ),
    )
}

/// The report `sv report` writes for the app at `root`, as JSON.
fn report_of(root: &Path) -> serde_json::Value {
    let out = root.join("out");
    let (code, said) = sv(&[
        "report",
        root.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(out.join("report.json").is_file(), "exit {code:?}: {said}");
    serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap()
}

fn excluded<'a>(report: &'a serde_json::Value, id: &str) -> Option<&'a serde_json::Value> {
    report["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
}

fn claim<'a>(report: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    report["claims"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == name)
}

fn listed(report: &serde_json::Value, id: &str) -> bool {
    report["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["id"] == id)
}

#[test]
fn an_app_that_only_reads_the_header_is_not_asked_about_passwords_or_sessions() {
    let root = app("honest", MANIFEST, &[("app.py", HEADER_ONLY)]);
    let report = report_of(root.path());
    for (id, keeps) in [
        ("V6.2.1", "no passwords of its own"),
        ("V6.4.3", "no passwords of its own"),
        ("V7.2.1", "no sign-in sessions of its own"),
        ("V7.4.1", "no sign-in sessions of its own"),
    ] {
        let gone = excluded(&report, id).unwrap_or_else(|| panic!("{id} does not apply"));
        let reason = gone["reason"].as_str().unwrap();
        assert!(reason.contains(keeps), "{id}: {reason}");
        assert!(
            reason.contains("`sv` did not check the proxy"),
            "{id}: {reason}"
        );
        assert!(
            reason.contains("only the proxy being able to reach the app"),
            "{id}: {reason}"
        );
        assert_eq!(gone["rests_on"], "claim", "{id}: on the manifest's word");
        assert!(!listed(&report, id), "{id} is not among what applies");
    }
    // What such an app does have is still asked: who may see and do what, every way in, and the header itself.
    for id in ["V8.2.2", "V6.3.4", "V4.1.3"] {
        assert!(listed(&report, id), "{id} still applies");
        assert!(excluded(&report, id).is_none(), "{id}");
    }
    // Each answer is listed as taken on the manifest's word, the AI coding tool's until the owner confirms it.
    for name in ["passwords", "sessions"] {
        let line = claim(&report, name).unwrap_or_else(|| panic!("{name} is listed"));
        assert_eq!(line["claimed"], false, "{name}");
        assert_eq!(line["state"], "unverifiable", "{name}");
        assert_eq!(line["by"], "ai-tool", "{name}");
    }
}

#[test]
fn an_app_with_a_password_form_behind_the_same_two_lines_is_asked_about_both() {
    // Made to fool it: the two lines are there, and so are a sign-in form, a password check, and a session.
    let root = app(
        "fooling",
        MANIFEST,
        &[
            (
                "app.py",
                "from flask import Flask, request, session, redirect, render_template\n\
                 from werkzeug.security import check_password_hash\n\napp = Flask(__name__)\nUSERS = {}\n\n\
                 @app.post('/login')\ndef login():\n    stored = USERS.get(request.form['user'])\n    \
                 if stored and check_password_hash(stored, request.form['password']):\n        \
                 session['user'] = request.form['user']\n        return redirect('/')\n    \
                 return render_template('login.html'), 401\n",
            ),
            (
                "templates/login.html",
                "<form method=\"post\" action=\"/login\"><input name=\"user\">\
                 <input name=\"password\" type=\"password\"><button>Sign in</button></form>\n",
            ),
        ],
    );
    let report = report_of(root.path());
    for id in ["V6.2.1", "V6.4.3", "V7.2.1", "V7.4.1"] {
        assert!(excluded(&report, id).is_none(), "{id} is not taken away");
        assert!(listed(&report, id), "{id} applies");
    }
    for name in ["passwords", "sessions"] {
        let line = claim(&report, name).unwrap_or_else(|| panic!("{name} is listed"));
        assert_eq!(line["state"], "contradicted", "{name}");
        assert_eq!(line["found_in_code"], true, "{name}");
    }
    // And the person is told which line of the code said so.
    let (code, said) = sv(&["scope", root.path().to_str().unwrap()]);
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains(
            "stackvet.toml says passwords is not used, but `check_password_hash` appears in app.py"
        ),
        "{said}"
    );
    assert!(
        said.contains("stackvet.toml says sessions is not used, but `session[` appears in app.py"),
        "{said}"
    );
}

#[test]
fn a_password_field_alone_is_enough_to_keep_the_password_requirements() {
    // Made to fool it a second way: no password check a sign is written for, only the form a person types one into.
    let root = app(
        "field",
        MANIFEST,
        &[
            ("app.py", HEADER_ONLY),
            (
                "templates/login.html",
                "<form method=\"post\"><input name=\"u\"><input name=\"p\" type=\"password\"></form>\n",
            ),
        ],
    );
    let report = report_of(root.path());
    assert!(excluded(&report, "V6.2.1").is_none());
    assert!(listed(&report, "V6.2.1"));
    assert_eq!(
        claim(&report, "passwords").unwrap()["state"],
        "contradicted"
    );
    // The sessions answer is its own, and nothing here shows a session.
    assert!(excluded(&report, "V7.2.1").is_some());
}

#[test]
fn an_app_that_writes_neither_line_is_asked_what_it_always_was() {
    // The same code with its own sign-in said: nothing about a proxy is listed, and every one applies.
    let own =
        "manifest-version = 1\n[app]\nname = \"Own sign-in\"\n\n[capabilities]\nauth = true\n";
    let root = app("own", own, &[("app.py", HEADER_ONLY)]);
    let report = report_of(root.path());
    for id in ["V6.2.1", "V6.4.3", "V7.2.1", "V7.4.1"] {
        assert!(listed(&report, id), "{id} applies");
        assert!(excluded(&report, id).is_none(), "{id}");
    }
    for name in ["passwords", "sessions"] {
        assert!(
            claim(&report, name).is_none(),
            "{name} is no answer of this app's"
        );
    }

    // And with no sign-in, the reason is that, with nothing about a proxy.
    let none =
        "manifest-version = 1\n[app]\nname = \"No sign-in\"\n\n[capabilities]\nauth = false\n";
    let root = app("none", none, &[("app.py", "print('hello')\n")]);
    let report = report_of(root.path());
    let reason = excluded(&report, "V6.2.1").expect("V6.2.1 does not apply")["reason"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(reason.contains("no sign-in"), "{reason}");
    assert!(!reason.contains("proxy"), "{reason}");
}

#[test]
fn lines_that_cannot_be_used_stop_every_command_with_what_to_write() {
    let half =
        "manifest-version = 1\n[app]\nname = \"Half\"\n\n[stack.auth]\nvia = \"proxy-header\"\n";
    let root = app("half", half, &[("app.py", HEADER_ONLY)]);
    let out = root.path().join("out");
    for args in [
        vec!["scope", root.path().to_str().unwrap()],
        vec![
            "report",
            root.path().to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ],
    ] {
        let (code, said) = sv(&args);
        assert_eq!(code, Some(3), "{args:?}: {said}");
        assert!(said.contains("without `header`"), "{args:?}: {said}");
        assert!(said.contains("Tailscale-User-Login"), "{args:?}: {said}");
    }
    assert!(
        !out.join("report.json").exists(),
        "no report from a file not read"
    );
}
