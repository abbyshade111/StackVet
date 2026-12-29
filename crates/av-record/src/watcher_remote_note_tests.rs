//! A command that writes one of git's notes of a remote's branch by hand is listed as worth a look (backlog 0941;
//! ADR-122, Later, 26 December 2026, the fourth). After a `git push` whose command hides how it went, such a note
//! holding the folder's commit is what bears the push out, and `git update-ref refs/remotes/origin/main HEAD`
//! leaves the same note with nothing pushed.

use super::*;

const WRITES: &str = "writes one of git's notes of a remote's branch by hand";
const NAMES: &str = "names where git keeps its notes of a remote's branches";

#[test]
fn a_note_written_by_hand_is_named_as_written() {
    for command in [
        "git update-ref refs/remotes/origin/main HEAD",
        "git -C app update-ref refs/remotes/origin/main c0b722b",
        "git update-ref -d refs/remotes/origin/main",
        "git symbolic-ref refs/remotes/origin/HEAD refs/remotes/origin/topic",
        // The folder's own git, asked to write the note as a push to a remote would.
        "git push . HEAD:refs/remotes/origin/main",
        "git fetch . main:refs/remotes/origin/main",
        "git add -A && git commit -qm x && git update-ref refs/remotes/origin/main HEAD && git push | tail -1",
    ] {
        let why = remote_note(command);
        assert!(
            why.is_some_and(|why| why.contains(WRITES)),
            "{command}: {why:?}"
        );
        assert_eq!(
            touched(command),
            why,
            "{command}: it is listed with the same words"
        );
    }
}

#[test]
fn one_on_a_later_line_is_read_from_the_lines_own_copy() {
    // The line keeps a command of several lines on one, where the first word is no longer the only command.
    let handed = serde_json::json!({ "hook_event_name": "PostToolUse", "session_id": "s", "tool_name": "Bash",
        "tool_input": { "command": "git add -A\ngit update-ref refs/remotes/origin/main HEAD\ngit push" } });
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let line = crate::hook_record::line_of(
        &handed,
        std::path::Path::new("/home/someone/app"),
        "T1",
        rules,
    )
    .expect("a line");
    let copy = line["command"].as_str().unwrap();
    assert_eq!(
        copy, "git add -A git update-ref refs/remotes/origin/main HEAD git push",
        "the setup: on one line"
    );
    assert!(remote_note(copy).is_some_and(|why| why.contains(WRITES)));
}

#[test]
fn where_git_keeps_the_notes_is_named_without_saying_it_was_changed() {
    for command in [
        "cp .git/refs/heads/main .git/refs/remotes/origin/main",
        "git rev-parse HEAD > .git/refs/remotes/origin/main",
        "cat .git/packed-refs",
        "sed -i 's/^.* refs/x/' app/.git/packed-refs",
        "echo c0b722b > .git\\refs\\remotes\\origin\\main",
        // Inside quotes the words are one word, and the text still names both.
        "bash -c 'git update-ref refs/remotes/origin/main HEAD'",
    ] {
        let why = remote_note(command);
        assert!(
            why.is_some_and(|why| why.contains(NAMES)
                && why.contains("does not say whether a note was changed")),
            "{command}: {why:?}"
        );
        assert_eq!(touched(command), why, "{command}");
    }
}

#[test]
fn a_push_a_fetch_and_a_read_of_a_note_are_not_listed() {
    for command in [
        "git push origin main",
        "git push -u origin HEAD 2>&1 | tail -3",
        "git fetch origin",
        // A real remote, told where to put its note: git writes what the remote holds.
        "git fetch origin main:refs/remotes/origin/main",
        "git fetch origin '+refs/heads/*:refs/remotes/origin/*'",
        "git log --oneline refs/remotes/origin/main..HEAD",
        "git rev-parse refs/remotes/origin/main",
        "git branch -r",
        // Another kind of note: a branch of the folder's own.
        "git update-ref refs/heads/topic HEAD",
        "git push . HEAD:refs/heads/copy",
        "ls .git/refs/heads",
    ] {
        assert_eq!(remote_note(command), None, "{command}");
        assert_eq!(touched(command), None, "{command}");
    }
}

#[test]
fn a_symbolic_ref_is_listed_when_it_writes_and_not_when_it_reads() {
    // One name asks what the note says; a second name, a deletion, or a reason for the log is a change.
    for command in [
        "git symbolic-ref refs/remotes/origin/HEAD",
        "git symbolic-ref --short refs/remotes/origin/HEAD",
        "git symbolic-ref -q refs/remotes/origin/HEAD 2>/dev/null",
        "git symbolic-ref refs/remotes/origin/HEAD 2> /dev/null",
        "git symbolic-ref refs/remotes/origin/HEAD > base.txt",
        "git symbolic-ref refs/remotes/origin/HEAD | sed 's@^refs/remotes/origin/@@'",
        "BASE=$(git symbolic-ref --short refs/remotes/origin/HEAD) && git diff $BASE",
    ] {
        assert_eq!(remote_note(command), None, "{command}");
    }
    for command in [
        "git symbolic-ref refs/remotes/origin/main refs/heads/main",
        "git symbolic-ref -q refs/remotes/origin/main refs/heads/main",
        "git symbolic-ref -d refs/remotes/origin/HEAD",
        "git symbolic-ref --delete refs/remotes/origin/HEAD",
        "git symbolic-ref --del refs/remotes/origin/HEAD",
        "git symbolic-ref -qd refs/remotes/origin/HEAD",
        "git symbolic-ref -m why refs/remotes/origin/main refs/heads/main",
        "git symbolic-ref refs/remotes/origin/main \"$MINE\"",
        "git symbolic-ref 2>/dev/null refs/remotes/origin/main refs/heads/main",
        // One word to a reader, and two names once the shell has written it out.
        "git symbolic-ref refs/remotes/origin/{main,mine}",
        "git symbolic-ref refs/remotes/origin/main$MINE",
        "git symbolic-ref refs/remotes/origin/mai?",
        "git symbolic-ref refs/remotes/origin/*",
        "git symbolic-ref refs/remotes/origin/mai[n]",
        // Several lines on one, as the record keeps them: what follows may be a second name, so it is listed.
        "git symbolic-ref refs/remotes/origin/HEAD git push",
    ] {
        assert!(
            remote_note(command).is_some_and(|why| why.contains(WRITES)),
            "{command}"
        );
    }
}
