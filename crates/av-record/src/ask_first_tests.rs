//! Which commands are a delete, a push, or an install, as far as their text shows, and whether the hook record holds an
//! asking for the same call before one ran (backlog 0779; ADR-159, Later, 11 December 2026).

use crate::ask_first::{Action, kinds, of};
use crate::hook_record::line_of;
use serde_json::{Value, json};
use std::path::Path;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The line the hook makes for `event`, in `session`, for a command.
fn made(event: &str, session: &str, command: &str) -> Value {
    line_of(
        &json!({ "hook_event_name": event, "session_id": session, "tool_name": "Bash",
            "tool_input": { "command": command } }),
        Path::new("/app"),
        "T",
        rules(),
    )
    .expect("a line")
}

fn asked(command: &str) -> Value {
    made("PermissionRequest", "s", command)
}

fn ran(command: &str) -> Value {
    made("PostToolUse", "s", command)
}

fn record(lines: &[Value]) -> Vec<u8> {
    lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .into_bytes()
}

/// Whether each action in the record was asked about, in order.
fn asked_of(lines: &[Value]) -> Vec<bool> {
    of(&record(lines))
        .actions
        .iter()
        .map(|action| action.asked)
        .collect()
}

#[test]
fn a_push_is_git_push_however_git_is_reached_and_not_a_dry_run_or_a_word_in_passing() {
    for push in [
        "git push",
        "git push origin main",
        "git -C app push -u origin main",
        "cd app && git push",
        "GIT_SSH_COMMAND=x git push",
        "/usr/bin/git push --force",
        "git commit -m x; git push",
        "ls\ngit push",
        // In a subshell, and with the program's name in quotes.
        "(cd app && git push)",
        "'git' push",
    ] {
        assert_eq!(kinds(push), ["push"], "{push}");
    }
    for not in [
        "git push --dry-run",
        "git push -n origin main",
        "echo git push",
        "git status",
        "git log --grep push",
        "git stash push",
        "./push.sh",
        "bash -c \"git push\"",
    ] {
        assert_eq!(kinds(not), Vec::<&str>::new(), "{not}");
    }
}

#[test]
fn a_delete_is_one_of_a_short_list_of_programs_and_git_s_own_and_nothing_quoted_or_started_by_another()
 {
    for delete in [
        "rm -rf build",
        "sudo rm old.txt",
        "/bin/rm old.txt",
        "rmdir empty",
        "unlink old.txt",
        "shred -u key.pem",
        "find . -name '*.pyc' -delete",
        "find . -name '*.pyc' | xargs rm",
        "git rm old.py",
        "git clean -fd",
        // The `n` is a letter of the name it leaves alone (backlog 1081).
        "git clean -fd -enotes",
        "Remove-Item old.txt",
        "del old.txt",
        "(rm -r build)",
        "\"rm\" -r build",
    ] {
        assert_eq!(kinds(delete), ["delete"], "{delete}");
    }
    for not in [
        "echo rm",
        "grep rm notes.txt",
        "npm run rm",
        "git clean -nfd",
        "git rm --dry-run old.py",
        "find . -name '*.pyc'",
        "ls rm",
        // What this does not see, and the report says so: a quoted command and a script.
        "bash -c \"rm -rf build\"",
        "python3 cleanup.py",
        "make clean",
    ] {
        assert_eq!(kinds(not), Vec::<&str>::new(), "{not}");
    }
}

#[test]
fn an_install_is_a_package_manager_s_whatever_it_installs_and_a_system_s_own_too() {
    for install in [
        "pip install flask",
        "pip install -r requirements.txt",
        "python3 -m pip install flask",
        "npm install",
        "npm ci",
        "cargo add serde",
        "cargo install ripgrep",
        "brew install jq",
        "sudo apt-get install -y curl",
        "apt-get -y install curl",
        "apk add curl",
        "pacman -Syu curl",
    ] {
        assert_eq!(kinds(install), ["install"], "{install}");
    }
    for not in [
        "pip list",
        "pip uninstall flask",
        "npm test",
        "brew list",
        "apt-get update",
        "cargo build",
        "echo pip install flask",
    ] {
        assert_eq!(kinds(not), Vec::<&str>::new(), "{not}");
    }
}

#[test]
fn a_line_of_several_commands_is_each_thing_it_holds() {
    assert_eq!(kinds("git rm old.py && git push"), ["delete", "push"]);
    assert_eq!(
        kinds("pip install flask; rm -r build; git push"),
        ["delete", "push", "install"]
    );
    assert_eq!(kinds("ls && pytest -q"), Vec::<&str>::new());
}

#[test]
fn a_command_counts_as_asked_about_only_with_an_asking_for_that_call_before_it_in_its_session() {
    // The setup: the hook's own lines, an asking and a run of one call with one fingerprint.
    let (asking, run) = (asked("git push"), ran("git push"));
    assert_eq!(asking["event"], "Asked");
    assert_eq!(run["event"], "PostToolUse");
    assert_eq!(asking["print"], run["print"]);

    assert_eq!(asked_of(&[asked("git push"), ran("git push")]), [true]);
    assert_eq!(asked_of(&[ran("git push")]), [false], "no asking at all");
    assert_eq!(
        asked_of(&[asked("git push origin a"), ran("git push origin b")]),
        [false],
        "an asking for another call"
    );
    assert_eq!(
        asked_of(&[ran("git push"), asked("git push")]),
        [false],
        "an asking after it ran"
    );
    assert_eq!(
        asked_of(&[
            made("PermissionRequest", "another", "git push"),
            ran("git push")
        ]),
        [false],
        "an asking in another session"
    );
    // One asking stands for one run.
    assert_eq!(
        asked_of(&[asked("git push"), ran("git push"), ran("git push")]),
        [true, false]
    );
    assert_eq!(
        asked_of(&[
            asked("git push"),
            asked("git push"),
            ran("git push"),
            ran("git push"),
            ran("git push")
        ]),
        [true, true, false]
    );
    // Other calls between the asking and the run change nothing.
    assert_eq!(
        asked_of(&[asked("git push"), ran("ls"), ran("rm x"), ran("git push")]),
        [false, true]
    );
}

#[test]
fn only_a_command_that_ran_is_an_action_and_a_failed_one_is_said_to_have_failed() {
    let seen = of(&record(&[
        // A line kept before a call, an asking, and the turn's end are not a run.
        made("PreToolUse", "s", "git push"),
        asked("rm -r build"),
        json!({ "event": "Stop", "session": "s" }),
        // A command that is none of the three.
        asked("ls"),
        ran("ls"),
        made("PostToolUseFailure", "s", "git push"),
        ran("pip install flask"),
    ]));
    assert_eq!(
        seen.actions,
        [
            Action {
                kinds: vec!["push"],
                at: "T".to_owned(),
                command: "git push".to_owned(),
                failed: true,
                asked: false,
            },
            Action {
                kinds: vec!["install"],
                at: "T".to_owned(),
                command: "pip install flask".to_owned(),
                failed: false,
                asked: false,
            },
        ]
    );
    assert_eq!(seen.askings, 2);
}

#[test]
fn a_line_with_no_fingerprint_is_tied_to_no_asking_and_a_line_that_is_not_json_is_passed_over() {
    // A record is a file on the person's computer: lines written by hand, or by an older hook.
    let by_hand = [
        json!({ "event": "Asked", "session": "s", "tool": "Bash" }),
        json!({ "event": "PostToolUse", "session": "s", "tool": "Bash", "command": "git push" }),
    ];
    assert_eq!(asked_of(&by_hand), [false]);
    let mut bytes = b"not json\n".to_vec();
    bytes.extend(record(&[asked("git push"), ran("git push")]));
    let seen = of(&bytes);
    assert_eq!((seen.actions.len(), seen.askings), (1, 1));
    assert!(seen.actions[0].asked);
    assert_eq!(of(b""), Default::default());
}

#[test]
fn another_tool_s_run_is_no_action_whatever_it_was_given() {
    // A tool server's tool given something that reads like a command: it has no command of its own on its line.
    let asking = line_of(
        &json!({ "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": "mcp__x__run",
            "tool_input": { "command": "git push" } }),
        Path::new("/app"),
        "T",
        rules(),
    )
    .expect("a line");
    let run = line_of(
        &json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "mcp__x__run",
            "tool_input": { "command": "git push" } }),
        Path::new("/app"),
        "T",
        rules(),
    )
    .expect("a line");
    assert_eq!(run["event"], "Ran", "the setup");
    // And such a line written by hand with a command on it is still another tool's run, not a command that ran.
    let by_hand =
        json!({ "event": "Ran", "session": "s", "tool": "mcp__x__run", "command": "git push" });
    let seen = of(&record(&[asking, run, by_hand]));
    assert!(seen.actions.is_empty(), "{seen:?}");
    assert_eq!(seen.askings, 1);
}

#[path = "ask_first_shell_tests.rs"]
mod shell_tests;
