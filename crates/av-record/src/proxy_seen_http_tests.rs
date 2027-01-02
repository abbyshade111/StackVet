//! What a report is told of the calls `av proxy --to` passed on over HTTP (backlog 0781): how many went that way,
//! and the two answers of its own, each counted apart and never as turned down, answered, or never answered.

use super::*;
use crate::passthrough::{Answer, Call, append, http_line_of, line_of};

/// A record's place, in a folder of its own that goes when the test lets go of this.
struct Record {
    path: std::path::PathBuf,
    _folder: sv_frameworks::scratch::Scratch,
}

impl std::ops::Deref for Record {
    type Target = std::path::Path;
    fn deref(&self) -> &std::path::Path {
        &self.path
    }
}

impl AsRef<std::path::Path> for Record {
    fn as_ref(&self) -> &std::path::Path {
        &self.path
    }
}

fn record(name: &str) -> Record {
    let folder = sv_frameworks::scratch::Scratch::new(format!(
        "av-proxy-seen-http-{name}-{}",
        std::process::id()
    ));
    Record {
        path: folder.join("record.jsonl"),
        _folder: folder,
    }
}

fn call(tool: &str) -> Call {
    Call {
        tool: tool.to_owned(),
        args_sha256: crate::plain::sha256(tool.as_bytes()),
        args_bytes: tool.len(),
        summary: "{}".to_owned(),
    }
}

#[test]
fn calls_over_http_are_counted_with_their_own_two_answers_apart() {
    let path = record("counts");
    let lines = [
        (true, "read_file", Some(Answer::Ok)),
        (true, "locked", Some(Answer::RefusedHttp { status: 401 })),
        (true, "slow", Some(Answer::Elsewhere)),
        (true, "lost", None),
        (true, "no_such", Some(Answer::Refused { code: -32601 })),
        (false, "by_command", Some(Answer::Ok)),
    ];
    for (n, (http, tool, answer)) in lines.iter().enumerate() {
        let at = format!("2026-12-11T00:00:{n:02}Z");
        let line = if *http {
            http_line_of(&at, &call(tool), *answer)
        } else {
            line_of(&at, &call(tool), *answer)
        };
        append(&path, &line).expect("the line is written");
    }
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains(r#""answer":"refused-http""#) && text.contains(r#""status":401"#),
        "{text}"
    );
    let seen = read(&path, None);
    assert_eq!(seen.broken_at, None, "the chain checks out");
    assert_eq!(seen.calls, 6);
    assert_eq!(
        seen.via_http, 5,
        "the line written by the command form is not counted as over HTTP"
    );
    assert_eq!((seen.ok, seen.refused, seen.tool_error), (2, 1, 0));
    assert_eq!(
        (seen.refused_http, seen.elsewhere, seen.unanswered),
        (1, 1, 1)
    );
    assert_eq!(
        seen.turned_down(),
        1,
        "refused by the address is not turned down by the server"
    );
    let run = &seen.runs[0];
    assert_eq!(
        (
            run.calls,
            run.ok,
            run.turned_down,
            run.unanswered,
            run.refused_http,
            run.elsewhere
        ),
        (6, 2, 1, 1, 1, 1)
    );
}

#[test]
fn a_record_with_no_call_over_http_says_none_of_it_in_json() {
    let path = record("none");
    append(
        &path,
        &line_of("2026-12-11T00:00:00Z", &call("t"), Some(Answer::Ok)),
    )
    .unwrap();
    let seen = read(&path, None);
    let json = serde_json::to_string(&seen).unwrap();
    for absent in ["via_http", "refused_http", "elsewhere"] {
        assert!(!json.contains(absent), "{json}");
    }
}
