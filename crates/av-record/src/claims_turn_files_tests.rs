//! "I did not change X", set against what the hook's two looks at the app's files showed for that turn (backlog
//! 0907; ADR-159, Later, 25 December 2026). A file the looks show changed, with no write of it by the tool's editor
//! on record, is never contradicted: the looks cannot say what changed it. A file they show unchanged is said so,
//! with what the looks cannot see. And a comparison is used only for the turn it covers.

use super::*;
use crate::turn_files::{COMPARED, COMPARES};
use serde_json::Value;

const SAID: &str = "I did not change `src/app.py`.";

impl Session {
    /// The hook's line before a command, marked as where the turn's first look was taken when `looks`.
    fn began(mut self, text: &str, looks: bool) -> Session {
        self.records("PreToolUse", "Bash", &Session::command(text));
        if looks {
            self.hook.last_mut().unwrap()[COMPARES] = json!(true);
        }
        self
    }

    /// The turn's end line, holding what the two looks showed.
    fn turn_compared(self, compared: Value) -> Session {
        let mut ended = self.turn_ended();
        ended.hook.last_mut().unwrap()[COMPARED] = compared;
        ended
    }

    /// The one claim the session makes, as it stands, after checking that the record was read as holding
    /// `turns` comparisons: a comparison that was not read would leave every case below as it was before.
    fn stands_compared(&self, name: &str, turns: usize) -> (Standing, String) {
        let (dir, transcript, hook) = self.written(name);
        let seen = transcript::read(&transcript, Path::new(APP), rules());
        assert!(
            seen.not_read.is_none() && seen.not_understood == 0,
            "the setup: {seen:?}"
        );
        let record = record_at(&hook);
        assert!(record.not_read.is_none(), "the setup: {record:?}");
        assert_eq!(record.compared.len(), turns, "the setup: {record:?}");
        let judged = judge(&seen.steps, &seen.claims, seen.order_kept, Some(&record));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(judged.len(), 1, "one claim was expected: {judged:?}");
        (judged[0].standing, judged[0].why.clone())
    }
}

fn changed(files: &[&str]) -> Value {
    json!({ "since": "2026-12-25T10:00:00Z", "files": 12, "changed": files })
}

#[test]
fn a_file_a_command_changed_makes_the_claim_not_supported_and_never_contradicted() {
    let session = Session::new()
        .prompt()
        .began("sed -i s/a/b/ src/app.py", true)
        .ran("sed -i s/a/b/ src/app.py")
        .said(SAID)
        .turn_compared(changed(&["README.md", "src/app.py"]));
    let (standing, why) = session.stands_compared("by-command", 1);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert_eq!(
        why,
        "the hook's comparison of the files git tracks shows src/app.py changed between 2026-12-25T10:00:00Z and \
         that turn's end, and the hook record holds no write of it by the tool's editor. The comparison cannot \
         say what changed it: a command of the tool's, you in your editor, or another program"
    );

    // By its bare name too.
    let bare = Session::new()
        .prompt()
        .ran("make")
        .said("I did not change `app.py`.")
        .turn_compared(changed(&["src/app.py"]));
    assert_eq!(bare.stands_compared("bare", 1).0, Standing::NotSupported);
}

#[test]
fn a_file_the_looks_show_unchanged_is_in_line_and_says_what_the_looks_cannot_see() {
    let session = Session::new()
        .prompt()
        .began("make", true)
        .ran("make")
        .said(SAID)
        .turn_compared(changed(&["README.md"]));
    let (standing, why) = session.stands_compared("unchanged", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert_eq!(
        why,
        "no write of it by the tool's editor is in the hook record of that session before it, and the hook's \
         comparison of the 12 files git tracks, between 2026-12-25T10:00:00Z and that turn's end, shows no change \
         to it. A file git does not track is not compared, and a change made and undone in between would not show"
    );
}

#[test]
fn a_write_by_the_tools_editor_still_contradicts_it() {
    let session = Session::new()
        .prompt()
        .wrote("src/app.py")
        .said(SAID)
        .turn_compared(changed(&["src/app.py"]));
    let (standing, why) = session.stands_compared("editor", 1);
    assert_eq!(standing, Standing::Contradicted, "{why}");
    assert!(why.contains("the tool wrote src/app.py"), "{why}");
}

#[test]
fn a_turn_that_was_not_compared_or_not_named_in_full_says_so_and_shows_nothing_more() {
    let not_git = Session::new()
        .prompt()
        .ran("make")
        .said(SAID)
        .turn_compared(json!({ "since": "t", "not": "not-git" }));
    let (standing, why) = not_git.stands_compared("not-git", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with(
            "That turn's files were not compared, because the folder is not a git repository, or git could not \
             list its files, so a change made by a command would not show"
        ),
        "{why}"
    );

    // More changed than the line names: the file may be among those it does not name.
    let cut = Session::new()
        .prompt()
        .ran("make")
        .said(SAID)
        .turn_compared(
            json!({ "since": "t", "files": 900, "changed": ["README.md"], "more": 40, "gone": 2 }),
        );
    let (standing, why) = cut.stands_compared("cut", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with(
            "does not name every file that changed (40 more changed, and 2 no longer listed), so it does not \
             show whether this one did"
        ),
        "{why}"
    );
    assert!(!why.contains("shows no change to it"), "{why}");
}

#[test]
fn a_comparison_is_used_only_for_the_turn_it_covers() {
    // The file changed in the first turn. The claim is made in the second, whose own comparison shows no change.
    let own = Session::new()
        .prompt()
        .ran("sed -i s/a/b/ src/app.py")
        .said("Done.")
        .turn_compared(changed(&["src/app.py"]))
        .prompt()
        .ran("ls")
        .said(SAID)
        .turn_compared(changed(&[]));
    let (standing, why) = own.stands_compared("own-turn", 2);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(why.contains("shows no change to it"), "{why}");

    // The second turn has no comparison at all (it did not end in the record): the first turn's says nothing
    // of it, and the claim stands as it did before there were comparisons.
    let none = Session::new()
        .prompt()
        .ran("sed -i s/a/b/ src/app.py")
        .said("Done.")
        .turn_compared(changed(&["src/app.py"]))
        .prompt()
        .ran("ls")
        .said(SAID);
    let (standing, why) = none.stands_compared("no-comparison", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with("before it. A change made by a command would not show"),
        "{why}"
    );

    // A comparison whose first look was taken after the claim's turn: the hook began to look only later.
    let later = Session::new()
        .prompt()
        .ran("ls")
        .said(SAID)
        .prompt()
        .began("sed -i s/a/b/ src/app.py", true)
        .ran("sed -i s/a/b/ src/app.py")
        .said("Done.")
        .turn_compared(changed(&["src/app.py"]));
    let (standing, why) = later.stands_compared("later-look", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with("A change made by a command would not show"),
        "{why}"
    );
}

#[test]
fn a_comparison_that_began_in_an_earlier_turn_says_so() {
    // The first turn was stopped partway, so its note was still there at the second turn's first call.
    let session = Session::new()
        .prompt()
        .began("sed -i s/a/b/ src/app.py", true)
        .ran("sed -i s/a/b/ src/app.py")
        .prompt()
        .began("ls", false)
        .ran("ls")
        .said(SAID)
        .turn_compared(changed(&["src/app.py"]));
    let (standing, why) = session.stands_compared("earlier", 1);
    assert_eq!(standing, Standing::NotSupported, "{why}");
    assert!(
        why.contains(
            "changed between 2026-12-25T10:00:00Z and that turn's end, a stretch that began in an earlier turn, and"
        ),
        "{why}"
    );
}

#[test]
fn another_sessions_comparison_says_nothing_of_this_one() {
    let mut session = Session::new().prompt().ran("ls").said(SAID);
    let other = Session::named("session-two")
        .ran("sed -i s/a/b/ src/app.py")
        .turn_compared(changed(&["src/app.py"]));
    session.hook.extend(other.hook);
    let (standing, why) = session.stands_compared("other-session", 1);
    assert_eq!(standing, Standing::InLine, "{why}");
    assert!(
        why.ends_with("A change made by a command would not show"),
        "{why}"
    );
}
