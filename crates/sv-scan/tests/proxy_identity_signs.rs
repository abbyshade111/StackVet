//! The signs in the code that an app keeps passwords or sign-in sessions of its own, read against the two lines of
//! stackvet.toml that say a proxy in front of it signs people in (backlog 0823, ADR-171). Finding one is a yes;
//! finding none is no answer.

use std::path::PathBuf;
use sv_frameworks::Condition;
use sv_scan::{Answer, Evidence, ScanReport, Signatures, scan};

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

fn scan_files(name: &str, files: &[(&str, &str)]) -> ScanReport {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-proxy-signs-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    for (path, contents) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let sigs = Signatures::load_all(&[
        &data("tech-signatures.json"),
        &data("claim-corroborators.json"),
    ])
    .expect("signatures load");
    let report = scan(&dir, &sigs).expect("scan");
    std::fs::remove_dir_all(&dir).ok();
    assert!(report.files_read > 0, "the setup was read");
    report
}

fn answer(report: &ScanReport, condition: Condition) -> &Answer {
    report
        .answers
        .iter()
        .find(|a| a.condition == condition)
        .expect("condition answered")
}

/// An app that reads who is asking from the proxy's header and keeps nothing else.
const HEADER_ONLY: &str = "from flask import Flask, request, abort\n\napp = Flask(__name__)\n\n\
    def who():\n    login = request.headers.get('Tailscale-User-Login')\n    if not login:\n        abort(401)\n    \
    return login\n\n@app.get('/')\ndef index():\n    return 'hello ' + who()\n";

#[test]
fn an_app_that_only_reads_the_header_shows_neither_and_that_is_no_answer() {
    let report = scan_files(
        "honest",
        &[
            ("app.py", HEADER_ONLY),
            ("requirements.txt", "flask==3.0.3\n"),
        ],
    );
    for condition in [Condition::Passwords, Condition::Sessions] {
        let found = answer(&report, condition);
        assert_eq!(found.value, None, "{found:?}");
        assert!(
            matches!(found.evidence, Evidence::NotFoundButNotDecisive { .. }),
            "{found:?}"
        );
    }
}

#[test]
fn each_way_of_keeping_a_password_is_seen() {
    for (name, files) in [
        (
            "checks",
            vec![(
                "app.py",
                "from werkzeug.security import check_password_hash\n\ndef ok(stored, given):\n    \
                 return check_password_hash(stored, given)\n",
            )],
        ),
        (
            "field",
            vec![
                ("app.py", HEADER_ONLY),
                (
                    "templates/login.html",
                    "<form method=\"post\"><input name=\"user\"><input name=\"pw\" type=\"password\"></form>\n",
                ),
            ],
        ),
        (
            "package",
            vec![
                (
                    "server.js",
                    "const express = require('express');\nconst bcrypt = require('bcrypt');\n",
                ),
                (
                    "package.json",
                    "{\"name\":\"a\",\"version\":\"1.0.0\",\"dependencies\":{\"bcrypt\":\"5.1.1\",\"express\":\"4.19.2\"}}\n",
                ),
            ],
        ),
        (
            "php",
            vec![(
                "login.php",
                "<?php\nif (password_verify($_POST['p'], $hash)) { echo 'in'; }\n",
            )],
        ),
    ] {
        let report = scan_files(name, &files);
        let found = answer(&report, Condition::Passwords);
        assert_eq!(found.value, Some(true), "{name}: {found:?}");
    }
}

#[test]
fn each_way_of_keeping_a_session_is_seen() {
    for (name, files) in [
        (
            "flask",
            vec![(
                "app.py",
                "from flask import Flask, session\n\napp = Flask(__name__)\n\n@app.get('/')\ndef index():\n    \
                 session['user'] = 'a'\n    return 'ok'\n",
            )],
        ),
        (
            "express",
            vec![
                (
                    "server.js",
                    "const session = require('express-session');\napp.use(session({}));\n",
                ),
                (
                    "package.json",
                    "{\"name\":\"a\",\"version\":\"1.0.0\",\"dependencies\":{\"express-session\":\"1.18.0\"}}\n",
                ),
            ],
        ),
        (
            "go",
            vec![
                (
                    "main.go",
                    "package main\n\nimport \"github.com/gorilla/sessions\"\n\nvar store = sessions.NewCookieStore([]byte(k))\n",
                ),
                (
                    "go.mod",
                    "module example.com/app\n\ngo 1.22\n\nrequire github.com/gorilla/sessions v1.2.2\n",
                ),
            ],
        ),
    ] {
        let report = scan_files(name, &files);
        let found = answer(&report, Condition::Sessions);
        assert_eq!(found.value, Some(true), "{name}: {found:?}");
        // A session is not a password: the one sign does not answer for the other.
        assert_eq!(answer(&report, Condition::Passwords).value, None, "{name}");
    }
}
