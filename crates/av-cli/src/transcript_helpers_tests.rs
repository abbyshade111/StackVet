//! What the report says of the helpers' files (backlog 0785; ADR-159, Later, 11 December 2026, "reading the files
//! of the helpers a session started"): where they were looked for, which were read and which were not and why, and
//! each helper's claims, as the helper's and never the tool's.

use super::*;
use av_record::claims::{Claim, Kind};
use av_record::transcript::HelperFiles;

const APP: &str = "/work/app";

fn seen(messages: usize) -> Seen {
    Seen {
        lines: 12,
        tool_lines: 3,
        messages,
        calls: 2,
        order_kept: true,
        ..Default::default()
    }
}

fn read_with(helpers: Helpers) -> Transcript {
    Transcript::Read {
        file: PathBuf::from("/somewhere/s.jsonl"),
        picked: false,
        seen: Box::new(seen(4)),
        claims: Vec::new(),
        helpers,
    }
}

fn said(read: &Transcript) -> String {
    lines(read, Path::new(APP), None).join("\n")
}

fn files(found: &[&str], missing: &[&str], not_named: usize) -> HelperFiles {
    let folder = PathBuf::from("/somewhere/s/subagents");
    HelperFiles {
        found: found
            .iter()
            .map(|id| ((*id).to_owned(), folder.join(format!("agent-{id}.jsonl"))))
            .collect(),
        folder,
        missing: missing.iter().map(|id| (*id).to_owned()).collect(),
        not_named,
        ..HelperFiles::default()
    }
}

fn helper(id: &str, seen: Seen, claims: Vec<Judged>) -> Helper {
    Helper {
        id: id.to_owned(),
        file: PathBuf::from(format!("/somewhere/s/subagents/agent-{id}.jsonl")),
        seen: Box::new(seen),
        claims,
    }
}

#[test]
fn a_session_that_started_no_helper_says_nothing_of_helpers() {
    let text = said(&read_with(Helpers::default()));
    assert!(!text.contains("Helpers:"), "{text}");
}

#[test]
fn each_helper_s_file_is_said_with_where_it_was_looked_for_and_its_claims_are_the_helper_s() {
    let claim = Judged {
        claim: Claim::new(Kind::TestsPass, 3, "T", "session-one", "All 3 tests pass."),
        standing: Standing::Contradicted,
        why: "the last test command before it, at T0, failed".to_owned(),
        git: None,
        noted_commit: None,
        helper: Some("a1b2c3".to_owned()),
    };
    let helpers = Helpers {
        files: Some(files(&["a1b2c3"], &["gone99"], 2)),
        read: vec![helper("a1b2c3", seen(1), vec![claim])],
    };
    let text = said(&read_with(helpers));
    assert!(
        text.contains("Helpers: the session's file says the tool started 2 helpers."),
        "{text}"
    );
    assert!(
        text.contains("one folder only, /somewhere/s/subagents"),
        "{text}"
    );
    assert!(
        text.contains("Named in the session's file and with no file there, so not read: gone99."),
        "{text}"
    );
    assert!(
        text.contains("Files there of 2 helpers the session's file does not name: not opened"),
        "{text}"
    );
    assert!(
        text.contains("Helper a1b2c3: /somewhere/s/subagents/agent-a1b2c3.jsonl"),
        "{text}"
    );
    assert!(text.contains("none is counted as the tool's"), "{text}");
    assert!(
        text.contains(
            "- Line 3, T: the helper said that the app's tests pass. Contradicted by the record: the last test \
             command before it, at T0, failed. In its words: \"All 3 tests pass.\""
        ),
        "{text}"
    );
    // The session's own part still speaks of the tool.
    assert!(
        !text.contains("the tool said that the app's tests pass"),
        "{text}"
    );
}

#[test]
fn a_helper_s_file_that_was_refused_or_held_nothing_readable_is_said_as_that() {
    let refused = Seen {
        not_read: Some(
            "it is a link to somewhere else, and av does not read through one".to_owned(),
        ),
        ..Default::default()
    };
    let helpers = Helpers {
        files: Some(files(&["a1b2c3", "d4e5f6"], &[], 0)),
        read: vec![
            helper("a1b2c3", refused, Vec::new()),
            helper("d4e5f6", seen(0), Vec::new()),
        ],
    };
    let text = said(&read_with(helpers));
    assert!(
        text.contains(
            "Not read: it is a link to somewhere else, and av does not read through one."
        ),
        "{text}"
    );
    assert!(
        text.contains("That is \"could not be read\", not \"the helper said nothing\""),
        "{text}"
    );
}

#[test]
fn a_folder_not_looked_in_reads_no_helper_and_says_why() {
    let mut not_looked = files(&[], &["a1b2c3"], 0);
    not_looked.not_looked_in = Some("there is no such folder".to_owned());
    let helpers = Helpers {
        files: Some(not_looked),
        read: Vec::new(),
    };
    let text = said(&read_with(helpers));
    assert!(
        text.contains("No helper's file was read: the folder was not looked in, because there is no such folder."),
        "{text}"
    );
    assert!(!text.contains("with no file there"), "{text}");
}

#[test]
fn the_json_holds_each_helper_with_its_claims() {
    let helpers = Helpers {
        files: Some(files(&["a1b2c3"], &[], 0)),
        read: vec![helper("a1b2c3", seen(1), Vec::new())],
    };
    let value = json(&read_with(helpers), Path::new(APP), None);
    assert_eq!(value["helpers"][0]["helper"], "a1b2c3");
    assert_eq!(value["helper_files"]["folder"], "/somewhere/s/subagents");
    assert!(
        value["helpers"][0]["claims"]
            .as_array()
            .is_some_and(Vec::is_empty)
    );
}
