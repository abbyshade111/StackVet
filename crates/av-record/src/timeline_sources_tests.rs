//! The rest of a session's timeline (backlog 0783; ADR-159, Later, 13 December 2026): `sv`'s record of the tool's
//! calls, the commits git counts as the tool's, and a transcript's claims, each set in the one order with its
//! record's tier; a commit's time is the one it gives itself, a message's is cut to the second, and neither a
//! message's words nor a key in a commit's trailer is shown.

use crate::build_loop::Line;
use crate::claims::{Claim, Judged, Kind, Standing};
use crate::timeline::{From, Sources, Tier, Timeline, of_sources};
use sv_check::git::changes::Commit;

/// A made-up key, built from pieces so that no key is ever written in this file.
fn key() -> String {
    ["Rw4pXn8k", "Lm2vQz7t", "Hc5yBd9s"].concat()
}

fn whats(timeline: &Timeline) -> Vec<&str> {
    timeline.events.iter().map(|e| e.what.as_str()).collect()
}

fn call(time: &str, outcome: Option<&str>) -> String {
    Line {
        time: time.to_owned(),
        tool: "stackvet_check".to_owned(),
        outcome: outcome.map(str::to_owned),
        ..Line::default()
    }
    .to_json()
}

fn commit(hash: &str, tool: Option<&str>, time: Option<u64>) -> Commit {
    Commit {
        hash: hash.to_owned(),
        subject: "SUBJECT-WORDS".to_owned(),
        tool: tool.map(str::to_owned),
        time,
        ..Commit::default()
    }
}

fn claim(at: &str, standing: Standing) -> Judged {
    Judged {
        claim: Claim::new(
            Kind::TestsPass,
            3,
            at,
            "session-one",
            "SENTENCE-WORDS All 19 tests pass.",
        ),
        standing,
        why: "WHY-WORDS".to_owned(),
        git: None,
        noted_commit: None,
        helper: None,
    }
}

#[test]
fn each_call_in_sv_s_record_is_said_with_how_it_ended_and_a_checker_s_tier() {
    let record: String = [
        call("2026-12-11T07:00:00Z", Some("ok")),
        call("2026-12-11T07:00:01Z", Some("failed")),
        call("2026-12-11T07:00:02Z", Some("timed-out")),
        call("2026-12-11T07:00:03Z", Some("crashed")),
        call("2026-12-11T07:00:04Z", Some("refused")),
        call("2026-12-11T07:00:05Z", None),
        Line {
            time: "2026-12-11T07:00:06Z".to_owned(),
            tool: "\u{1b}[31mstackvet_check\nmore".to_owned(),
            outcome: Some("ok".to_owned()),
            ..Line::default()
        }
        .to_json(),
        // An outcome sv does not write makes a line sv did not write.
        call("2026-12-11T07:00:06Z", Some("new")),
        Line {
            time: "2026-12-11T07:00:07Z".to_owned(),
            off: true,
            ..Line::default()
        }
        .to_json(),
        // Not a line sv writes: counted, never guessed at.
        r#"{"something":"else"}"#.to_owned(),
        call("not a time", Some("ok")),
    ]
    .iter()
    .map(|line| format!("{line}\n"))
    .collect();
    let timeline = of_sources(Sources {
        build_loop: Some(record.as_bytes()),
        ..Sources::default()
    });
    assert_eq!(
        whats(&timeline),
        [
            "the tool called sv's stackvet_check: it answered",
            "the tool called sv's stackvet_check: it ended with an error",
            "the tool called sv's stackvet_check: it ran out of time",
            "the tool called sv's stackvet_check: sv failed while answering",
            "the tool called sv's stackvet_check: sv has no such tool",
            "the tool called sv's stackvet_check: how it ended was not written down, as in a line from before \
             October 2026",
            // Shown as text, the way the report shows every character that is not plain (`sv_report::one_line`).
            "the tool called sv's \\u{001b}[31mstackvet_check\\nmore: it answered",
            "sv's record of the tool's calls was turned off",
        ]
    );
    assert_eq!((timeline.not_known, timeline.no_time), (2, 1));
    assert_eq!(timeline.read, [From::BuildLoop]);
    assert!(
        timeline
            .events
            .iter()
            .all(|e| e.from == From::BuildLoop && e.tier == Tier::Checker && e.session.is_empty())
    );
    assert!(
        !timeline.events.iter().any(|e| e.what.contains('\u{1b}')),
        "an escape character in the record never reaches the report"
    );
}

#[test]
fn only_the_tool_s_commits_are_set_in_order_at_the_time_each_gives_itself() {
    // 1796972404 is 2026-12-11T07:00:04Z.
    let commits = [
        // Git gives the newest first.
        commit("c3c3c3c3c3c3c3c3", Some("Claude"), Some(1_796_972_404)),
        commit("b2b2b2b2b2b2b2b2", None, Some(1_796_972_403)),
        commit("a1a1a1a1a1a1a1a1", Some("Cursor"), Some(1_796_972_404)),
        commit("d4d4d4d4d4d4d4d4", Some("Claude"), None),
    ];
    let timeline = of_sources(Sources {
        commits: Some(&commits),
        ..Sources::default()
    });
    assert_eq!(
        whats(&timeline),
        [
            "a commit was made, a1a1a1a1a1a1, naming Cursor, at the time the commit gives itself, which whoever \
             made it can set",
            "a commit was made, c3c3c3c3c3c3, naming Claude, at the time the commit gives itself, which whoever \
             made it can set",
        ],
        "a person's commit is left out, and two in one second keep the order they were made in"
    );
    assert!(
        timeline
            .events
            .iter()
            .all(|e| e.at == "2026-12-11T07:00:04Z" && e.from == From::Git && e.tier == Tier::Git)
    );
    assert_eq!(timeline.no_time, 1, "a tool's commit git gave no time for");
    assert_eq!(timeline.read, [From::Git]);
    assert!(!whats(&timeline).iter().any(|w| w.contains("SUBJECT")));

    // Git read, and no commit of the tool's: read, with nothing in order.
    let none = of_sources(Sources {
        commits: Some(&[]),
        ..Sources::default()
    });
    assert_eq!(
        (none.read.as_slice(), none.events.len()),
        (&[From::Git][..], 0)
    );
}

#[test]
fn a_key_in_a_commit_s_trailer_is_cut() {
    let key = key();
    let named = format!("Bot token: {key}");
    let commits = [commit(
        "e5e5e5e5e5e5e5e5",
        Some(&named),
        Some(1_796_972_404),
    )];
    let timeline = of_sources(Sources {
        commits: Some(&commits),
        ..Sources::default()
    });
    let what = &timeline.events[0].what;
    assert!(what.contains("naming Bot token: [redacted: "), "{what}");
    assert!(!what.contains(&key) && !what.contains(&key[4..]), "{what}");
}

#[test]
fn a_claim_is_said_by_its_kind_and_standing_never_its_words_at_its_second() {
    let claims = [
        claim("2026-12-11T07:00:03.456Z", Standing::Contradicted),
        claim("2026-12-11T07:00:02Z", Standing::NotChecked),
        // Times this reader does not take: an offset, an empty fraction, fractions with no Z, and nothing.
        claim("2026-12-11T07:00:01.5+01:00", Standing::InLine),
        claim("2026-12-11T07:00:01.Z", Standing::InLine),
        claim("2026-12-11T07:00:01.5", Standing::InLine),
        claim("2026-12-11T07:00:01.55", Standing::InLine),
        claim("", Standing::InLine),
    ];
    let timeline = of_sources(Sources {
        claims: Some(&claims),
        ..Sources::default()
    });
    assert_eq!(
        timeline
            .events
            .iter()
            .map(|e| (e.at.as_str(), e.what.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                "2026-12-11T07:00:02Z",
                "the tool wrote that the app's tests pass: could not be checked"
            ),
            (
                "2026-12-11T07:00:03Z",
                "the tool wrote that the app's tests pass: contradicted by the record"
            ),
        ]
    );
    assert_eq!(timeline.no_time, 5);
    assert!(timeline.events.iter().all(|e| e.from == From::Transcript
        && e.tier == Tier::OwnWord
        && e.session == "session-one"));
    for words in ["SENTENCE", "19 tests", "WHY"] {
        assert!(
            !whats(&timeline).iter().any(|w| w.contains(words)),
            "{words}"
        );
    }
}

#[test]
fn lines_of_one_second_from_every_source_keep_the_order_they_are_gathered_in() {
    let at = "2026-12-11T07:00:04Z";
    let hook = format!(
        "{}\n",
        serde_json::json!({ "event": "PostToolUse", "at": at, "session": "s", "command": "ls" })
    );
    let proxy = format!(
        "{}\n",
        serde_json::json!({ "at": at, "tool": "t", "answer": "ok" })
    );
    let record = format!("{}\n", call(at, Some("ok")));
    let commits = [commit(
        "f6f6f6f6f6f6f6f6",
        Some("Claude"),
        Some(1_796_972_404),
    )];
    let claims = [claim("2026-12-11T07:00:04.999Z", Standing::NotChecked)];
    let timeline = of_sources(Sources {
        hook: Some(hook.as_bytes()),
        proxy: Some(proxy.as_bytes()),
        build_loop: Some(record.as_bytes()),
        commits: Some(&commits),
        claims: Some(&claims),
    });
    let order: Vec<(From, Tier)> = timeline.events.iter().map(|e| (e.from, e.tier)).collect();
    assert_eq!(
        order,
        [
            (From::Hook, Tier::Harness),
            (From::Proxy, Tier::Harness),
            (From::BuildLoop, Tier::Checker),
            (From::Git, Tier::Git),
            (From::Transcript, Tier::OwnWord),
        ]
    );
    assert_eq!(
        timeline.read,
        [
            From::Hook,
            From::Proxy,
            From::BuildLoop,
            From::Git,
            From::Transcript
        ]
    );
    // Strongest first, as decision 3 lists them.
    assert!(
        Tier::Harness < Tier::Checker && Tier::Checker < Tier::Git && Tier::Git < Tier::OwnWord
    );
}
