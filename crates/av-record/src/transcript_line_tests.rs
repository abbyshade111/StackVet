//! A line of the AI coding tool's transcript as a type (backlog 0922, part 3). The file is the tool's own and its form is
//! not promised, so what matters is that one field in another form costs only that field.

use super::*;
use serde_json::json;

fn full() -> Value {
    json!({
        "type": "assistant", "isSidechain": true, "agentId": "h1", "isCompactSummary": true, "isMeta": true,
        "cwd": "/app", "sessionId": "s1", "timestamp": "T1", "version": "2.1.337", "toolCallEnded": "refused",
        "toolDenialKind": "user-rejected", "toolUseResult": { "agentId": "h2" },
        "message": { "role": "assistant", "content": [a_block()] }
    })
}

fn a_block() -> Value {
    json!({
        "type": "tool_use", "text": "words", "id": "c1", "name": "Bash", "input": { "command": "ls" },
        "tool_use_id": "c0"
    })
}

fn text(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn every_field_is_read_by_the_name_the_file_has_for_it() {
    // Written out whole, so a field added to a type and not to the line above does not compile here.
    let block = Block {
        kind: BlockKind::ToolUse,
        text: text("words"),
        id: text("c1"),
        name: text("Bash"),
        input: json!({ "command": "ls" }),
        tool_use_id: text("c0"),
    };
    let line = TranscriptLine {
        kind: Kind::Assistant,
        is_sidechain: true,
        agent_id: text("h1"),
        is_compact_summary: true,
        is_meta: true,
        cwd: text("/app"),
        session_id: text("s1"),
        timestamp: text("T1"),
        version: text("2.1.337"),
        tool_call_ended: json!("refused"),
        tool_denial_kind: json!("user-rejected"),
        message: Message {
            role: text("assistant"),
            content: Content::Blocks(vec![block]),
        },
        tool_use_result: Started {
            agent_id: text("h2"),
        },
    };
    assert_eq!(TranscriptLine::of(full()), line);
}

/// `whole` with what is at `path` taken out, or put in place of it.
fn with(whole: &Value, path: &str, put: Option<Value>) -> Value {
    let mut out = whole.clone();
    let (parent, name) = path.rsplit_once('/').expect("a path");
    let at = out.pointer_mut(parent).expect("the setup: it is there");
    match put {
        Some(value) => at[name] = value,
        None => {
            at.as_object_mut()
                .unwrap()
                .remove(name)
                .expect("the setup: it is there");
        }
    }
    out
}

#[test]
fn a_field_that_is_missing_or_in_another_form_is_absent_and_takes_no_other_with_it() {
    let whole = TranscriptLine::of(full());
    let fields = [
        "/type",
        "/isSidechain",
        "/agentId",
        "/isCompactSummary",
        "/isMeta",
        "/cwd",
        "/sessionId",
        "/timestamp",
        "/version",
        "/toolUseResult",
        "/toolUseResult/agentId",
        "/message",
        "/message/role",
        "/message/content",
        "/message/content/0/type",
        "/message/content/0/text",
        "/message/content/0/id",
        "/message/content/0/name",
        "/message/content/0/tool_use_id",
    ];
    for path in fields {
        let absent = TranscriptLine::of(with(&full(), path, None));
        assert_ne!(absent, whole, "{path} is not read at all");
        for junk in [json!(null), json!(7), json!({ "zz": 1 })] {
            let odd = TranscriptLine::of(with(&full(), path, Some(junk.clone())));
            assert_eq!(odd, absent, "{path}: {junk}");
        }
    }
    // What is kept as it stands: another form of one is seen, and not taken for its absence.
    for path in [
        "/toolCallEnded",
        "/toolDenialKind",
        "/message/content/0/input",
    ] {
        let absent = TranscriptLine::of(with(&full(), path, None));
        let none = TranscriptLine::of(with(&full(), path, Some(json!(null))));
        let odd = TranscriptLine::of(with(&full(), path, Some(json!(7))));
        assert_eq!(none, absent, "{path}");
        assert_ne!(odd, absent, "{path}");
    }
}

#[test]
fn a_list_where_an_object_should_be_fills_nothing_by_its_place() {
    assert_eq!(
        TranscriptLine::of(json!(["assistant", true])),
        TranscriptLine::default()
    );
    let odd = with(&full(), "/message", Some(json!(["assistant", "words"])));
    assert_eq!(TranscriptLine::of(odd).message, Message::default());
    // A part of a message that is no object is a part all the same: the reader counts the line as one it did not
    // wholly understand.
    let odd = with(&full(), "/message/content", Some(json!(["words", 7])));
    assert_eq!(
        TranscriptLine::of(odd).message.content,
        Content::Blocks(vec![Block::default(), Block::default()])
    );
}

#[test]
fn each_kind_of_part_is_told_from_the_others() {
    for (word, kind) in [
        ("text", BlockKind::Text),
        ("tool_use", BlockKind::ToolUse),
        ("tool_result", BlockKind::ToolResult),
        ("thinking", BlockKind::PassedOver),
        ("redacted_thinking", BlockKind::PassedOver),
        ("server_tool_use", BlockKind::PassedOver),
        ("something_later", BlockKind::Other),
    ] {
        let block: Block = crate::loose::of(json!({ "type": word }));
        assert_eq!(block.kind, kind, "{word}");
    }
    for (word, kind) in [
        ("assistant", Kind::Assistant),
        ("user", Kind::User),
        ("system", Kind::Other),
    ] {
        assert_eq!(
            TranscriptLine::of(json!({ "type": word })).kind,
            kind,
            "{word}"
        );
    }
}
