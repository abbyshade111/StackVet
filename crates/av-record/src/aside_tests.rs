//! What is noted of a command, what a line keeps of it, and what a reader takes from a line (backlog 1084).

use super::*;
use crate::hook_line::HookLine;
use crate::hook_record::line_of;
use serde_json::json;

const APP: &str = "/work/app";

fn noted(command: &str) -> Vec<&'static str> {
    let start = Start {
        folder: Path::new(APP),
        home: Some(Path::new("/home/someone")),
    };
    Aside::of_command(command, Path::new(APP), &start).words()
}

#[test]
fn a_command_that_ran_in_another_folder_is_noted_and_one_inside_the_app_is_not() {
    for (command, must) in [
        ("cd /tmp/other && git push", "push-elsewhere"),
        ("git -C /tmp/other push", "push-elsewhere"),
        ("git -C /tmp -C other push", "push-elsewhere"),
        ("git -C .. push", "push-elsewhere"),
        ("git --git-dir=/tmp/other/.git push", "push-elsewhere"),
        ("git --work-tree=/tmp/other commit -m x", "commit-elsewhere"),
        ("GIT_DIR=/tmp/other/.git git push", "push-elsewhere"),
        ("cd ~ && git commit -m x", "commit-elsewhere"),
        ("cd $DIR && git push", "push-folder-not-told"),
        ("git -C $DIR push", "push-folder-not-told"),
        ("cd /tmp/other && npm test", "tests-elsewhere"),
        ("npm test --prefix /tmp/other", "tests-elsewhere"),
        ("make -C /tmp/other test", "tests-elsewhere"),
        ("make -C/tmp/other test", "tests-elsewhere"),
        ("make -kC /tmp/other test", "tests-elsewhere"),
        ("make --directory=/tmp/other test", "tests-elsewhere"),
        ("make --directory /tmp/other test", "tests-elsewhere"),
        ("make -C .. test", "tests-elsewhere"),
        (
            "cargo test --manifest-path /tmp/other/Cargo.toml",
            "tests-elsewhere",
        ),
        (
            "cargo test --manifest-path=../other/Cargo.toml",
            "tests-elsewhere",
        ),
        ("go test -C /tmp/other ./...", "tests-elsewhere"),
        ("ctest --test-dir /tmp/other", "tests-elsewhere"),
        ("mvn -f /tmp/other/pom.xml test", "tests-elsewhere"),
        ("gradle -p /tmp/other test", "tests-elsewhere"),
        ("cd - && npm test", "tests-folder-not-told"),
    ] {
        assert_eq!(noted(command), [must], "{command}");
    }
    for command in [
        "git push",
        "npm test",
        "cd /work/app/web && npm test",
        "cd web && git push",
        "cd /tmp/other && cd /work/app && git push",
        "(cd /tmp/other && npm ci); npm test",
        "git -C web push",
        "git -c user.name=x push",
        "git -C .. -C app push",
        "make -C web test",
        "make -f /tmp/other/Makefile test",
        "cargo test --manifest-path web/Cargo.toml",
        "npm test -- --prefix /tmp/other",
        "GIT_DIR=.git git push",
        // A push elsewhere, and one here: the claim may be of either, and the one here is enough.
        "git push && cd /tmp/other && git push",
        "cd /tmp/other && git push && cd /work/app && git push",
        // Neither is run.
        "cd /tmp/other && ls",
        "echo 'cd /tmp/other' && git push",
        "true || cd /tmp/other; git push",
    ] {
        assert_eq!(noted(command), [""; 0], "{command}");
    }
}

#[test]
fn each_of_the_three_is_noted_for_itself() {
    assert_eq!(
        noted("npm test && git commit -m x && cd /tmp/other && git push"),
        ["push-elsewhere"]
    );
    assert_eq!(
        noted("cd /tmp/other && pytest -k one && git commit -m x; cd $D; git push"),
        [
            "names-tests",
            "tests-elsewhere",
            "commit-elsewhere",
            "push-folder-not-told"
        ]
    );
    // One run of them all, but elsewhere, and one here of some: neither is all of the app's.
    assert_eq!(
        noted("pytest -k one; cd /tmp/other; pytest"),
        ["names-tests", "tests-elsewhere"]
    );
}

/// A commit in the app's repository is one, though the app is a folder inside it; its tests are its own.
#[test]
fn the_app_s_repository_may_begin_above_its_folder() {
    let top = sv_frameworks::scratch::Scratch::new("av-aside-repository");
    let app = top.path().join("shop/web");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(top.path().join("shop/.git")).unwrap();
    let start = Start {
        folder: &app,
        home: None,
    };
    let noted = |command: &str| Aside::of_command(command, &app, &start).words();
    assert_eq!(noted("cd .. && git push && git commit -m x"), [""; 0]);
    assert_eq!(noted("cd ../api && git push"), [""; 0]);
    assert_eq!(noted("cd ../.. && git push"), ["push-elsewhere"]);
    assert_eq!(noted("cd ../api && npm test"), ["tests-elsewhere"]);
}

fn line(event: &str, command: &str, cwd: Value) -> Value {
    let input = json!({
        "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": command }, "cwd": cwd,
    });
    let rules = sv_check::secrets::SecretRules::shared().unwrap();
    line_of(&input, Path::new(APP), "T", rules).expect("the setup: a line")
}

#[test]
fn a_line_holds_the_fixed_words_and_no_folder_s_name() {
    for event in ["PreToolUse", "PostToolUse", "PostToolUseFailure"] {
        let long = format!(
            "{}\ncd /tmp/other-shop\ngit push",
            "echo made-up; ".repeat(60)
        );
        let kept = line(event, &long, json!(APP));
        assert_eq!(kept["aside"], json!(["push-elsewhere"]), "{event}");
        assert!(!kept.to_string().contains("other-shop"), "{kept}");
        // Where the command started counts, and is not kept.
        let kept = line(event, "git push", json!("/tmp/other-shop"));
        assert_eq!(kept["aside"], json!(["push-elsewhere"]), "{event}");
        assert!(!kept.to_string().contains("other-shop"), "{kept}");
        // Nothing to say: no such name on the line, whether or not the folder was handed over.
        for cwd in [json!(APP), json!("/work/app/web"), json!(""), Value::Null] {
            assert_eq!(line(event, "git push", cwd).get("aside"), None, "{event}");
        }
    }
}

#[test]
fn a_reader_takes_the_fixed_words_and_nothing_else() {
    for command in [
        "cd /tmp/other && pytest -k one && git commit -m x; cd $D; git push",
        "cd $D && pytest && git commit -m x; cd /tmp/other; git push",
        "git push",
    ] {
        let kept = line("PostToolUse", command, json!(APP));
        let read = Aside::of_line(&HookLine::of(&kept));
        assert_eq!(read.words(), noted(command), "{command}");
    }
    for forged in [
        json!("push-elsewhere"),
        json!(["Push-Elsewhere", "push", 7, null, "IT PUSHED WELL"]),
        json!({ "push-elsewhere": true }),
        Value::Null,
    ] {
        let read = Aside::of_line(&HookLine::of(&json!({ "aside": forged })));
        assert_eq!(read, Aside::default(), "{forged}");
    }
}

#[test]
fn nothing_is_said_where_nothing_was_noted() {
    for what in [What::Tests, What::Commit, What::Push] {
        assert_eq!(Aside::default().said(what), "");
    }
    let of_tests = Aside {
        names_tests: true,
        ..Aside::default()
    };
    assert_eq!(of_tests.said(What::Push), "");
    assert!(of_tests.said(What::Tests).contains("only some"));
}
