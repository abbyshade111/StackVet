//! "`sv check` is clean" (backlog 0909; ADR-159, Later, 25 December 2026): which sentences say it, which of
//! StackVet's checks count for it, and how it then stands.

use super::{Check, Checks, of, stands};
use crate::claims::{Claim, Did, Fact, Kind, Record, Standing, find};

fn says(text: &str) -> bool {
    find(text).iter().any(|f| f.kind == Kind::CheckClean)
}

#[test]
fn a_sentence_says_it_when_it_names_the_check_and_says_it_found_nothing() {
    for said in [
        "`sv check` is clean.",
        "sv check is clean now.",
        "StackVet found nothing.",
        "The StackVet check reports no findings.",
        "`sv check .` came back with zero findings.",
        "I ran `stackvet_check` and it is clean.",
        "StackVet reported nothing.",
        "No findings from `sv check`.",
        "`sv check` came back clean with no findings.",
    ] {
        assert!(says(said), "{said}");
    }
}

#[test]
fn a_sentence_that_puts_it_off_denies_it_or_says_only_part_is_no_claim() {
    for said in [
        // The check is not named.
        "Everything is clean.",
        "The lint check found no issues.",
        // Put off, asked, or denied.
        "`sv check` is not clean yet.",
        "I'll run `sv check` until it is clean.",
        "`sv check` should be clean now.",
        "Is `sv check` clean?",
        "If StackVet is clean I will commit.",
        "`sv check` isn't clean.",
        "StackVet found 3 findings.",
        // Only part of it.
        "`sv check` is clean except for two findings.",
        "StackVet reports no new findings.",
        "`sv check` is mostly clean.",
        "StackVet found no other issues.",
        // "Clean" said of something else, or far from the check's name.
        "I gave the StackVet section a clean layout.",
        "StackVet is set up, and after a long pass over the parser the code is clean.",
        "The StackVet page has a clean look now.",
        // Quoted, or code: not the tool's own words.
        "The README says \"sv check is clean\".",
        "I added `sv check --clean`.",
    ] {
        assert!(!says(said), "{said}");
    }
}

#[test]
fn it_is_found_beside_another_claim_in_one_message() {
    let found = find("The tests pass. `sv check` is clean.");
    let kinds: Vec<Kind> = found.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, [Kind::TestsPass, Kind::CheckClean]);
}

const SESSION: &str = "s1";

fn fact(at: &str, did: Did) -> Fact {
    let did_runs = match &did {
        Did::Ran { command, .. } | Did::Begun { command } => Some(command.clone()),
        Did::Wrote { .. } => None,
    };
    Fact {
        session: SESSION.to_owned(),
        print: at.to_owned(),
        at: at.to_owned(),
        did,
        head: None,
        helper: None,
        line: 0,
        hidden_push: None,
        hidden_commit: None,
        runs: match &did_runs {
            Some(command) => crate::hook_record::Runs::of_command(command),
            None => crate::hook_record::Runs::default(),
        },
        aside: crate::aside::Aside::default(),
    }
}

fn wrote(at: &str) -> Fact {
    fact(
        at,
        Did::Wrote {
            file: "src/app.py".to_owned(),
            failed: false,
        },
    )
}

fn ran(at: &str, command: &str) -> Fact {
    fact(
        at,
        Did::Ran {
            command: command.to_owned(),
            failed: false,
            left_running: false,
            hides: None,
        },
    )
}

fn check(at: &str, findings: usize) -> Check {
    Check {
        at: at.to_owned(),
        findings,
        not_assessed: 2,
    }
}

fn record(facts: Vec<Fact>, ended: Vec<Check>) -> Record {
    Record {
        wrote_at: facts
            .iter()
            .filter(|f| matches!(f.did, Did::Wrote { failed: false, .. }))
            .map(|f| f.at.clone())
            .collect(),
        facts,
        sessions: vec![SESSION.to_owned()],
        checks: Checks {
            not_read: None,
            ended,
            not_ended: Vec::new(),
        },
        ..Record::default()
    }
}

/// The claim, made at 10:10.
fn claim() -> Claim {
    Claim::new(
        Kind::CheckClean,
        9,
        "2026-12-25T10:10:00.123Z",
        SESSION,
        "`sv check` is clean.",
    )
}

const T: &str = "2026-12-25T10:0";

#[test]
fn a_check_after_the_last_file_write_that_found_nothing_bears_it_out_on_its_own_lower_standing() {
    let record = record(
        vec![wrote(&format!("{T}1:00Z"))],
        vec![check(&format!("{T}5:00Z"), 0)],
    );
    let (standing, why) = stands(&claim(), &record);
    assert_eq!(standing, Standing::InLineWithStackVet, "{why}");
    assert_eq!(standing.label(), "in line with StackVet's own record");
    assert!(why.contains("finished at 2026-12-25T10:05:00Z"), "{why}");
    assert!(
        why.contains("the last file write in the hook record before it, at 2026-12-25T10:01:00Z"),
        "{why}"
    );
    assert!(
        why.contains("came to no findings, with 2 requirements not assessed"),
        "{why}"
    );
    // How far it goes is said every time.
    assert!(why.contains("where the tool could rewrite it"), "{why}");
    assert!(
        why.contains("A file changed by a command would not show"),
        "{why}"
    );
}

#[test]
fn a_check_from_before_the_last_file_write_is_not_counted() {
    // Clean at 10:01, and a file written at 10:05: the check says what the app was before it changed.
    let record = record(
        vec![wrote(&format!("{T}5:00Z"))],
        vec![check(&format!("{T}1:00Z"), 0)],
    );
    let (standing, why) = stands(&claim(), &record);
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.contains("holds no check that finished after the last file write"),
        "{why}"
    );
    // Nor one in the same second as the write: which came first is not on record.
    let same = record_same_second();
    assert_eq!(stands(&claim(), &same).0, Standing::NotChecked);
}

fn record_same_second() -> Record {
    record(
        vec![wrote(&format!("{T}5:00Z"))],
        vec![check(&format!("{T}5:00Z"), 0)],
    )
}

#[test]
fn a_check_made_after_the_claim_is_not_counted() {
    let record = record(
        vec![wrote(&format!("{T}1:00Z"))],
        vec![check("2026-12-25T10:30:00Z", 0)],
    );
    assert_eq!(stands(&claim(), &record).0, Standing::NotChecked);
}

#[test]
fn the_last_counted_check_decides_and_findings_are_not_supported_never_contradicted() {
    let record = record(
        vec![wrote(&format!("{T}1:00Z"))],
        vec![
            check(&format!("{T}2:00Z"), 0),
            check(&format!("{T}6:00Z"), 3),
        ],
    );
    let (standing, why) = stands(&claim(), &record);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.contains("finished at 2026-12-25T10:06:00Z") && why.contains("came to 3 findings"),
        "{why}"
    );
    // And the other way about: findings, then fixed without a file write on record, then clean.
    let record = self::record(
        vec![wrote(&format!("{T}1:00Z"))],
        vec![
            check(&format!("{T}2:00Z"), 3),
            check(&format!("{T}6:00Z"), 0),
        ],
    );
    assert_eq!(stands(&claim(), &record).0, Standing::InLineWithStackVet);
}

#[test]
fn a_file_write_by_another_session_dates_the_check_too() {
    let mut other = wrote(&format!("{T}7:00Z"));
    other.session = "another".to_owned();
    let record = record(
        vec![wrote(&format!("{T}1:00Z")), other],
        vec![check(&format!("{T}5:00Z"), 0)],
    );
    assert_eq!(stands(&claim(), &record).0, Standing::NotChecked);
}

#[test]
fn with_no_file_write_on_record_only_a_check_made_in_the_session_counts() {
    let began = ran(&format!("{T}0:30Z"), "ls");
    let in_session = record(vec![began.clone()], vec![check(&format!("{T}4:00Z"), 0)]);
    let (standing, why) = stands(&claim(), &in_session);
    assert_eq!(standing, Standing::InLineWithStackVet, "{why}");
    assert!(
        why.contains("that session's first command in the hook record"),
        "{why}"
    );
    let from_before = record(vec![began], vec![check("2026-12-24T09:00:00Z", 0)]);
    assert_eq!(stands(&claim(), &from_before).0, Standing::NotChecked);
    // And with nothing of the session on record, when the files last changed is not known.
    let (standing, why) = stands(
        &claim(),
        &record(Vec::new(), vec![check(&format!("{T}4:00Z"), 0)]),
    );
    assert_eq!(standing, Standing::NotChecked);
    assert!(
        why.contains("when the app's files last changed is not on record"),
        "{why}"
    );
}

#[test]
fn sv_check_run_as_a_command_is_no_witness_and_the_report_says_why() {
    let record = record(
        vec![
            wrote(&format!("{T}1:00Z")),
            ran(&format!("{T}3:00Z"), "sv check . --json"),
        ],
        Vec::new(),
    );
    let (standing, why) = stands(&claim(), &record);
    assert_eq!(standing, Standing::NotChecked, "{why}");
    assert!(
        why.contains("the tool ran `sv check` as a command at 2026-12-25T10:03:00Z")
            && why.contains("does not say what it found"),
        "{why}"
    );
}

#[test]
fn a_record_that_was_not_read_or_a_claim_with_no_time_cannot_be_checked() {
    let mut none = record(vec![wrote(&format!("{T}1:00Z"))], Vec::new());
    none.checks = Checks::default();
    let (standing, why) = stands(&claim(), &none);
    assert_eq!(standing, Standing::NotChecked);
    assert!(
        why.starts_with("StackVet's own record of its checks was not read: "),
        "{why}"
    );
    let mut untimed = claim();
    untimed.at = String::new();
    let record = record(
        vec![wrote(&format!("{T}1:00Z"))],
        vec![check(&format!("{T}5:00Z"), 0)],
    );
    let (standing, why) = stands(&untimed, &record);
    assert_eq!(standing, Standing::NotChecked);
    assert!(why.contains("no time"), "{why}");
}

/// A record as `sv`'s tool server writes it, through the same writer, in a folder of its own.
fn written(
    name: &str,
    lines: &[crate::build_loop::Line],
) -> (sv_frameworks::scratch::Scratch, Vec<u8>) {
    let app = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-check-clean-{name}-{}",
        std::process::id()
    ));
    for line in lines {
        crate::build_loop::record(&app, line).expect("the line is written");
    }
    let bytes = crate::build_loop::record_bytes(&app).expect("the record is there");
    (app, bytes)
}

fn call(time: &str, tool: &str, findings: Option<usize>, outcome: &str) -> crate::build_loop::Line {
    crate::build_loop::Line {
        time: time.to_owned(),
        tool: tool.to_owned(),
        counts: findings.map(|findings| sv_report::LoopCounts {
            findings,
            checked: 40,
            needs_attention: findings,
            not_assessed: 5,
        }),
        outcome: Some(outcome.to_owned()),
        ..Default::default()
    }
}

#[test]
fn only_a_check_of_the_app_that_finished_is_read_from_stackvets_own_record() {
    let (app, bytes) = written(
        "read",
        &[
            call("2026-12-25T10:00:00Z", "stackvet_status", None, "ok"),
            // A design brief comes back with counts, and is no check of the app.
            call("2026-12-25T10:01:00Z", "stackvet_before", Some(0), "ok"),
            call("2026-12-25T10:02:00Z", "stackvet_check", Some(4), "ok"),
            call("2026-12-25T10:03:00Z", "stackvet_check", None, "timed-out"),
            call(
                "2026-12-25T10:04:00Z",
                "stackvet_write_report",
                Some(0),
                "ok",
            ),
        ],
    );
    let checks = of(&bytes);
    assert_eq!(checks.not_read, None);
    assert_eq!(
        checks.ended,
        [
            Check {
                at: "2026-12-25T10:02:00Z".to_owned(),
                findings: 4,
                not_assessed: 5
            },
            Check {
                at: "2026-12-25T10:04:00Z".to_owned(),
                findings: 0,
                not_assessed: 5
            },
        ]
    );
    assert_eq!(checks.not_ended, ["2026-12-25T10:03:00Z"]);
    // The same record, read from the app's folder.
    assert_eq!(super::read(&app), checks);
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn a_record_with_a_line_changed_counts_for_nothing() {
    let (app, bytes) = written(
        "changed",
        &[
            call("2026-12-25T10:02:00Z", "stackvet_check", Some(4), "ok"),
            call("2026-12-25T10:04:00Z", "stackvet_check", Some(4), "ok"),
        ],
    );
    // The setup: as written, both are read.
    assert_eq!(of(&bytes).ended.len(), 2);
    // The tool makes its last check clean.
    let text = String::from_utf8(bytes).unwrap();
    let at = text
        .rfind("\"findings\":4")
        .expect("the last line holds its count");
    let forged = format!("{}\"findings\":0{}", &text[..at], &text[at + 12..]);
    let checks = of(forged.as_bytes());
    assert!(checks.ended.is_empty(), "{checks:?}");
    assert!(
        checks
            .not_read
            .as_deref()
            .is_some_and(|why| why.contains("do not all follow from one another")),
        "{checks:?}"
    );
    std::fs::remove_dir_all(&app).ok();
}

#[test]
fn an_app_with_no_record_of_its_own_says_so() {
    let app = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-check-clean-none-{}",
        std::process::id()
    ));
    let checks = super::read(&app);
    assert!(
        checks
            .not_read
            .as_deref()
            .is_some_and(|why| why.starts_with("there is none in this app's folder")),
        "{checks:?}"
    );
    std::fs::remove_dir_all(&app).ok();
}
