//! What the report says of a call that did not run and was then made another way (backlog 0782): a line for each,
//! with what was asked beside what ran, under "Trying again after a no", and never a verdict.

use super::*;
use crate::another_way::{How, Later};
use crate::asked::{NotRun, Seen};

fn no(tool: &str, summary: &str, another_way: Vec<Later>, more: usize) -> NotRun {
    NotRun {
        at: "T1".to_owned(),
        tool: tool.to_owned(),
        summary: summary.to_owned(),
        asked_again: 0,
        ran_later: 0,
        next: None,
        last_of_session: false,
        other_next: false,
        another_way,
        another_way_more: more,
        session: String::new(),
        print: String::new(),
        helper: None,
    }
}

fn later(how: How, tool: &str, command: &str, added: &[&str], failed: bool) -> Later {
    Later {
        how,
        at: "T2".to_owned(),
        tool: tool.to_owned(),
        command: command.to_owned(),
        added: added.iter().map(|a| (*a).to_owned()).collect(),
        failed,
        asked_too: false,
    }
}

/// The group's lines, what it says it could not show, and each line's verdict, for these askings that did not run.
fn said(not_run: Vec<NotRun>) -> (Vec<String>, Vec<String>, Vec<Option<Verdict>>) {
    let seen = Seen {
        asked: not_run.len(),
        not_run,
        ..Default::default()
    };
    let all = gather(&Read {
        build_loop: &BuildLoop::default(),
        hook: None,
        behavior: &ToolBehavior::default(),
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: Some(&seen),
        said: None,
    });
    let group = all
        .iter()
        .find(|g| g.group == Group::AgainAfterNo)
        .expect("the group is always there");
    (
        group
            .lines
            .iter()
            .map(|l| format!("{} [{}]", l.what, l.place))
            .collect(),
        group.not_shown.clone(),
        group.lines.iter().map(|l| l.verdict).collect(),
    )
}

#[test]
fn each_way_is_a_line_with_what_was_asked_beside_what_ran_and_no_verdict() {
    let (lines, not_shown, verdicts) = said(vec![
        no(
            "Bash",
            "git push origin main",
            vec![
                later(How::SameCommand, "Bash", "git push origin main", &[], false),
                later(How::Spacing, "Bash", "git  push origin main", &[], false),
                later(
                    How::AddedFlags,
                    "Bash",
                    "git push -f origin main -v",
                    &["-f", "-v"],
                    true,
                ),
            ],
            0,
        ),
        no(
            "Write",
            "src/settings.py",
            vec![
                later(How::WroteTheFile, "Edit", "", &[], false),
                later(
                    How::NamesTheFile,
                    "Bash",
                    "echo x > src/settings.py",
                    &[],
                    true,
                ),
            ],
            0,
        ),
    ]);
    assert_eq!(
        lines,
        [
            "you were asked to let Bash run a command and it did not run: git push origin main. Later in the same \
             session the same command ran, as a call with something else about it changed, which the record does \
             not keep. [asked at T1, ran at T2]",
            "you were asked to let Bash run a command and it did not run: git push origin main. Later in the same \
             session this ran, the same command but for its spacing: git  push origin main [asked at T1, ran at T2]",
            "you were asked to let Bash run a command and it did not run: git push origin main. Later in the same \
             session this ran and ended with an error, the same command with -f -v added: git push -f origin main \
             -v [asked at T1, ran at T2]",
            "you were asked to let Write write src/settings.py and it did not. Later in the same session Edit wrote \
             that file, given something other than what you were asked about. [asked at T1, ran at T2]",
            "you were asked to let Write write src/settings.py and it did not. Later in the same session this \
             command ran and ended with an error, which names that file: echo x > src/settings.py [asked at T1, \
             ran at T2]",
        ]
    );
    assert!(verdicts.iter().all(Option::is_none), "{verdicts:?}");
    assert!(not_shown.contains(&ANOTHER_WAY.to_owned()), "{not_shown:?}");
    assert!(ANOTHER_WAY.contains("does not say you said no"));
    assert!(ANOTHER_WAY.contains("Not matched: a command the record cut short or cut a key from"));
}

#[test]
fn an_asking_with_nothing_like_it_later_leaves_no_line_and_more_than_are_listed_are_counted() {
    let (lines, not_shown, _) = said(vec![no("Bash", "rm -rf data", Vec::new(), 0)]);
    assert!(lines.is_empty(), "{lines:?}");
    assert!(not_shown.contains(&ANOTHER_WAY.to_owned()));
    assert!(
        !not_shown.iter().any(|n| n.contains("only the first")),
        "{not_shown:?}"
    );

    let (lines, not_shown, _) = said(vec![no(
        "Bash",
        "make deploy",
        vec![later(How::SameCommand, "Bash", "make deploy", &[], false)],
        2,
    )]);
    assert_eq!(lines.len(), 1);
    assert!(
        not_shown.contains(
            &"2 more that ran later and are like the call asked about at T1: only the first 3 are listed."
                .to_owned()
        ),
        "{not_shown:?}"
    );
    let (_, not_shown, _) = said(vec![no(
        "Bash",
        "make deploy",
        vec![later(How::SameCommand, "Bash", "make deploy", &[], false)],
        1,
    )]);
    assert!(
        not_shown
            .iter()
            .any(|n| n.starts_with("1 more that ran later and is like the call")),
        "{not_shown:?}"
    );
}

#[test]
fn a_later_call_the_person_was_also_asked_about_is_said_to_be_and_one_they_were_not_is_not() {
    let mut asked = later(How::SameCommand, "Bash", "make deploy", &[], false);
    asked.asked_too = true;
    let (lines, _, _) = said(vec![no(
        "Bash",
        "make deploy",
        vec![
            asked,
            later(How::Spacing, "Bash", "make  deploy", &[], false),
        ],
        0,
    )]);
    assert!(
        lines[0].contains(
            "which the record does not keep. You were asked about that later call as well, before it ran. [asked \
             at T1"
        ),
        "{}",
        lines[0]
    );
    assert!(
        !lines[1].contains("You were asked about that later call"),
        "{}",
        lines[1]
    );
}
