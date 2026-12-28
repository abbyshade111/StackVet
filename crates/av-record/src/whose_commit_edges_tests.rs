//! Two edges of whose a commit is (backlog 0962; ADR-122): an option of git's own before what it is told to do, and
//! the record found where it is kept.

use super::*;
use crate::state_home_for_tests::StateHome;

#[test]
fn an_option_of_git_s_own_is_passed_over_to_what_it_is_told_to_do() {
    assert!(only_commit_moves("git commit -m x"), "the setup");
    assert!(only_commit_moves("git --no-pager commit -m x"));
    assert!(only_commit_moves("git --no-pager -C app commit -m x"));
    assert!(!only_commit_moves("git --no-pager pull"));
    assert!(!only_commit_moves("git --version"));
}

#[test]
fn the_commits_a_record_notes_are_read_from_where_it_is_kept() {
    let state = StateHome::new("whose-for");
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let (before, after) = ("a".repeat(40), "b".repeat(40));
    let line = |event: &str, head: &str| {
        let handed = serde_json::json!({
            "hook_event_name": event, "session_id": "s", "tool_name": "Bash",
            "tool_input": { "command": "git commit -m x" },
        });
        let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
        let mut line = hook_record::line_of(&handed, &app, "T", rules).expect("a line");
        line[hook_record::HEAD] = head.into();
        line
    };
    let path = hook_record::record_of(&app).expect("the setup: a place for the record");
    for line in [line("PreToolUse", &before), line("PostToolUse", &after)] {
        hook_record::append(&path, line).unwrap();
    }
    assert_eq!(noted_for(&app), BTreeMap::from([(after, before)]));
}
