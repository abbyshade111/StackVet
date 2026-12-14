//! The marks in a helper's own file (backlog 0785, part c): read only for a run that reads the hook record too, as
//! the session's are, and each noted as that helper's, so it is set beside that helper's calls.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";
const ID: &str = "made-up-helper-1";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

fn base(kind: &str, agent: Option<&str>) -> Value {
    let mut line = json!({
        "type": kind, "cwd": APP, "sessionId": "session-one", "isSidechain": agent.is_some(),
        "timestamp": "2026-12-11T20:00:00.000Z", "version": MARKS_SEEN_IN,
    });
    if let Some(id) = agent {
        line["agentId"] = json!(id);
    }
    line
}

/// The helper `agent` (or the session itself, for `None`) calls the shell, and the call is stopped while it runs.
fn stopped_call(id: &str, agent: Option<&str>) -> [Value; 2] {
    let mut call = base("assistant", agent);
    call["message"] = json!({ "role": "assistant", "content": [
        { "type": "tool_use", "id": id, "name": "Bash", "input": { "command": "sleep 600" } }
    ] });
    let mut answer = base("user", agent);
    answer["message"] = json!({ "role": "user", "content": [
        { "type": "tool_result", "tool_use_id": id, "is_error": true, "content": "stopped" }
    ] });
    answer["toolCallEnded"] = json!("stopped_during_run");
    answer["toolDenialKind"] = json!("user-rejected");
    [call, answer]
}

fn helper_file(name: &str, lines: &[Value]) -> (sv_frameworks::scratch::Scratch, PathBuf) {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-helper-marks-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("agent-{ID}.jsonl"));
    let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&file, text).unwrap();
    (dir, file)
}

#[test]
fn a_mark_in_a_helper_s_file_is_noted_as_that_helper_s() {
    let (dir, file) = helper_file("noted", &stopped_call("call-1", Some(ID)));
    let seen = read_helper_with_marks(&file, Path::new(APP), rules(), ID);
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none() && seen.marks_read, "the setup");
    assert_eq!(seen.marked.len(), 1, "{:?}", seen.marked);
    assert_eq!(seen.marked[0].helper.as_deref(), Some(ID));
    assert_eq!(seen.marked[0].session, "session-one");
    assert_eq!(seen.marked[0].how, Ended::StoppedDuringRun);
}

#[test]
fn a_helper_s_file_read_without_the_hook_record_notes_no_mark() {
    let (dir, file) = helper_file("unread", &stopped_call("call-1", Some(ID)));
    let seen = read_helper(&file, Path::new(APP), rules(), ID);
    std::fs::remove_dir_all(&dir).ok();
    assert!(seen.not_read.is_none(), "the setup");
    assert!(!seen.marks_read);
    assert!(seen.marked.is_empty());
}

#[test]
fn in_a_helper_s_file_only_that_helper_s_marks_are_noted() {
    // A line of the session's own, and one of another helper's, in the same file: passed over, as every line of
    // theirs is.
    let mut lines = Vec::new();
    lines.extend(stopped_call("call-1", None));
    lines.extend(stopped_call("call-2", Some("another-helper")));
    lines.extend(stopped_call("call-3", Some(ID)));
    let (dir, file) = helper_file("only", &lines);
    let seen = read_helper_with_marks(&file, Path::new(APP), rules(), ID);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(seen.marked.len(), 1, "{:?}", seen.marked);
    assert_eq!(seen.marked[0].line, 6);
}

#[test]
fn a_mark_in_the_session_s_own_file_is_the_session_s() {
    let (dir, file) = helper_file("session", &stopped_call("call-1", None));
    let seen = read_with_marks(&file, Path::new(APP), rules());
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(seen.marked.len(), 1, "{:?}", seen.marked);
    assert_eq!(seen.marked[0].helper, None);
}
