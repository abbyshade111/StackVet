//! The timeline's words for each answer the pass-through writes down over HTTP (backlog 0812): the same as the
//! report's, the status kept beside the server's own number, and a line written before this read as it did.

use crate::passthrough::{Answer, Call, http_line_of};
use crate::timeline::of_proxy_line;

fn said(answer: Option<Answer>) -> String {
    let call = Call {
        tool: "strict".to_owned(),
        args_sha256: crate::plain::sha256(b"{}"),
        args_bytes: 2,
        summary: String::new(),
    };
    of_proxy_line(&http_line_of("2026-12-13T00:00:00Z", &call, answer)).expect("a line it reads")
}

#[test]
fn each_answer_over_http_is_said_in_the_report_s_words() {
    assert_eq!(
        said(Some(Answer::RefusedWithStatus {
            code: -32020,
            status: 400
        })),
        "the tool called a tool server's strict: the server turned it down (its error -32020, in an answer with \
         HTTP status 400)"
    );
    assert_eq!(
        said(Some(Answer::RefusedHttp { status: 401 })),
        "the tool called a tool server's strict: it was refused by that address before the tool server's protocol \
         answered (HTTP status 401)"
    );
    assert_eq!(
        said(Some(Answer::Elsewhere)),
        "the tool called a tool server's strict: it was answered some other way that av proxy does not match"
    );
    // As written before this, with no status.
    assert_eq!(
        said(Some(Answer::Refused { code: -32601 })),
        "the tool called a tool server's strict: the server turned it down (its error -32601)"
    );
}

#[test]
fn no_answer_written_down_reads_as_one_the_reader_does_not_know() {
    for answer in [
        Some(Answer::Ok),
        Some(Answer::ToolError),
        Some(Answer::Refused { code: 1 }),
        Some(Answer::RefusedHttp { status: 403 }),
        Some(Answer::RefusedWithStatus {
            code: 1,
            status: 400,
        }),
        Some(Answer::Elsewhere),
        None,
    ] {
        let said = said(answer);
        assert!(!said.contains("does not know"), "{answer:?}: {said}");
    }
}
