//! An app that is up and answers its health path with an error, or with a redirect that leads nowhere, is said to have
//! answered, and with what (backlog 1086). A Django app whose `ALLOWED_HOSTS` did not name `sv`'s address answered 400
//! to everything, and was said never to have answered. The one that really never answers is `loopback_start.rs`.
//!
//! Real containers and the real binary. With no container backend, `sv run` must say the app was not assessed, and
//! that is what is checked instead.

#![cfg(unix)]

use std::path::PathBuf;

/// Printed by the app each time it answers, so the test knows the answer was the app's.
const ANSWERED: &str = "the-app-answered";

/// An app whose health path is a script that prints `answer`, in Cargo's scratch folder (see `loopback_start.rs`).
fn app(name: &str, answer: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-health-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("cgi-bin")).unwrap();
    sv_check::test_support::executable(
        &dir.join("cgi-bin/health.sh"),
        &format!("#!/bin/sh\necho {ANSWERED} >&2\nprintf '{answer}'\n"),
    );
    std::fs::write(
        dir.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Health\"\n[stack]\nlanguages = []\n[stack.run]\n\
         image = \"busybox:1.36\"\nstart = \"httpd -f -h /app -p $PORT\"\nhealth = \"/cgi-bin/health.sh\"\n",
    )
    .unwrap();
    // The setup: the folder reaches a container, or the test says why it cannot run here (backlog 0811).
    sv_run::test_support::assert_reaches_containers(&dir);
    dir
}

/// `sv run` on an app that answers `answer`: what it printed, checked to be about an app that did answer.
fn said_of(name: &str, answer: &str) -> Option<String> {
    let app = app(name, answer);
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("run")
        .arg(&app)
        .output()
        .expect("sv runs");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stdout}\n{stderr}");
    assert!(stdout.contains("Not assessed"), "{stdout}\n{stderr}");
    if sv_run::detect().is_err() {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        return None;
    }
    println!("container backend present; running the app that answers {name} for real");
    assert!(stdout.contains(ANSWERED), "the setup: {stdout}\n{stderr}");
    assert!(
        !stdout.contains("never answered on its health path"),
        "{stdout}"
    );
    assert!(!stdout.contains("0.0.0.0"), "{stdout}");
    std::fs::remove_dir_all(&app).ok();
    Some(stdout)
}

#[test]
fn an_app_that_turns_sv_away_is_said_to_have_answered_with_400_and_where_to_look() {
    if let Some(said) = said_of(
        "400",
        "Status: 400 Bad Request\\r\\nContent-Type: text/plain\\r\\n\\r\\nno\\n",
    ) {
        assert!(
            said.contains("its health path answered with an error, 400, and never with a page"),
            "{said}"
        );
        assert!(said.contains("`ALLOWED_HOSTS`"), "{said}");
    }
}

#[test]
fn an_app_that_sends_sv_to_https_is_said_to_have_answered_with_a_redirect() {
    if let Some(said) = said_of(
        "301",
        "Status: 301 Moved Permanently\\r\\nLocation: https://app.invalid/\\r\\n\\r\\n",
    ) {
        assert!(
            said.contains("its health path answered with a redirect, 301"),
            "{said}"
        );
        assert!(said.contains("`SECURE_SSL_REDIRECT`"), "{said}");
    }
}
