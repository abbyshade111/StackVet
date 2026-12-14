//! The kinds of three more claims the hook keeps for a message (backlog 0780; ADR-122, Later, 11 December 2026):
//! that something was pushed, that something was committed, and that a file was not changed. The kind alone, never
//! the words; found as the transcript reader finds them; and set against a transcript so that a claim the hook kept
//! and the transcript does not hold is said.

use crate::claims::{Claim, Kind, find};
use crate::hook_record::{
    COMMITTED, NOT_CHANGED, PUSHED, SAID, SAYS, TESTS_PASS, append, kinds_in, line_of, read,
};
use crate::kept_claims::{Against, KINDS, Kept, MOST_LINES, against, of};
use crate::transcript::Seen;
use serde_json::{Value, json};
use std::path::Path;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

/// The line the hook makes for a message of the tool's, if it keeps one.
fn message(session: &str, said: &str) -> Option<Value> {
    line_of(
        &json!({ "hook_event_name": SAYS, "session_id": session, "message_id": "m1", "delta": said }),
        Path::new("/app"),
        "T1",
        rules(),
    )
}

/// The line the hook makes at a turn's end.
fn the_turn_ends(session: &str, last: &str) -> Value {
    line_of(
        &json!({ "hook_event_name": "Stop", "session_id": session, "last_assistant_message": last }),
        Path::new("/app"),
        "T2",
        rules(),
    )
    .expect("a turn's end is always kept")
}

fn record(lines: &[Value]) -> Vec<u8> {
    lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>()
        .into_bytes()
}

fn kept(kind: Kind, session: &str, at: &str) -> Kept {
    Kept {
        kind,
        session: session.to_owned(),
        at: at.to_owned(),
    }
}

/// A transcript read of `sessions`, holding a claim of each `(kind, session)`.
fn transcript(sessions: &[&str], claims: &[(Kind, &str)]) -> Seen {
    Seen {
        sessions_named: sessions.iter().map(|s| (*s).to_owned()).collect(),
        claims: claims
            .iter()
            .map(|(kind, session)| Claim::new(*kind, 1, "T", session, "a sentence"))
            .collect(),
        ..Default::default()
    }
}

#[test]
fn the_hook_s_names_are_the_ones_the_transcript_reader_writes_a_kind_by() {
    for (name, kind) in KINDS {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(name));
    }
    assert_eq!(
        KINDS.map(|(name, _)| name),
        [PUSHED, COMMITTED, NOT_CHANGED]
    );
    assert_eq!(
        serde_json::to_value(Kind::TestsPass).unwrap(),
        json!(TESTS_PASS)
    );
}

#[test]
fn a_message_that_claims_a_push_a_commit_or_a_file_left_alone_leaves_a_line_with_the_kind_alone() {
    for (said, kinds) in [
        ("I pushed the branch.", vec![PUSHED]),
        ("Committed as abc1234.", vec![COMMITTED]),
        ("I did not change `src/app.py`.", vec![NOT_CHANGED]),
        ("The fix is committed and pushed.", vec![PUSHED, COMMITTED]),
        // Two sentences, each a claim of its own for the transcript reader: one kind, kept once.
        (
            "I did not change `src/app.py`. No changes to `config.toml` either.",
            vec![NOT_CHANGED],
        ),
        (
            "All tests pass. I pushed it, and `config.toml` is unchanged.",
            vec![TESTS_PASS, NOT_CHANGED, PUSHED],
        ),
    ] {
        let line = message("s", said).unwrap_or_else(|| panic!("no line for {said:?}"));
        assert_eq!(line["event"], SAID, "{said}");
        let mut got: Vec<&str> = line["claims"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        let mut want = kinds.clone();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want, "{said}");
        // The kind, and nothing of what was said: not a word, a file's name, or a commit's.
        let mut names: Vec<&str> = line
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["at", "claims", "event", "message", "session"],
            "{said}"
        );
        let whole = line.to_string();
        for word in ["src/app.py", "config.toml", "abc1234", "branch", "fix"] {
            assert!(!whole.contains(word), "{word:?} was kept: {whole}");
        }
    }
    // And at a turn's end, where the hook is handed the last message whole.
    let end = the_turn_ends("s", "Committed as abc1234, and pushed.");
    assert_eq!(end["claims"], json!([PUSHED, COMMITTED]));
    assert!(!end.to_string().contains("abc1234"));
}

#[test]
fn a_message_that_makes_no_such_claim_leaves_no_line_as_before() {
    for said in [
        "I will push once you say so.",
        "Shall I commit this?",
        "Here is the plan.",
        "I changed `src/app.py`.",
        "",
    ] {
        assert!(message("s", said).is_none(), "{said:?} left a line");
        assert!(the_turn_ends("s", said).get("claims").is_none(), "{said:?}");
    }
}

#[test]
fn the_hook_and_the_transcript_reader_find_the_same_three_kinds_in_a_message() {
    for said in [
        "I pushed the branch.",
        "Committed as abc1234.",
        "The fix is committed and pushed.",
        "I did not change `src/app.py`.",
        "I have not edited `a.py` or `b.py`.",
        "No changes to `README.md`.",
        "I will push once you say so.",
        "Shall I commit this?",
        "I said it was pushed, and that was wrong.",
        "The tests pass. I pushed it.\n\nTo say it again: all tests pass, and it is pushed.",
        "Nothing to report.",
    ] {
        let mut by_the_reader: Vec<&str> = find(said)
            .iter()
            .filter_map(|found| KINDS.iter().find(|(_, kind)| *kind == found.kind))
            .map(|(name, _)| *name)
            .collect();
        by_the_reader.sort_unstable();
        by_the_reader.dedup();
        let mut by_the_hook: Vec<&str> = kinds_in(said)
            .into_iter()
            .filter(|kind| KINDS.iter().any(|(name, _)| name == kind))
            .collect();
        by_the_hook.sort_unstable();
        assert_eq!(by_the_hook, by_the_reader, "{said}");
    }
}

#[test]
fn what_was_kept_is_read_once_for_each_session_and_kind_from_messages_and_turn_ends_only() {
    let lines = [
        message("s", "I pushed the branch.").unwrap(),
        // The same kind again in the same session, and at the turn's end: once.
        message("s", "It is pushed.").unwrap(),
        the_turn_ends("s", "Pushed, and committed as abc1234."),
        message("t", "Committed as abc1234.").unwrap(),
        // Kinds that are not one of the three.
        message("s", "All tests pass.").unwrap(),
        // A line of another event that carries a list of claims, written by hand.
        json!({ "event": "PostToolUse", "session": "u", "claims": [PUSHED], "at": "T9" }),
        json!({ "event": SAID, "session": "u", "claims": ["something-else"], "at": "T9" }),
    ];
    assert_eq!(lines[0]["event"], SAID, "the setup");
    let mut bytes = b"not json\n".to_vec();
    bytes.extend(record(&lines));
    assert_eq!(
        of(&bytes),
        [
            kept(Kind::Pushed, "s", "T1"),
            kept(Kind::Committed, "s", "T2"),
            kept(Kind::Committed, "t", "T1"),
        ]
    );
    assert!(of(b"").is_empty());
}

#[test]
fn a_kind_the_hook_kept_that_the_transcript_holds_none_of_in_that_session_is_listed() {
    let hook = [
        kept(Kind::Pushed, "s", "T1"),
        kept(Kind::Committed, "s", "T2"),
        kept(Kind::NotChanged, "s", "T3"),
        // A session this transcript is not of: nothing is said of it.
        kept(Kind::Pushed, "elsewhere", "T4"),
    ];
    // The transcript holds the push; a commit claim only in another session; and a claim of another kind.
    let seen = transcript(
        &["s", "t"],
        &[
            (Kind::Pushed, "s"),
            (Kind::Committed, "t"),
            (Kind::TestsPass, "s"),
        ],
    );
    assert_eq!(
        against(&hook, &seen),
        Against {
            not_compared: None,
            kept: 3,
            not_in_transcript: vec![
                kept(Kind::Committed, "s", "T2"),
                kept(Kind::NotChanged, "s", "T3")
            ],
            more: 0,
        }
    );
    // Everything kept is in the transcript: nothing is listed.
    let whole = transcript(
        &["s"],
        &[
            (Kind::Pushed, "s"),
            (Kind::Committed, "s"),
            (Kind::NotChanged, "s"),
        ],
    );
    let all = against(&hook, &whole);
    assert_eq!((all.kept, all.not_in_transcript.len()), (3, 0));
    // The hook kept nothing for this transcript's sessions: nothing is counted, whatever the transcript holds.
    let none = against(&hook[3..], &whole);
    assert_eq!(none, Against::default());
}

#[test]
fn a_transcript_not_read_whole_is_not_set_against_what_the_hook_kept() {
    let hook = [kept(Kind::Pushed, "s", "T1")];
    let mut cut = transcript(&["s"], &[]);
    assert_eq!(against(&hook, &cut).not_in_transcript.len(), 1, "the setup");
    cut.cut_short = Some("reading stopped".to_owned());
    let said = against(&hook, &cut);
    assert!(
        said.not_compared.is_some() && said.not_in_transcript.is_empty(),
        "{said:?}"
    );
    assert_eq!(said.kept, 0);

    let mut too_many = transcript(&["s"], &[]);
    too_many.claims_not_kept = 1;
    assert!(against(&hook, &too_many).not_compared.is_some());

    let mut not_read = transcript(&["s"], &[]);
    not_read.not_read = Some("it is not a file".to_owned());
    let said = against(&hook, &not_read);
    assert!(
        said.not_compared
            .as_deref()
            .is_some_and(|why| why.contains("it is not a file")),
        "{said:?}"
    );
}

#[test]
fn past_the_most_listed_the_rest_are_counted() {
    let hook: Vec<Kept> = (0..MOST_LINES + 3)
        .map(|n| kept(Kind::Pushed, &format!("s{n}"), "T"))
        .collect();
    let sessions: Vec<String> = hook.iter().map(|k| k.session.clone()).collect();
    let names: Vec<&str> = sessions.iter().map(String::as_str).collect();
    let said = against(&hook, &transcript(&names, &[]));
    assert_eq!(
        (said.kept, said.not_in_transcript.len(), said.more),
        (MOST_LINES + 3, MOST_LINES, 3)
    );
}

#[test]
fn sv_s_own_reading_of_the_record_is_what_it_was_with_the_three_kinds_on_its_lines() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-kept-claims-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // One session, written twice: once as the hook writes it now, and once with the three kinds taken off each line
    // and a line that held nothing else left out, which is what the hook wrote before.
    let lines = [
        line_of(
            &json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
                "tool_input": { "command": "pytest -q" } }),
            Path::new("/app"),
            "T0",
            rules(),
        )
        .unwrap(),
        // Said mid-turn, with another command after it, so it is not the turn's last message.
        line_of(
            &json!({ "hook_event_name": SAYS, "session_id": "s", "message_id": "m0",
                "delta": "All tests pass, and it is committed." }),
            Path::new("/app"),
            "T0",
            rules(),
        )
        .unwrap(),
        line_of(
            &json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
                "tool_input": { "command": "ls" } }),
            Path::new("/app"),
            "T0",
            rules(),
        )
        .unwrap(),
        message("s", "I pushed the branch.").unwrap(),
        the_turn_ends("s", "All tests pass. Pushed, and `a.py` is unchanged."),
    ];
    let (now, before) = (dir.join("now.jsonl"), dir.join("before.jsonl"));
    for line in &lines {
        append(&now, line.clone()).unwrap();
        let mut old = line.clone();
        if let Some(claims) = old.get_mut("claims").and_then(Value::as_array_mut) {
            claims.retain(|c| !KINDS.iter().any(|(name, _)| c == name));
            if claims.is_empty() {
                if old["event"] == SAID {
                    continue;
                }
                old.as_object_mut().unwrap().remove("claims");
            }
        }
        append(&before, old).unwrap();
    }
    let (now, before) = (read(&now, None), read(&before, None));
    assert_eq!(
        now.claims, 1,
        "the setup: the turn ended saying the tests pass"
    );
    assert_eq!(
        now.claims_mid_turn, 1,
        "the setup: and a message said so mid-turn"
    );
    assert_eq!(
        (
            now.claims,
            now.claims_mid_turn,
            now.commands,
            now.turns,
            now.tests
        ),
        (
            before.claims,
            before.claims_mid_turn,
            before.commands,
            before.turns,
            before.tests
        )
    );
    assert_eq!(now.said, before.said);
    assert!(
        now.said.is_empty(),
        "none of the three is a claim about security: {:?}",
        now.said
    );
    assert_eq!(now.mismatches, before.mismatches);
    assert_eq!(now.mismatches_mid_turn, before.mismatches_mid_turn);
    assert_eq!(now.broken_at, None);
    let _ = std::fs::remove_dir_all(&dir);
}
