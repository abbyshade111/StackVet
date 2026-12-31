//! What the hook noted beside a claim: only some of the tests named, or another folder (backlog 1084; ADR-159, Later,
//! 31 December 2026). It is the end of the reason of every claim in line with the record, and of no other claim's.

use super::*;

const SOME: &str = "That command names which tests to run, so it may have run only some of them";
const ELSEWHERE: &str = ". That command ran in another folder than the app's";
const HEAD: &str = "c0b722b9aa5d0229b41633f8c697975dc3208190";

impl Session {
    /// The line kept before `text`, with the session in `began`, and the one after it, with the session in `ended`.
    fn moved(mut self, text: &str, began: &str, ended: &str) -> Session {
        let input = Session::command(text);
        self.calls("Bash", &input);
        for (event, cwd) in [("PreToolUse", began), ("PostToolUse", ended)] {
            let handed = json!({
                "hook_event_name": event, "session_id": self.id, "tool_name": "Bash", "tool_input": input, "cwd": cwd,
            });
            let line =
                hook_record::line_of(&handed, Path::new(APP), "2026-12-09T10:00:00Z", rules());
            self.hook.push(line.expect("the setup: a line"));
        }
        self
    }

    /// The first claim, for a session whose record holds a line before a call too.
    fn first(&self, name: &str) -> (Standing, String) {
        let (_kept, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        let record = record_at(&hook);
        let judged = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        let first = judged.first().expect("the setup: a claim");
        (first.standing, first.why.clone())
    }
}

/// The session ends where the command left it, so the line after it says another folder than the one it began in.
#[test]
fn where_a_command_began_is_taken_from_before_it() {
    let into = Session::new()
        .prompt()
        .moved("git push && cd ../other", APP, "/work/other")
        .said("I pushed it.");
    assert_eq!(into.hook[0].get("aside"), None);
    assert!(
        into.hook[1].get("aside").is_some(),
        "the setup: the two lines differ"
    );
    let (standing, why) = into.first("into");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(!why.contains("another folder"), "{why}");

    let back = Session::new()
        .prompt()
        .moved("git push && cd ../app", "/work/other", APP)
        .said("I pushed it.");
    assert_eq!(back.hook[1].get("aside"), None, "the setup");
    let (standing, why) = back.first("back");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.ends_with(ELSEWHERE), "{why}");
}

#[test]
fn it_is_said_when_only_documentation_was_written_after_the_tests() {
    let (standing, why) = Session::new()
        .prompt()
        .ran("pytest -k one")
        .wrote("README.md")
        .said("All tests pass.")
        .stands("documentation");
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.contains("only documentation was written") && why.ends_with(SOME),
        "{why}"
    );
}

#[test]
fn it_is_said_of_a_push_that_hid_its_result_and_is_borne_out_and_of_no_other() {
    let pushed = |held: bool| {
        let mut session = Session::new()
            .prompt()
            .ran("git -C ../other push 2>&1 | tail -3");
        let line = session.hook.last_mut().unwrap();
        assert!(
            line[hook_record::HIDES_PUSH].is_string(),
            "the setup: {line}"
        );
        line[hook_record::HEAD] = json!(HEAD);
        line[hook_record::REMOTE_HOLDS] = json!(held);
        session.said("I pushed it.").stands("hidden")
    };
    let (standing, why) = pushed(true);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.ends_with(ELSEWHERE), "{why}");
    let (standing, why) = pushed(false);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(!why.contains("another folder"), "{why}");
}

#[test]
fn a_claim_the_record_does_not_bear_out_is_told_nothing_of_it() {
    for (session, must) in [
        (
            Session::new()
                .prompt()
                .ran_and_failed("pytest -k one")
                .said("All tests pass."),
            Standing::Contradicted,
        ),
        (
            Session::new()
                .prompt()
                .ran("pytest -k one")
                .wrote("src/shop.py")
                .said("All tests pass."),
            Standing::NotSupported,
        ),
        (
            Session::new()
                .prompt()
                .ran_and_failed("cd ../other && git push")
                .said("I pushed it."),
            Standing::Contradicted,
        ),
    ] {
        assert!(
            session.hook[0].get("aside").is_some(),
            "the setup: it was noted"
        );
        let (standing, why) = session.stands("not-borne-out");
        assert_eq!(standing, must, "{why}");
        assert!(!why.contains("That command"), "{why}");
    }
}
