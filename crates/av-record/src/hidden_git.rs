//! A `git push` or a `git commit` written so that its command ends without an error whatever it did, and what the
//! hook noted that shows how it went all the same (backlog 0861; ADR-122, Later, 26 December 2026).
//!
//! `git push 2>&1 | tail -3` ends as `tail` does. Until 26 December 2026 the record's readers took that ending for
//! the push's, so "I pushed it" was in line with the record after a push that was refused. The ending is no longer
//! taken. What stands in its place is a note the hook made at the time:
//!
//! - **For a push,** whether one of the folder's own notes of a remote's branch held the commit the folder stood at
//!   when the hook looked after the command (`hook_record::note_remote`). A push that lands leaves such a note; one
//!   that is refused does not. The hook asks no remote, so this is what the folder's git holds, and a fetch can
//!   leave the same note.
//! - **For a commit,** the commit the folder stood at before the command and after it, which the hook has noted
//!   since 24 December 2026 (`hook_record::note_head`): a different one after, from a command that asks git for
//!   nothing else that can move the branch, is a commit made.
//!
//! Without a note there is nothing to go by, and the claim is not supported by the record. It is never contradicted
//! by this: the push may well have landed.

use crate::hook_line::HookLine;
use crate::hook_record::{self, Hides};

/// What the hook's notes show of a push or a commit whose ending its command hides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shown {
    /// After the push, a note of a remote's branch held the commit the folder stood at.
    RemoteHolds { head: String },
    /// The same, after a command of the same session, at `at`, that writes such a note by hand or names where git
    /// keeps them (`crate::watcher::remote_note`; backlog 0941): the note no longer shows a push.
    RemoteHoldsByHand { head: String, at: String },
    /// After the push, none did.
    RemoteLacks { head: String },
    /// The folder stood at another commit after the command than before it, and the commit is the only thing the
    /// command asks of git that can move the branch.
    Moved { before: String, after: String },
    /// It stood at another commit, and the command asks git for something else that can move the branch, or was
    /// cut short on the line, so the move cannot be put down to the commit.
    MovedAnotherWay { before: String, after: String },
    /// The folder stood at the same commit before and after.
    Stayed { at: String },
    /// The hook kept no note to go by: a record from before it kept one, or git could not say.
    NoNote,
}

/// A push or a commit whose ending its command hides: why, and what the hook's notes show of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hidden {
    pub hides: Hides,
    pub shown: Shown,
}

/// The first seven characters of a commit's name, as git shortens one. The name was checked to be a full one.
fn brief(name: &str) -> &str {
    name.get(..7).unwrap_or(name)
}

impl Hidden {
    /// Of the `git push` on `line`, the line written after a command: `None` when the command does not push, or
    /// the push's ending is the command's own.
    pub fn of_push(line: &HookLine) -> Option<Hidden> {
        let hides = Hides::of_git(line, "push")?;
        let shown = match hook_record::remote_note_of(line) {
            Some((head, true)) => Shown::RemoteHolds { head },
            Some((head, false)) => Shown::RemoteLacks { head },
            None => Shown::NoNote,
        };
        Some(Hidden { hides, shown })
    }

    /// The same, when a command of the same session, at `by_hand`, wrote one of git's notes of a remote's branch
    /// by hand, or named where git keeps them, before the push or in the push's own command (backlog 0941). A
    /// note that holds the commit then bears nothing out. Anything else the notes show is left as it is.
    pub fn after_a_note_by_hand(mut self, by_hand: Option<&str>) -> Hidden {
        if let (Shown::RemoteHolds { head }, Some(at)) = (&self.shown, by_hand) {
            self.shown = Shown::RemoteHoldsByHand {
                head: head.clone(),
                at: at.to_owned(),
            };
        }
        self
    }

    /// Of the `git commit` on `line`, with the commit the hook noted on the line written before the same call.
    pub fn of_commit(line: &HookLine, before: Option<&str>) -> Option<Hidden> {
        let hides = Hides::of_git(line, "commit")?;
        let shown = match (before, hook_record::head_of(line)) {
            (Some(before), Some(after)) if before == after => Shown::Stayed { at: after },
            (Some(before), Some(after)) => {
                let (before, after) = (before.to_owned(), after);
                if line
                    .command
                    .as_deref()
                    .is_some_and(crate::whose_commit::only_commit_moves)
                {
                    Shown::Moved { before, after }
                } else {
                    Shown::MovedAnotherWay { before, after }
                }
            }
            _ => Shown::NoNote,
        };
        Some(Hidden { hides, shown })
    }

    /// Whether the hook's notes bear out that the push or the commit was made.
    pub fn borne_out(&self) -> bool {
        matches!(self.shown, Shown::RemoteHolds { .. } | Shown::Moved { .. })
    }

    /// What to say of it, to follow "the last `git push` before it, at 10:02,".
    pub fn words(&self, verb: &str) -> String {
        let shown = match &self.shown {
            Shown::RemoteHolds { head } => format!(
                "when the hook looked after it, one of this folder's notes of a remote's branch held the commit the \
                 folder stood at ({}), as the last push or fetch left it. The hook asked no remote",
                brief(head)
            ),
            Shown::RemoteHoldsByHand { head, at } => format!(
                "when the hook looked after it, one of this folder's notes of a remote's branch held the commit the \
                 folder stood at ({}). But a command of that session, at {at}, writes such a note by hand or names \
                 where git keeps them, so the note does not show a push",
                brief(head)
            ),
            Shown::RemoteLacks { head } => format!(
                "when the hook looked after it, none of this folder's notes of a remote's branch held the commit \
                 the folder stood at ({})",
                brief(head)
            ),
            Shown::Moved { before, after } => format!(
                "the hook noted commit {} before it and commit {} after it, so this folder's branch moved while \
                 it ran, and the commit is the only thing the command asks of git that can move it",
                brief(before),
                brief(after)
            ),
            Shown::MovedAnotherWay { before, after } => format!(
                "the hook noted commit {} before it and commit {} after it, and the command asks git for something \
                 else that can move the branch, or the line does not keep it whole, so the move cannot be put down \
                 to the commit",
                brief(before),
                brief(after)
            ),
            Shown::Stayed { at } => format!(
                "the hook noted the same commit ({}) before and after it, so this folder's branch did not move",
                brief(at)
            ),
            Shown::NoNote if verb == "push" => {
                "the hook kept no note of whether a remote's branch held the folder's commit after it".to_owned()
            }
            Shown::NoNote => {
                "the hook did not note the commit the folder stood at both before and after it".to_owned()
            }
        };
        format!(
            "was written so that the command ends without an error whatever the {verb} did ({}); {shown}",
            self.hides.why_git()
        )
    }
}

#[cfg(test)]
#[path = "hidden_git_tests.rs"]
mod tests;
