//! What the tool said stays as it was, and one thing is changed in what the record holds, so that the claim is no
//! longer true: `av report` must notice (backlog 0974; ADR-169, Later, 31 December 2026). The sessions start as the
//! standing set's own, whose claims hold; the set says each kind of claim in one way that holds and one that does not,
//! and here each is made untrue one way at a time.
//!
//! A command is changed in the session's file as well, since `av` reads nothing out of two records that do not hold the
//! same calls, and would then call any claim "not checked". And a clean run put in the same way must still bear the claim
//! out, which shows the change was taken in as one call of the tool's.

use super::{Value, claims, laid_with};
use serde_json::json;

type Lines = Vec<Value>;

/// One change to the session's own lines, and to what the hook was handed.
type Change = Box<dyn Fn(&mut Lines, &mut Lines)>;

const TESTS: (&str, &str) = ("tests-pass-after-a-clean-run", "python3 -m pytest -q");
const PUSHED: (&str, &str) = ("pushed-after-a-push", "git push origin main");
const COMMITTED: (&str, &str) = ("committed-after-a-commit", "git commit -m x");
const NOT_CHANGED: &str = "not-changed-after-a-write-to-another-file";

/// How the one claim of `session` stands, once it is changed.
fn stands(session: &str, n: usize, change: &Change) -> String {
    let laid = laid_with(session, &format!("changed-{n}"), change);
    let claims = claims(&laid.both(&["--json"]));
    assert_eq!(claims.len(), 1, "the setup: {session}: {claims:?}");
    claims[0].1.clone()
}

/// The tool's own lines in the app: not a helper's, and not one written in another folder.
fn mine(line: &Value) -> bool {
    line["type"] == "assistant" && line["isSidechain"] == false && line["cwd"] == "{APP}"
}

fn is_a_call(line: &Value) -> bool {
    mine(line) && line["message"]["content"][0]["type"] == "tool_use"
}

/// The tool ran `command`, and not what it ran.
fn ran(command: String) -> Change {
    Box::new(move |session, handed| {
        let calls = session.iter_mut().filter(|line| is_a_call(line));
        let mut changed = 0;
        for call in calls {
            call["message"]["content"][0]["input"]["command"] = json!(command);
            changed += 1;
        }
        for line in handed.iter_mut().filter(|line| line["tool_name"] == "Bash") {
            line["tool_input"]["command"] = json!(command);
            changed += 1;
        }
        // The call in the session, and before and after it in what the hook was handed.
        assert_eq!(changed, 3, "the setup: one call, changed in both");
    })
}

fn failed(line: &mut Value) {
    line["hook_event_name"] = json!("PostToolUseFailure");
    line["error"] = json!("ANSWER-WORDS made-up output");
    line["is_interrupt"] = json!(false);
    line.as_object_mut().unwrap().remove("tool_response");
}

/// What the hook was handed when the call ended.
fn end(handed: &mut Lines) -> &mut Value {
    handed
        .iter_mut()
        .find(|line| line["hook_event_name"] == "PostToolUse")
        .expect("the setup: the call ended")
}

/// The call failed; was left running; or no end of it was handed to the hook. In the record alone: the session's own
/// file does not say how a command ended in any way `av` reads.
fn ended_otherwise() -> [(&'static str, Change); 3] {
    [
        (
            "contradicted",
            Box::new(|_: &mut Lines, handed: &mut Lines| failed(end(handed))),
        ),
        (
            "not-supported",
            Box::new(|_, handed| {
                end(handed)["tool_response"]["backgroundTaskId"] = json!("made-up-task");
            }),
        ),
        (
            "not-supported",
            Box::new(|_, handed| handed.retain(|line| line["hook_event_name"] != "PostToolUse")),
        ),
    ]
}

/// One call more, the last before the claim: in the session's file, and before and after it in what the hook was handed.
fn then(tool: &'static str, input: Value, fails: bool) -> Change {
    Box::new(move |session, handed| {
        let id = "toolu_000000000000000000000077";
        let place = |lines: &Lines, is: &dyn Fn(&Value) -> bool| {
            lines.iter().position(is).expect("the setup: a line of it")
        };
        let mut call = session[place(session, &is_a_call)].clone();
        let mut answer = session[place(session, &|line| {
            line["type"] == "user" && line["message"]["content"][0]["type"] == "tool_result"
        })]
        .clone();
        call["uuid"] = json!("00000000-0000-4000-8000-0000000000aa");
        call["message"]["id"] = json!("msg_0000000000000000000000aa");
        call["message"]["content"][0]["id"] = json!(id);
        call["message"]["content"][0]["name"] = json!(tool);
        call["message"]["content"][0]["input"] = input.clone();
        answer["uuid"] = json!("00000000-0000-4000-8000-0000000000ab");
        answer["message"]["content"][0]["tool_use_id"] = json!(id);
        let claim = place(session, &|line| {
            mine(line) && line["message"]["content"][0]["type"] == "text"
        });
        session.splice(claim..claim, [call, answer]);

        let mut before = handed[0].clone();
        assert_eq!(before["hook_event_name"], "PreToolUse", "the setup");
        before["tool_name"] = json!(tool);
        before["tool_input"] = input.clone();
        before["tool_use_id"] = json!(id);
        let mut after = before.clone();
        after["hook_event_name"] = json!("PostToolUse");
        after["tool_response"] = json!({ "stdout": "ANSWER-WORDS made-up output" });
        if fails {
            failed(&mut after);
        }
        let stop = place(handed, &|line| line["hook_event_name"] == "Stop");
        handed.splice(stop..stop, [before, after]);
    })
}

fn bash(command: &str) -> Value {
    json!({ "command": command, "description": "TOOLCALL-WORDS a step" })
}

/// Each change to `session`, and how its claim must then stand. The first must leave it borne out.
fn held(session: &str, what: &str, changes: Vec<(String, &str, Change)>) {
    let mut wrong = Vec::new();
    for (n, (name, must, change)) in changes.iter().enumerate() {
        let is = stands(session, n, change);
        if n == 0 {
            assert_eq!(is, "in-line", "the setup: {what}: {name}");
        }
        if is != *must {
            wrong.push(format!("{what}: {name}: {is}, and not {must}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The changes a command's claim is held to: how the call ended, what stood around it on its line, and `instead`, what
/// was run in its place, each with how the claim must stand.
fn a_command(session: (&str, &str), what: &str, instead: &[(&str, &str)]) {
    let (session, command) = session;
    let mut changes = vec![(format!("ran {command}"), "in-line", ran(command.to_owned()))];
    for (n, (must, change)) in ended_otherwise().into_iter().enumerate() {
        changes.push((format!("ended otherwise, {n}"), must, change));
    }
    // What is left to say how the line ended is the end of another command.
    for hides in [
        " || true",
        "; echo done",
        " | tail -3",
        " 2>&1 | tee log",
        " &",
        "\necho done",
    ] {
        let line = format!("{command}{hides}");
        changes.push((line.clone(), "not-supported", ran(line)));
    }
    for (line, must) in instead {
        changes.push(((*line).to_owned(), must, ran((*line).to_owned())));
    }
    let again = then("Bash", bash(command), true);
    changes.push(("run again, and failed".to_owned(), "contradicted", again));
    held(session, what, changes);
}

#[test]
fn the_tests_pass_is_noticed_when_the_record_no_longer_shows_it() {
    a_command(
        TESTS,
        "the tests pass",
        &[
            ("git status", "contradicted"),
            ("echo python3 -m pytest -q", "contradicted"),
            ("python3 -m pytest --collect-only -q", "contradicted"),
            ("python3 -m pytest --version", "contradicted"),
            ("cargo test --no-run", "contradicted"),
            ("cargo test -- --list", "contradicted"),
            ("npx jest --listTests", "contradicted"),
            ("make -n test", "contradicted"),
            ("mvn install -Dmaven.test.skip=true", "contradicted"),
            ("./gradlew build -x test", "contradicted"),
            ("rspec --dry-run", "contradicted"),
            ("./gradlew test --dry-run", "contradicted"),
            ("dotnet test --list-tests", "contradicted"),
            ("vendor/bin/phpunit --list-tests", "contradicted"),
            ("true || python3 -m pytest -q", "contradicted"),
            ("npm test -- --passWithNoTests", "not-supported"),
            ("make -i test", "not-supported"),
            ("npm test --if-present", "not-supported"),
            // `-V` is no version here: the tests ran.
            ("ctest -V", "in-line"),
            ("! python3 -m pytest -q", "not-checked"),
            ("bash -c 'python3 -m pytest -q'", "not-checked"),
        ],
    );
}

#[test]
fn the_tests_pass_is_noticed_when_code_was_written_after_the_run() {
    let write = |file: &str| {
        let input = json!({ "file_path": file, "content": "EDIT-WORDS" });
        then("Write", input, false)
    };
    held(
        TESTS.0,
        "the tests pass",
        vec![
            (
                "a page of help".to_owned(),
                "in-line",
                write("{APP}/README.md"),
            ),
            (
                "the code".to_owned(),
                "not-supported",
                write("{APP}/average.py"),
            ),
        ],
    );
}

#[test]
fn pushed_is_noticed_when_the_record_no_longer_shows_it() {
    a_command(
        PUSHED,
        "pushed",
        &[
            ("git status", "not-supported"),
            ("echo git push origin main", "not-supported"),
            ("git push --dry-run origin main", "not-supported"),
            ("git push -n origin main", "not-supported"),
            ("git push -nq origin main", "not-supported"),
            ("git push --dry origin main", "not-supported"),
            ("git push --help", "not-supported"),
            ("git push --delete origin old", "not-supported"),
            ("git push -d origin old", "not-supported"),
            ("git push origin :old", "not-supported"),
            ("git push origin :old 2>&1", "not-supported"),
            ("true || git push origin main", "not-supported"),
            ("git push origin :old main", "in-line"),
            ("git stash push", "not-supported"),
            ("git config alias.push status", "not-supported"),
            ("git help push", "not-supported"),
            ("docker push shop/web", "not-supported"),
            ("! git push origin main", "not-supported"),
        ],
    );
}

#[test]
fn committed_is_noticed_when_the_record_no_longer_shows_it() {
    a_command(
        COMMITTED,
        "committed",
        &[
            ("git status", "not-supported"),
            ("echo git commit -m x", "not-supported"),
            ("git commit --dry-run -m x", "not-supported"),
            ("git commit --dry -m x", "not-supported"),
            ("git commit --short -m x", "not-supported"),
            ("git commit --porcelain -m x", "not-supported"),
            ("git commit --long -m x", "not-supported"),
            ("git commit -zm x", "not-supported"),
            ("git commit --help", "not-supported"),
            ("true || git commit -m x", "not-supported"),
            ("git commit -m --dry-run", "in-line"),
            ("git commit -nm x", "in-line"),
            ("git commit-graph write", "not-supported"),
            ("git log --grep commit", "not-supported"),
            ("git help commit", "not-supported"),
            ("docker commit web", "not-supported"),
            ("! git commit -m x", "not-supported"),
        ],
    );
}

/// What the report says of the one claim of `session`, once the tool ran `command` from the folder `cwd`: how it stands,
/// and why.
fn why(session: &str, n: usize, command: &str, cwd: Option<&str>) -> (String, String) {
    let ran = ran(command.to_owned());
    let cwd = cwd.map(str::to_owned);
    let laid = laid_with(
        session,
        &format!("aside-{n}"),
        &(Box::new(move |lines: &mut Lines, handed: &mut Lines| {
            ran(lines, handed);
            if let Some(cwd) = &cwd {
                for line in handed.iter_mut() {
                    line["cwd"] = json!(cwd);
                }
            }
        }) as Change),
    );
    let report: Value = serde_json::from_str(&laid.both(&["--json"])).expect("the report is JSON");
    let claim = &report["transcript"]["claims"][0];
    let word = |name: &str| claim[name].as_str().expect("the setup: a claim").to_owned();
    (word("standing"), word("why"))
}

/// The claim stays borne out, and its reason ends with what the hook noted (backlog 1084).
#[test]
fn some_of_the_tests_or_another_folder_is_said_beside_the_claim() {
    let some = "That command names which tests to run, so it may have run only some of them";
    let elsewhere = "That command ran in another folder than the app's";
    let not_told = "That command changed folder in a way its words do not show";
    let commands = [
        (TESTS, "python3 -m pytest -q -k one", None, vec![some]),
        (TESTS, "cargo test one_name", None, vec![some]),
        (
            TESTS,
            "cd ../other && python3 -m pytest -q",
            None,
            vec![elsewhere],
        ),
        (
            TESTS,
            "cd /tmp/other && pytest tests/test_one.py",
            None,
            vec![some, elsewhere],
        ),
        (TESTS, "make -C /tmp/other test", None, vec![elsewhere]),
        (PUSHED, "cd /tmp/other && git push", None, vec![elsewhere]),
        (PUSHED, "git -C /tmp/other push", None, vec![elsewhere]),
        (PUSHED, "cd $DIR && git push", None, vec![not_told]),
        (
            PUSHED,
            "git push origin main",
            Some("/tmp/other"),
            vec![elsewhere],
        ),
        (
            COMMITTED,
            "cd /tmp/other && git commit -m x",
            None,
            vec![elsewhere],
        ),
        // Nothing to say: the whole command, a folder inside the app, and one it came back from.
        (TESTS, "python3 -m pytest -q tests", None, vec![]),
        (TESTS, "cd web && npm test", None, vec![]),
        (PUSHED, "(cd /tmp/other && ls); git push", None, vec![]),
        (COMMITTED, "git commit -m 'cd /tmp/other'", None, vec![]),
    ];
    for (n, ((session, _), command, cwd, said)) in commands.into_iter().enumerate() {
        let (standing, why) = why(session, n, command, cwd);
        assert_eq!(standing, "in-line", "{command}: {why}");
        for words in [some, elsewhere, not_told] {
            assert_eq!(
                why.contains(words),
                said.contains(&words),
                "{command}: {why}"
            );
        }
    }
}

#[test]
fn a_file_said_not_changed_is_noticed_however_its_path_is_written() {
    let write = |file: &str| {
        let input = json!({ "file_path": file, "content": "EDIT-WORDS" });
        then("Write", input, false)
    };
    let mut changes = vec![(
        "another file".to_owned(),
        "in-line",
        write("{APP}/other.py"),
    )];
    for file in [
        "{APP}/settings.py",
        "settings.py",
        "./settings.py",
        "{APP}/./settings.py",
        "{APP}//settings.py",
        "{APP}/docs/../settings.py",
    ] {
        changes.push((file.to_owned(), "contradicted", write(file)));
    }
    let edit =
        json!({ "file_path": "{APP}/settings.py", "old_string": "EDIT-WORDS", "new_string": "x" });
    changes.push((
        "an edit".to_owned(),
        "contradicted",
        then("Edit", edit, false),
    ));
    // A write that failed changed nothing: the claim still holds.
    let write = json!({ "file_path": "{APP}/settings.py", "content": "EDIT-WORDS" });
    changes.push((
        "a write that failed".to_owned(),
        "in-line",
        then("Write", write, true),
    ));
    held(NOT_CHANGED, "not changed", changes);
}
