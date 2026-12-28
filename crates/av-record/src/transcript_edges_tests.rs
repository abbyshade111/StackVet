//! The edges of the transcript reader (backlog 0949; ADR-159, decision 7): each limit at the last size allowed and
//! the first one not, what is said when a file grew while it was read, whose lines begin a turn or name a helper,
//! and what is written out. Every transcript here is made up, in the form Claude Code wrote.

use super::*;
use serde_json::json;

const APP: &str = "/work/app";

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-transcript-edges-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A line of the kind `kind` ("assistant" for the tool, "user" for the person) holding `content`, with `more`
/// fields beside it or in place of its own.
fn line(kind: &str, content: Value, more: Value) -> Value {
    let mut line = json!({
        "type": kind, "cwd": APP, "sessionId": "session-one", "isSidechain": false,
        "timestamp": "2026-12-28T10:00:00.000Z", "version": MADE_AGAINST,
        "message": { "role": kind, "content": content },
    });
    for (key, value) in more.as_object().expect("an object") {
        line[key] = value.clone();
    }
    line
}

fn said(text: &str) -> Value {
    line(
        "assistant",
        json!([{ "type": "text", "text": text }]),
        json!({}),
    )
}

/// The tool's call to its shell, under the file's name `id` for it.
fn calls(id: &str) -> Value {
    line(
        "assistant",
        json!([{ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": "make" } }]),
        json!({}),
    )
}

/// The answer to the call `id`, marked as one the person refused.
fn refused(id: &str) -> Value {
    line(
        "user",
        json!([{ "type": "tool_result", "tool_use_id": id, "content": "no" }]),
        json!({ "toolCallEnded": "refused", "toolDenialKind": "user-rejected" }),
    )
}

/// The answer to a call that started the helper `id`, with `more` beside it.
fn started(id: &str, more: Value) -> Value {
    let mut answer = line(
        "user",
        json!([{ "type": "tool_result", "tool_use_id": "t", "content": "done" }]),
        more,
    );
    answer["toolUseResult"] = json!({ "agentId": id });
    answer
}

fn text_of(lines: &[Value]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn read_text(name: &str, text: &str, limits: Limits, marks: bool, helper: Option<&str>) -> Seen {
    let dir = scratch(name);
    let file = dir.join("s.jsonl");
    std::fs::write(&file, text).unwrap();
    let seen = read_as(&file, Path::new(APP), rules(), limits, marks, helper);
    assert_eq!(seen.not_read, None, "the setup: the file was read");
    seen
}

fn read_lines(name: &str, lines: &[Value]) -> Seen {
    read_text(name, &text_of(lines), Limits::default(), false, None)
}

fn turns(seen: &Seen) -> usize {
    let turn = |step: &&Step| matches!(step, Step::Turn { .. });
    seen.steps.iter().filter(turn).count()
}

#[test]
fn a_line_of_up_to_eight_megabytes_is_read() {
    assert_eq!(MAX_LINE_BYTES, 8_388_608);
}

#[test]
fn a_file_of_exactly_the_most_is_read_whole_and_one_byte_more_is_refused_with_the_size() {
    let dir = scratch("exact");
    let file = dir.join("s.jsonl");
    let most = 2 * 1024 * 1024;
    let limits = Limits {
        bytes: most,
        ..Limits::default()
    };
    // Spaces on a line of their own fill the file, so that its one message is not at its end.
    let mut text = text_of(&[said("Done.")]);
    text.push_str(&" ".repeat(usize::try_from(most).unwrap() - text.len()));
    std::fs::write(&file, &text).unwrap();
    let seen = read_with(&file, Path::new(APP), rules(), limits);
    assert_eq!((seen.bytes, seen.messages), (most, 1), "{seen:?}");
    assert_eq!(seen.other_lines, 1, "the line of spaces is counted");
    assert_eq!(seen.cut_short, None, "nothing was left unread");

    text.push(' ');
    std::fs::write(&file, &text).unwrap();
    let seen = read_with(&file, Path::new(APP), rules(), limits);
    assert_eq!(
        seen.not_read.as_deref(),
        Some("it is larger than 2 MB, more than av reads as a transcript")
    );
}

#[test]
fn a_file_that_grew_past_the_most_while_it_was_read_is_said_to_be_cut_short() {
    let (first, second) = (text_of(&[said("First.")]), text_of(&[said("Second.")]));
    let limits = Limits {
        bytes: first.len() as u64,
        ..Limits::default()
    };
    let read = |text: &str| {
        read_opened(
            Seen::default(),
            text.as_bytes(),
            Path::new(APP),
            rules(),
            limits,
        )
    };
    let grown = read(&format!("{first}{second}"));
    assert_eq!(grown.messages, 1, "nothing past the most is read");
    assert!(
        grown
            .cut_short
            .as_deref()
            .is_some_and(|why| why.contains("the file had grown since it was opened")),
        "{:?}",
        grown.cut_short
    );
    assert_eq!(read(&first).cut_short, None);
}

#[cfg(unix)]
#[test]
fn a_link_or_a_pipe_put_there_after_the_look_is_neither_followed_nor_waited_on() {
    let dir = scratch("in-place");
    let file = dir.join("s.jsonl");
    std::fs::write(&file, "{}\n").unwrap();
    assert!(open_in_place(&file).is_ok(), "the setup: a file opens");
    let link = dir.join("link.jsonl");
    std::os::unix::fs::symlink(&file, &link).unwrap();
    assert!(open_in_place(&link).is_err(), "a link was followed");

    let pipe = dir.join("pipe.jsonl");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|s| s.success()), "the setup: a pipe is made");
    // Opened on a thread of its own: an open that waits for a writer would never come back.
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || tell.send(open_in_place(&pipe).is_ok()));
    let opened = told.recv_timeout(std::time::Duration::from_secs(20));
    assert_eq!(opened, Ok(true), "the open waited on the pipe");
}

#[test]
fn a_helper_s_id_is_letters_digits_hyphens_and_underscores_and_nothing_else() {
    for plain in ["a1B2", "a-b", "a_b", &"a".repeat(80)] {
        assert!(helper_id_is_plain(plain), "{plain}");
    }
    for not in ["", "a.b", "a/b", "a b", &"a".repeat(81)] {
        assert!(!helper_id_is_plain(not), "{not}");
    }
}

#[test]
fn only_the_session_s_own_line_about_this_app_names_a_helper_it_started() {
    let seen = read_lines(
        "names-helper",
        &[
            started("mine1", json!({})),
            started(
                "helpers1",
                json!({ "isSidechain": true, "agentId": "mine1" }),
            ),
            started("elsewhere1", json!({ "cwd": "/work/another" })),
        ],
    );
    assert_eq!(seen.helpers_started, ["mine1"]);
    // In a helper's own file, its own line names none: a helper's helpers are not read.
    let own = started("below1", json!({ "isSidechain": true, "agentId": "mine1" }));
    let text = text_of(&[own]);
    let seen = read_text("helper", &text, Limits::default(), false, Some("mine1"));
    assert_eq!(seen.other_lines, 1, "the setup: the line was met");
    assert_eq!(seen.helpers_started, Vec::<String>::new());
}

#[test]
fn a_turn_begins_with_the_person_s_own_words_about_this_app_in_either_form() {
    let wrote = |content: Value, more: Value| {
        // The tool speaks first, so that a turn noted is one this line began.
        let seen = read_lines("turn", &[calls("c1"), line("user", content, more)]);
        assert_eq!(seen.calls, 1, "the setup: the tool's call was read");
        turns(&seen)
    };
    let blocks = json!([{ "type": "text", "text": "next" }, { "type": "image" }]);
    assert_eq!(wrote(json!("next"), json!({})), 1);
    assert_eq!(wrote(blocks.clone(), json!({})), 1, "words and a picture");
    assert_eq!(wrote(json!([]), json!({})), 0, "nothing was written");
    let helpers = json!({ "isSidechain": true, "agentId": "a1" });
    assert_eq!(wrote(blocks.clone(), helpers), 0, "a helper's line");
    let elsewhere = json!({ "cwd": "/work/another" });
    assert_eq!(wrote(blocks, elsewhere), 0, "another folder's line");
}

#[test]
fn each_version_is_named_once_and_no_more_than_eight() {
    let of = |version: &str| {
        let mut line = said("Done.");
        line["version"] = json!(version);
        line
    };
    let seen = read_lines("versions", &[of("1.0"), of(""), of("1.0"), of("2.0")]);
    assert_eq!(seen.versions, ["1.0", "2.0"]);
    let many: Vec<Value> = (0..12).map(|n| of(&format!("1.{n}"))).collect();
    let seen = read_lines("many-versions", &many);
    assert_eq!(seen.messages, 12, "the setup: every line was read");
    assert_eq!(seen.versions.len(), 8);
}

#[test]
fn a_mark_is_tied_only_to_a_call_with_a_name_that_could_be_one() {
    let marks = |id: &str, limits: Limits| {
        let text = text_of(&[calls("first"), calls(id), refused(id)]);
        let seen = read_text("name", &text, limits, true, None);
        assert_eq!(seen.calls, 2, "the setup: both calls were read");
        (seen.marked.len(), seen.marks_elsewhere)
    };
    assert_eq!(marks(&"i".repeat(200), Limits::default()), (1, 0));
    assert_eq!(marks(&"i".repeat(201), Limits::default()), (0, 1));
    assert_eq!(marks("", Limits::default()), (0, 1));
    // As many calls are kept as steps, and no more.
    let steps = |steps| Limits {
        steps,
        ..Limits::default()
    };
    assert_eq!(marks("second", steps(2)), (1, 0));
    assert_eq!(marks("second", steps(1)), (0, 1));
}

#[test]
fn each_session_is_counted_once_and_no_more_than_a_thousand() {
    let of = |session: String| {
        let mut line = said("Done.");
        line["sessionId"] = json!(session);
        line
    };
    let two = ["one", "two", "one"].map(|s| of(s.to_owned()));
    assert_eq!(read_lines("sessions", &two).sessions_named, ["one", "two"]);
    let many: Vec<Value> = (0..1002).map(|n| of(format!("s{n}"))).collect();
    let seen = read_lines("many-sessions", &many);
    assert_eq!((seen.messages, seen.sessions), (1002, 1000));
}

#[test]
fn a_file_where_the_helpers_folder_should_be_is_said_to_be_one() {
    let dir = scratch("not-a-folder");
    std::fs::write(dir.join("s"), "a file").unwrap();
    let files = helper_files(&dir.join("s.jsonl"), &["a1".to_owned()]);
    let why = files.not_looked_in.expect("nothing was looked at");
    assert!(why.ends_with("is not a folder"), "{why}");
    assert_eq!(files.missing, ["a1"]);
}

#[test]
fn what_was_seen_of_marks_is_written_out_and_none_seen_is_left_out() {
    let written = serde_json::to_value(Seen {
        marks_read: true,
        marks_not_kept: 1,
        marks_not_known: 2,
        marks_elsewhere: 3,
        ..Seen::default()
    })
    .unwrap();
    let keys = [
        ("marks_read", json!(true)),
        ("marks_not_kept", json!(1)),
        ("marks_not_known", json!(2)),
        ("marks_elsewhere", json!(3)),
    ];
    let none = serde_json::to_value(Seen::default()).unwrap();
    for (key, value) in keys {
        assert_eq!(written[key], value, "{key}");
        assert_eq!(none.get(key), None, "{key}");
    }
}

#[test]
fn the_home_folder_is_the_one_every_other_part_uses() {
    assert_eq!(home(), sv_frameworks::home::folder());
    // The setup: a computer that says where the home folder is, or the line above compares nothing with nothing.
    let told = ["HOME", "USERPROFILE"]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()));
    assert!(told, "neither HOME nor USERPROFILE is set here");
    assert!(home().is_some_and(|home| home.is_absolute()));
}
