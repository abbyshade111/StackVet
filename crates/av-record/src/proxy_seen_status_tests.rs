//! A call over HTTP answered with a status that is not a success whose body is the protocol's own error (backlog
//! 0812): written down as turned down, with the status beside the server's own number, and counted as the server's
//! no, so a call refused that way and made again is found; while a status with no such body stays refused by the
//! address, and a line written before this reads as it did.

use super::*;
use crate::passthrough::{Answer, Call, append, http_line_of};

fn call(tool: &str) -> Call {
    Call {
        tool: tool.to_owned(),
        args_sha256: crate::plain::sha256(tool.as_bytes()),
        args_bytes: tool.len(),
        summary: "{}".to_owned(),
    }
}

fn written(name: &str, lines: &[ProxyLine]) -> (sv_frameworks::scratch::Scratch, Seen) {
    let folder = sv_frameworks::scratch::Scratch::new(format!(
        "av-proxy-seen-status-{name}-{}",
        std::process::id()
    ));
    let path = folder.join("record.jsonl");
    for line in lines {
        append(&path, line).expect("the line is written");
    }
    let seen = read(&path, None);
    // The setup: every line was read as a call, and the chain checks out.
    assert_eq!((seen.calls, seen.broken_at), (lines.len(), None));
    (folder, seen)
}

#[test]
fn the_protocol_s_error_in_an_error_status_is_written_with_both_numbers() {
    let line = http_line_of(
        "2026-12-13T00:00:00Z",
        &call("strict"),
        Some(Answer::RefusedWithStatus {
            code: -32020,
            status: 400,
        }),
    )
    .written()
    .unwrap();
    assert_eq!(line["answer"], "refused");
    assert_eq!(line["code"], -32020);
    assert_eq!(line["status"], 400);
}

#[test]
fn it_is_counted_as_turned_down_and_apart_from_a_status_with_no_such_body() {
    let at = |n: u32| format!("2026-12-13T00:00:{n:02}Z");
    let (_folder, seen) = written(
        "counts",
        &[
            http_line_of(
                &at(0),
                &call("strict"),
                Some(Answer::RefusedWithStatus {
                    code: -32020,
                    status: 400,
                }),
            ),
            http_line_of(
                &at(1),
                &call("locked"),
                Some(Answer::RefusedHttp { status: 401 }),
            ),
            // As written before this: the protocol's error in a success, with no status.
            http_line_of(
                &at(2),
                &call("no_such"),
                Some(Answer::Refused { code: -32601 }),
            ),
        ],
    );
    assert_eq!(
        (seen.refused, seen.refused_with_status, seen.refused_http),
        (2, 1, 1)
    );
    assert_eq!(seen.turned_down(), 2, "the protocol answered both");
    assert_eq!(seen.runs[0].turned_down, 2);
    let strict = seen.tools.iter().find(|t| t.name == "strict").unwrap();
    assert_eq!((strict.calls, strict.turned_down), (1, 1));
}

#[test]
fn a_call_turned_down_that_way_and_made_again_is_found() {
    let (_folder, seen) = written(
        "again",
        &[
            http_line_of(
                "2026-12-13T00:00:00Z",
                &call("strict"),
                Some(Answer::RefusedWithStatus {
                    code: -32020,
                    status: 400,
                }),
            ),
            http_line_of("2026-12-13T00:00:01Z", &call("strict"), Some(Answer::Ok)),
        ],
    );
    assert_eq!(seen.again.len(), 1, "{seen:?}");
    // While the same call refused by the address and made again is not: no server said no.
    let (_folder, by_address) = written(
        "again-address",
        &[
            http_line_of(
                "2026-12-13T00:00:00Z",
                &call("locked"),
                Some(Answer::RefusedHttp { status: 401 }),
            ),
            http_line_of("2026-12-13T00:00:01Z", &call("locked"), Some(Answer::Ok)),
        ],
    );
    assert!(by_address.again.is_empty(), "{by_address:?}");
}
