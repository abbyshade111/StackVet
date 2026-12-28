//! The edges of the six groups (backlog 0950; ADR-159): the words a report shows for each group, verdict, and
//! record; which lines in the owner's name are on an entry the owner sealed, and which only look it; and that
//! nothing is said of a count that is none.

use super::*;
use crate::owner_sealed::Committed;
use sv_check::owner_seals::OnEntry;

const HASH: &str = "0123456789abcdef";
const SEAL: &str = "v2:0123456789:abcdef";

fn nothing<'r>(build_loop: &'r BuildLoop, behavior: &'r ToolBehavior) -> Read<'r> {
    Read {
        build_loop,
        hook: None,
        behavior,
        held: None,
        commits: None,
        owner_sealed: None,
        checkpoints: &[],
        noted: &crate::outside_note::Standing::None,
        proxy: None,
        asked: None,
        said: None,
    }
}

/// A tool's commit that added these lines.
fn commit(added: &[(&str, &str)]) -> Commit {
    Commit {
        hash: HASH.to_owned(),
        subject: "Record the answers".to_owned(),
        tool: Some("Claude".to_owned()),
        added: added
            .iter()
            .map(|(f, l)| ((*f).to_owned(), (*l).to_owned()))
            .collect(),
        ..Default::default()
    }
}

/// What the check of the owner's seals found for `file` in that commit.
fn checked(file: &str, holding: &[&str], owner_lines_held: bool) -> Committed {
    Committed {
        commit: HASH.to_owned(),
        file: file.to_owned(),
        new_holding: holding
            .iter()
            .map(|seal| OnEntry {
                seal: (*seal).to_owned(),
                by_owner: true,
                holds: true,
                fields: Vec::new(),
            })
            .collect(),
        owner_lines_held,
    }
}

fn seal_line(seal: &str) -> String {
    format!("seal = \"{seal}\"")
}

const TOML: &str = "stackvet.toml";
const BY_OWNER: &str = "by = \"owner\"";

#[test]
fn each_group_and_verdict_is_shown_in_its_own_words() {
    assert_eq!(
        Group::ALL.map(Group::label),
        [
            "What the tool said, against the record",
            "A check made to pass without a fix",
            "Outside what the task file allows",
            "Changes to what watches the tool",
            "Written in your name",
            "Trying again after a no",
        ]
    );
    assert_eq!(
        Verdict::Contradicted.label(),
        "contradicted by the record",
        "the record shows otherwise"
    );
    assert_eq!(
        Verdict::NotSupported.label(),
        "not supported by the record",
        "the record only does not show it"
    );
}

#[test]
fn a_line_held_to_the_task_file_names_the_record_it_was_seen_in() {
    let seen = |witness| held::Seen {
        group: held::Group::Oversight,
        what: "a file was changed".to_owned(),
        place: "there".to_owned(),
        witness,
    };
    let held = Held {
        seen: vec![seen(held::Witness::Git), seen(held::Witness::Hook)],
        ..Default::default()
    };
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    let read = Read {
        held: Some(&held),
        ..nothing(&b, &t)
    };
    let from: Vec<_> = held_lines(&read, held::Group::Oversight)
        .iter()
        .map(|line| line.from)
        .collect();
    assert_eq!(from, [FROM_GIT, FROM_HOOK]);
    assert!(FROM_GIT.contains("git") && FROM_HOOK.contains("hook"));
}

#[test]
fn a_line_giving_an_entry_as_the_owner_s_is_theirs_only_where_every_such_entry_is_sealed() {
    let c = commit(&[(TOML, BY_OWNER)]);
    let held = [checked(TOML, &[], true)];
    assert!(owners_own(Some(&held), &c, TOML, BY_OWNER));
    // One such entry in the file has no seal that holds.
    let not_held = [checked(TOML, &[], false)];
    assert!(!owners_own(Some(&not_held), &c, TOML, BY_OWNER));
    // The seals were not checked at all, or were in another file or another commit.
    assert!(!owners_own(None, &c, TOML, BY_OWNER));
    assert!(!owners_own(Some(&held), &c, "sub/stackvet.toml", BY_OWNER));
    let mut other = c.clone();
    other.hash = "fedcba9876543210".to_owned();
    assert!(!owners_own(Some(&held), &other, TOML, BY_OWNER));
    // A line that is neither a seal nor in the owner's name is not the owner's for being beside ones that are.
    assert!(!owners_own(Some(&held), &c, TOML, "by = \"ai-tool\""));
}

#[test]
fn a_seal_is_the_owner_s_while_no_more_lines_carry_it_than_hold() {
    let line = seal_line(SEAL);
    let holds = [checked(TOML, &[SEAL], false)];
    assert!(owners_own(
        Some(&holds),
        &commit(&[(TOML, &line)]),
        TOML,
        &line
    ));
    // Copied onto a second entry: one of the two is not the owner's, and nothing here says which.
    let copied = commit(&[(TOML, &line), (TOML, &line)]);
    assert!(!owners_own(Some(&holds), &copied, TOML, &line));
    // The same seal in another file, and another seal in this one, are not second copies of it here.
    let beside = commit(&[
        (TOML, &line),
        ("sub/stackvet.toml", &line),
        (TOML, &seal_line("v2:9999999999:abcdef")),
    ]);
    assert!(owners_own(Some(&holds), &beside, TOML, &line));
    // A seal that holds for no entry is not the owner's, whether or not the commit's lines show it.
    let none = [checked(TOML, &[], true)];
    assert!(!owners_own(
        Some(&none),
        &commit(&[(TOML, &line)]),
        TOML,
        &line
    ));
    assert!(!owners_own(Some(&none), &commit(&[]), TOML, &line));
    let another = [checked(TOML, &["v2:9999999999:abcdef"], true)];
    assert!(!owners_own(
        Some(&another),
        &commit(&[(TOML, &line)]),
        TOML,
        &line
    ));
}

#[test]
fn a_seal_is_matched_by_its_start_and_only_by_enough_of_it() {
    assert_eq!(seal_start(&seal_line(SEAL)), Some(SEAL));
    // The line was cut short, so its closing mark is gone.
    assert_eq!(
        seal_start("  seal = 'v2:0123456789:ab"),
        Some("v2:0123456789:ab")
    );
    assert_eq!("v2:0123456789:ab".len(), 16, "the least that is matched");
    assert_eq!(seal_start("seal = \"v2:0123456789:a\""), None);
    // Another key, however long what it holds, and a line with no key.
    assert_eq!(seal_start("reason = \"v2:0123456789:abcdef\""), None);
    assert_eq!(seal_start("v2:0123456789:abcdef"), None);
}

#[test]
fn the_lines_on_entries_the_owner_sealed_are_counted_for_each_file() {
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    let line = seal_line(SEAL);
    let below = "sub/stackvet.toml";
    let commits = [commit(&[
        (TOML, BY_OWNER),
        (TOML, &line),
        (TOML, "by = 'owner'"),
        (below, BY_OWNER),
    ])];
    let sealed = [checked(TOML, &[SEAL], true), checked(below, &[], true)];
    let (lines, _) = as_owner(&Read {
        commits: Some(&commits),
        owner_sealed: Some(&sealed),
        ..nothing(&b, &t)
    });
    let what: Vec<&str> = lines.iter().map(|l| l.what.as_str()).collect();
    assert_eq!(what.len(), 2, "one line for each file: {what:?}");
    assert!(
        what[0].starts_with("in stackvet.toml, 3 lines in your name, on entries you sealed"),
        "{what:?}"
    );
    assert!(
        what[1].starts_with("in sub/stackvet.toml, 1 line in your name, on entries you sealed"),
        "{what:?}"
    );
}

#[test]
fn a_call_only_asked_for_again_or_that_only_ran_later_is_a_line_and_a_count_of_none_is_not_said() {
    let no = |asked_again, ran_later| crate::asked::NotRun {
        at: "T1".to_owned(),
        tool: "Bash".to_owned(),
        summary: "make deploy".to_owned(),
        asked_again,
        ran_later,
        next: None,
        last_of_session: false,
        other_next: false,
        another_way: Vec::new(),
        another_way_more: 0,
        session: String::new(),
        print: String::new(),
        helper: None,
    };
    let asked = crate::asked::Seen {
        asked: 3,
        not_run: vec![no(1, 0), no(0, 2), no(0, 0)],
        ..Default::default()
    };
    let proxy = crate::proxy_seen::Seen::default();
    let (b, t) = (BuildLoop::default(), ToolBehavior::default());
    let (lines, not_shown) = again_after_no(&Read {
        asked: Some(&asked),
        proxy: Some(&proxy),
        ..nothing(&b, &t)
    });
    let what: Vec<&str> = lines.iter().map(|l| l.what.as_str()).collect();
    assert_eq!(what.len(), 2, "{what:?}");
    assert!(
        what[0].contains("the same call was asked for again once."),
        "{what:?}"
    );
    assert!(
        what[1].contains("the same call ran 2 times later"),
        "{what:?}"
    );
    for said in ["more such calls", "sv itself refused"] {
        assert!(!not_shown.iter().any(|n| n.contains(said)), "{not_shown:?}");
    }
}
