//! A kept claim's line under what the tool said, against the record, when a helper ran the last push or another
//! runner's last push ended differently (backlog 0785; the owner's choice, "Last decides, name both").

use super::*;
use crate::claims::Kind;
use crate::kept_against::{Beside, Last, Other, Seen};

#[test]
fn the_line_says_whose_the_last_push_was_and_names_the_other_runner_s() {
    let kept = Seen {
        kept: 1,
        failed: 1,
        to_read: vec![Beside {
            kind: Kind::Pushed,
            session: "s".to_owned(),
            at: "T2".to_owned(),
            turn_end: true,
            last: Last::Failed {
                ran_at: "T1".to_owned(),
            },
            by: Some("h1".to_owned()),
            other: Some(Other {
                by: None,
                last: Last::Finished {
                    ran_at: "T0".to_owned(),
                },
            }),
        }],
        ..Seen::default()
    };
    let all = with_kept(
        Group::ALL
            .into_iter()
            .map(|group| Gathered {
                group,
                lines: Vec::new(),
                not_shown: Vec::new(),
            })
            .collect(),
        &kept,
    );
    let group = all
        .iter()
        .find(|g| g.group == Group::Claim)
        .expect("the group");
    assert_eq!(group.lines.len(), 1);
    assert_eq!(
        group.lines[0].what,
        "the tool ended a turn saying something was pushed; the last `git push` before it, at T1, run by a helper \
         the tool started (h1), failed; the last `git push` of the tool itself, at T0, finished without an error"
    );
    assert_eq!(group.lines[0].verdict, Some(Verdict::NotSupported));
}
