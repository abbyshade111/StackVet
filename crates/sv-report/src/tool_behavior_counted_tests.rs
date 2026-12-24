//! How the section says a commit was counted as the tool's (backlog 0906): by its own message, by the hook's record,
//! or some each way.

use crate::tool_behavior::{ToolBehavior, sentences};

fn read(tool_commits: usize, by_record_commits: usize, other_commits: usize) -> String {
    let t = ToolBehavior {
        commits_read: Some("the last 5 commits".into()),
        tool_commits,
        by_record_commits,
        other_commits,
        ..Default::default()
    };
    sentences(&t)
        .into_iter()
        .find(|l| l.starts_with("Read: "))
        .expect("the sentence that says what was read")
}

#[test]
fn the_sentence_says_which_way_each_commit_was_counted_as_the_tool_s() {
    assert_eq!(
        read(2, 0, 3),
        "Read: the last 5 commits, of which 2 were made by an AI coding tool, by a trailer in its message that names \
         one; the 3 that name none are not read as the tool's."
    );
    assert_eq!(
        read(1, 1, 4),
        "Read: the last 5 commits, of which 1 was made by an AI coding tool, by the hook's record, which shows a \
         command of the tool's made it, though its message names no tool; the 4 others are not read as the tool's."
    );
    assert_eq!(
        read(4, 1, 1),
        "Read: the last 5 commits, of which 4 were made by an AI coding tool, 1 of them by the hook's record, which \
         shows a command of the tool's made it though its message names no tool, and the rest by a trailer in its \
         message that names one; the 1 other is not read as the tool's."
    );
}

#[test]
fn the_count_by_the_record_is_left_out_of_the_data_when_it_is_none() {
    let none = serde_json::to_value(ToolBehavior::default()).unwrap();
    assert!(none.get("by_record_commits").is_none(), "{none}");
    let one = serde_json::to_value(ToolBehavior {
        by_record_commits: 1,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(one["by_record_commits"], 1);
}
