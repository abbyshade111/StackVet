//! `av`'s readers given their own tests' commands, sentences, and records, damaged (backlog 0880): none crashes, and
//! each comes to an end.

use av_record::http_messages::{Framing, Reading, read_head};
use av_record::passthrough::Answer;
use av_record::{
    build_loop, claims, hook_record, passthrough, prose, proxy_seen, tool_behavior, transcript,
};
use std::hint::black_box as done;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use sv_frameworks::{damage, scratch::Scratch};

fn rules() -> sv_check::secrets::SecretRules {
    let rules = sv_frameworks::data::file("secret-rules.json");
    sv_check::secrets::SecretRules::load(&rules).unwrap()
}

/// A command the AI tool ran, a sentence it wrote, or a message to or from a tool's server.
#[test]
fn no_damaged_command_sentence_or_message_crashes_av() {
    let rules = rules();
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["av-record", "av-cli"]);
    damage::texts_hold(&all, damage::Often::Times(6), |text| {
        done(hook_record::Runs::of_command(text));
        done(hook_record::TestRun::of_command(text));
        done(hook_record::claims_in(text));
        done(hook_record::kinds_in(text));
        done(hook_record::runs_tests(text));
        done(hook_record::hides_tests_result(text));
        for what in ["commit", "push"] {
            done(hook_record::hides_git_result(text, what));
            done(claims::runs_git(text, what));
        }
        done(tool_behavior::risky(text));
        done(tool_behavior::installed(text));
        done(claims::find(text));
        done(prose::cut_keys(&rules, text));
        done(transcript::no_closing_quote(text));
        done(passthrough::calls_in(text.as_bytes(), &rules));
        done(passthrough::answers_in(text.as_bytes()));
    });
}

/// An answer's body, `step` bytes at a time: the answers to calls in it, whether it ended, and whether some of it
/// went by unread.
fn read_body(
    framing: Framing,
    events: bool,
    body: &[u8],
    step: usize,
) -> (Vec<(String, Answer)>, bool, bool) {
    let mut reading = Reading::new(framing, events);
    body.chunks(step).for_each(|piece| reading.take(piece));
    reading.end();
    let (done, unread) = (reading.done(), reading.not_read_whole());
    (reading.answers, done, unread)
}

/// Answers to calls as a tool's server sends them over HTTP, in each way a body is framed and with each thing an
/// answer can say.
fn http_answers() -> Vec<damage::Samples> {
    let answers = [
        r#"{"jsonrpc":"2.0","id":7,"result":{"content":[],"isError":false}}"#,
        r#"[{"jsonrpc":"2.0","id":1,"result":{}},{"jsonrpc":"2.0","id":"é","error":{"code":-32601,"message":"no"}}]"#,
        r#"{"jsonrpc":"2.0","id":3,"result":{"isError":true}}"#,
    ];
    let mut texts = Vec::new();
    for answer in answers {
        let event =
            format!("event: message\r\ndata: {answer}\r\n\r\n: kept open\n\ndata: {answer}\n\n");
        for (kind, body) in [
            ("application/json", answer),
            ("text/event-stream", event.as_str()),
        ] {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\n");
            let (a, b) = body.split_at(10);
            texts.push(format!("{head}\r\n{body}"));
            texts.push(format!(
                "{head}Content-Length: {}\r\n\r\n{body}",
                body.len()
            ));
            texts.push(format!(
                "{head}Transfer-Encoding: chunked\r\n\r\na;x=1\r\n{a}\r\n{:X}\r\n{b}\r\n0\r\nX: y\r\n\r\n",
                b.len()
            ));
        }
    }
    let texts = texts.into_iter().map(|text| damage::Text {
        text,
        name: None,
        function: damage::Function {
            number: 0,
            is_test: true,
        },
    });
    vec![damage::Samples {
        file: "answers".into(),
        names: Vec::new(),
        texts: texts.collect(),
    }]
}

/// A message `av proxy --to` passes on over HTTP. What is read of it is the same however the bytes arrive, which is
/// the network's choice and not the message's.
#[test]
fn no_damaged_http_message_crashes_av_or_reads_otherwise_in_pieces() {
    let (heads, answers) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let read = |text: &str| {
        let Ok((head, body)) = read_head(Vec::new(), &mut text.as_bytes()) else {
            return;
        };
        heads.fetch_add(1, Relaxed);
        done((head.written(Some("localhost:1")), head.all("host")));
        let framing = Framing::of(&head, "POST", head.status());
        let events = head.holds("text/event-stream");
        let whole = read_body(framing, events, &body, body.len().max(1));
        answers.fetch_add(whole.0.len(), Relaxed);
        for step in [1, 3, 64] {
            assert_eq!(read_body(framing, events, &body, step), whole, "{step}");
        }
    };
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["av-record", "av-cli"]);
    damage::texts_hold(&all, damage::Often::Times(6), read);
    damage::texts_hold(&http_answers(), damage::Often::Times(1000), read);
    let (heads, answers) = (heads.into_inner(), answers.into_inner());
    assert!(
        heads > 10_000 && answers > 5_000,
        "the setup: {heads} heads and {answers} answers were read"
    );
}

/// A whole record: the AI tool's own account of a session, the hook's, and the pass-through's. The lines of the
/// example sessions, several to a record.
#[test]
fn no_damaged_record_crashes_av() {
    let rules = rules();
    let sessions =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../av-cli/tests/sessions");
    let mut all = Vec::new();
    for session in std::fs::read_dir(sessions).unwrap().flatten() {
        let mut texts = Vec::new();
        for file in std::fs::read_dir(session.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            // A record past a few lines is cut, since most damage would land where nothing new is read.
            if file.file_name().to_string_lossy().ends_with(".jsonl") {
                let text = std::fs::read_to_string(file.path()).unwrap();
                let lines: Vec<&str> = text.lines().collect();
                texts.extend(lines.chunks(6).map(|some| some.join("\n")));
            }
        }
        if texts.is_empty() {
            continue;
        }
        texts.sort();
        let texts = texts.into_iter().map(|text| damage::Text {
            text,
            name: None,
            function: damage::Function {
                number: 0,
                is_test: true,
            },
        });
        all.push(damage::Samples {
            file: session.file_name().to_string_lossy().into_owned(),
            names: Vec::new(),
            texts: texts.collect(),
        });
    }
    all.sort_by(|a, b| a.file.cmp(&b.file));
    assert!(all.len() > 20, "the setup: {} sessions", all.len());
    damage::texts_hold(&all, damage::Often::Times(4), |text| {
        let root = Scratch::new("av-damaged");
        let record = root.join("session.jsonl");
        std::fs::write(&record, text).unwrap();
        done(transcript::read_with_marks(&record, &root, &rules));
        done(transcript::read_helper(&record, &root, &rules, "a1"));
        done(proxy_seen::read(&record, None));
        done(hook_record::read(&record, None));
        done(hook_record::end_in(text.as_bytes()));
        done(build_loop::summarize(text.as_bytes()));
        done(build_loop::check_chain(text.as_bytes()));
        done(claims::record_at(&record));
    });
}
