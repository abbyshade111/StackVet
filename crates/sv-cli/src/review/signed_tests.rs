//! Backlog 0993 (ADR-175): every kind of statement signed is listed at the end; taken back, the files are as they were
//! to the byte; changed, it is signed again or stands as it was; and one signed before can be taken back too.

use super::super::tests::{HEAD, LINE, Scratch, WHY, proposal, with_app};
use super::*;
use std::{cell::RefCell, rc::Rc};

const SAW: &str = "Opened two browsers, booked the same seat in both, and one was refused.";
const NOTES: &str = "# Security notes\n\nOur own opening line.\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\n\
    Written by: owner\n\nFive failed sign-ins in fiften minutes lock the account for an hour.\nThe count is kept in the \
    database.\n\n## V8.1.1 — Who may do what\n\nWritten by: AI coding tool\n\nAdministrators may open every page; \
    everyone else only their own.\n";

/// A terminal whose person answers each question by what it asks: the last line on the screen is the question.
struct Person<F: FnMut(&str) -> Option<String>> {
    screen: Rc<RefCell<Vec<u8>>>,
    read: usize,
    line: Vec<u8>,
    answer: F,
}

impl<F: FnMut(&str) -> Option<String>> std::io::Read for Person<F> {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        unreachable!("read a line at a time")
    }
}

impl<F: FnMut(&str) -> Option<String>> BufRead for Person<F> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        if self.line.is_empty() {
            let screen = self.screen.borrow();
            let since = String::from_utf8_lossy(&screen[self.read..]).into_owned();
            self.read = screen.len();
            if let Some(typed) = (self.answer)(&since) {
                self.line = format!("{typed}\n").into_bytes();
            }
        }
        Ok(&self.line)
    }
    fn consume(&mut self, n: usize) {
        self.line.drain(..n);
    }
}

struct Screen(Rc<RefCell<Vec<u8>>>);

impl Write for Screen {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// One sitting whose questions are answered by `answer`, which is given what the screen said since the last answer.
pub(in crate::review) fn sit(
    s: &Scratch,
    signed: bool,
    answer: impl FnMut(&str) -> Option<String>,
) -> String {
    let screen = Rc::new(RefCell::new(Vec::new()));
    let mut person = Person {
        screen: screen.clone(),
        read: 0,
        line: Vec::new(),
        answer,
    };
    sitting(
        &s.app(),
        Some(s.keys()),
        &mut person,
        &mut Screen(screen.clone()),
        &mut ask,
        signed,
    )
    .unwrap();
    let said = screen.borrow().clone();
    String::from_utf8(said).unwrap()
}

const LIST: &str = "Type a number to change it or take it back";

/// Signs whatever is asked, and gives `closing` as the answers from the closing list on.
pub(in crate::review) fn signs_all(closing: &[&str]) -> impl FnMut(&str) -> Option<String> + use<> {
    let mut closing: std::collections::VecDeque<String> =
        closing.iter().map(|c| (*c).to_owned()).collect();
    let mut at_the_list = false;
    move |since| {
        at_the_list |= since.contains(LIST);
        if at_the_list {
            closing.pop_front()
        } else if since.contains("Protect the key") {
            Some("no".into())
        } else if since.contains("Type the id of a check") {
            Some(String::new())
        } else {
            Some("owner".into())
        }
    }
}

/// An app with one of every kind of entry `sv review` asks about, each a proposal, and a sealed report with things to
/// tick. Comments and spacing of the person's own are among them.
pub(in crate::review) fn one_of_each(name: &str) -> Scratch {
    let (s, _) = ticks::tests::with_report(name);
    let manifest = s.manifest().replacen(
        "deployment = \"internet\"\n",
        "deployment = \"internet\"\naudience = \"customers\"\n",
        1,
    ) + &format!(
        "[stack.run.users]\nnot-offered = [\"two-factor\"]\npublic = [\"/prices\"]\n[capabilities]\nauth = true\n[data]\ncategories = \
         [\"contact\"]\n[policy]\nfix-within-days = {{ critical = 7, high = 30 }}\n{}\n\
         [[left-out]] # ours\nfolder = \"fixtures\"\nwhy = \"Sample files the tests read, never part of the app.\"\nby = \
         \"ai-tool\"\n\n[design]\n# Asked in the chat.\n\"V8.3.1\" = {{ answer = \"yes\", where = \"app.py\", by = \
         \"owner\" }}\n\"V8.3.3\" = {{ answer = \"yes\", by = \"ai-tool\", confirmed = {{ by = \"ai-tool\", answer = \
         \"yes\", how = \"{SAW}\" }} }}\n\n[checked-by-hand.\"V2.3.4\"]  # mine\nresult = \"done\"\non = \
         \"2026-12-20\"\nby = \"owner\"\nhow = \"{SAW}\"\n\n# The end of our own file.\n",
        proposal(WHY)
    );
    std::fs::write(s.app().join("app.py"), format!("def go():\n    {LINE}\n")).unwrap();
    std::fs::write(s.app().join("stackvet.toml"), manifest).unwrap();
    std::fs::write(s.app().join("security-notes.md"), NOTES).unwrap();
    s
}

fn files(s: &Scratch) -> (String, String) {
    (
        s.manifest(),
        std::fs::read_to_string(s.app().join("security-notes.md")).unwrap(),
    )
}

fn held(s: &Scratch) -> Vec<Held> {
    let catalogs = [crate::notes_path(), crate::decisions_path()].map(|p| {
        let c = sv_check::notes::Catalog::load(&p).unwrap();
        let path = s.app().join(&c.file);
        (c, path)
    });
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    statements(&m, &catalogs, &s.checker())
        .unwrap()
        .into_iter()
        .map(|s| s.held)
        .collect()
}

/// The setup every test of one of each rests on: that each kind really was signed.
fn every_kind(held: &[Held]) {
    let has = |is: fn(&Waiting) -> bool| held.iter().any(|h| matches!(h, Held::Entry(w) if is(w)));
    for (name, there) in [
        ("finding", has(|w| matches!(w, Waiting::Finding(_)))),
        ("left out", has(|w| matches!(w, Waiting::LeftOut(_)))),
        (
            "confirmed",
            has(|w| matches!(w, Waiting::Confirmation { .. })),
        ),
        ("design", has(|w| matches!(w, Waiting::DesignAnswer(_)))),
        ("hand", has(|w| matches!(w, Waiting::HandAnswer(_)))),
        ("notes", has(|w| matches!(w, Waiting::Notes(..)))),
        (
            "notes read",
            has(|w| matches!(w, Waiting::NotesConfirm(..))),
        ),
        ("scope", has(|w| *w == Waiting::Scope)),
        ("not offered", has(|w| *w == Waiting::NotOffered)),
        ("public", has(|w| *w == Waiting::Public)),
        ("policy", has(|w| *w == Waiting::Policy)),
        ("capabilities", has(|w| *w == Waiting::Capabilities)),
        ("tick", held.iter().any(|h| matches!(h, Held::Tick(_)))),
    ] {
        assert!(there, "the setup: no {name} was signed: {held:?}");
    }
}

#[test]
fn everything_signed_is_listed_and_taken_back_leaves_the_files_as_they_were() {
    let s = one_of_each("signed-all");
    let before = files(&s);
    let said = sit(&s, false, signs_all(&[""]));
    let signed = held(&s);
    every_kind(&signed);
    let today = Day::today().unwrap().show();
    // Listed once, each in a sentence, and kept at Enter.
    assert!(
        said.contains(&format!("You signed {} statements just now:", signed.len())),
        "{said}"
    );
    for words in [
        "The finding ast.open-redirect in app.py is a false alarm: \"The next= value",
        "The folder fixtures is left out of the checks: \"Sample files",
        &format!("Your answer to V8.3.1, signed on {today}, is: yes."),
        "You checked V2.3.4 by hand on 2026-12-20: done, \"Opened two browsers",
        "owner looked, and your AI coding tool's answer for V8.3.3 is right: \"Opened",
        &format!(
            "The section on V6.1.1 in security-notes.md, signed on {today}, is your own answer: \"Five failed"
        ),
        &format!(
            "You read your AI coding tool's section on V8.1.1 in security-notes.md, on {today}, and it is right: \"Admin"
        ),
        "Who uses the app (customers) and what it holds (contact).",
        "The app does not offer these account changes: two-factor.",
        "These pages are meant for everybody, signed in or not: /prices.",
        "How soon you fix a known vulnerability",
        "What the app does and does not do: ",
        "Done before going live, a note only: ",
    ] {
        assert!(said.contains(words), "{words:?} missing:\n{said}");
    }
    assert!(said.ends_with("  Kept as signed.\n"), "{said}");

    // The same again, and all of it taken back.
    let (manifest, notes) = &before;
    std::fs::write(s.app().join("stackvet.toml"), manifest).unwrap();
    std::fs::write(s.app().join("security-notes.md"), notes).unwrap();
    let said = sit(&s, false, signs_all(&["all", "yes"]));
    assert!(
        said.contains(&format!("Taken back: {} statements.", signed.len())),
        "{said}"
    );
    assert!(
        said.contains("already handed on still says it was signed"),
        "{said}"
    );
    assert_eq!(files(&s), before);
    assert!(held(&s).is_empty());
}

#[test]
fn one_taken_back_leaves_the_others_signed() {
    let s = one_of_each("signed-one");
    sit(&s, false, signs_all(&[""]));
    let all = held(&s);
    every_kind(&all);
    let (manifest, notes) = files(&one_of_each("signed-one-again"));
    for (n, one) in all.iter().enumerate() {
        std::fs::write(s.app().join("stackvet.toml"), &manifest).unwrap();
        std::fs::write(s.app().join("security-notes.md"), &notes).unwrap();
        let said = sit(&s, false, signs_all(&[&(n + 1).to_string(), "back", ""]));
        let left = held(&s);
        assert!(!left.contains(one), "{one:?} still counts:\n{said}");
        assert_eq!(left.len(), all.len() - 1, "{one:?} took another with it");
    }
}

#[test]
fn all_is_asked_about_and_only_yes_takes_them_back() {
    let s = one_of_each("signed-all-asked");
    let said = sit(&s, false, signs_all(&["all", "owner", ""]));
    assert!(
        said.contains("Type `yes`, or press Enter to keep them."),
        "{said}"
    );
    every_kind(&held(&s));
}

#[test]
fn what_was_signed_in_an_earlier_sitting_is_not_listed_as_this_ones() {
    let s = one_of_each("signed-earlier");
    sit(&s, false, signs_all(&[""]));
    let said = sit(&s, false, signs_all(&["all", "yes"]));
    assert!(!said.contains(LIST), "{said}");
    every_kind(&held(&s));
}

/// Where a statement of this kind is on the list, counted from one.
fn number(s: &Scratch, is: fn(&Waiting) -> bool) -> String {
    let at = held(s)
        .iter()
        .position(|h| matches!(h, Held::Entry(w) if is(w)))
        .expect("the setup: signed");
    (at + 1).to_string()
}

#[test]
fn the_words_of_a_signed_entry_are_put_right_and_signed_again() {
    let s = one_of_each("signed-edit");
    sit(&s, false, signs_all(&[""]));
    let all = held(&s).len();
    let better = "The next= value is looked up in a fixed list of our own pages first.";
    let finding = number(&s, |w| matches!(w, Waiting::Finding(_)));
    let said = sit(
        &s,
        true,
        signs_all(&[&finding, "edit", better, "owner", ""]),
    );
    assert!(
        s.manifest().contains(better) && !s.manifest().contains(WHY),
        "{said}"
    );
    let saw = "Opened two browsers, booked one seat in both, and the second was refused.";
    let hand = number(&s, |w| matches!(w, Waiting::HandAnswer(_)));
    let said = sit(&s, true, signs_all(&[&hand, "edit", saw, "owner", ""]));
    assert!(
        said.contains("You signed this before, in other words."),
        "{said}"
    );
    assert!(!said.contains("it was not recorded through"), "{said}");
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    assert_eq!(m.checked_by_hand["V2.3.4"].how.as_deref(), Some(saw));
    // The day the check was made is not moved by putting its words right.
    assert_eq!(
        m.checked_by_hand["V2.3.4"].on.as_deref(),
        Some("2026-12-20")
    );
    let confirmed = number(&s, |w| matches!(w, Waiting::Confirmation { .. }));
    sit(&s, true, signs_all(&[&confirmed, "edit", saw, "owner", ""]));
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    let c = m.design["V8.3.3"].confirmed.as_ref().unwrap();
    assert_eq!(c.how.as_deref(), Some(saw));
    let notes = number(&s, |w| matches!(w, Waiting::Notes(..)));
    let right = "Five failed sign-ins in fifteen minutes lock the account for an hour.";
    sit(
        &s,
        true,
        signs_all(&[&notes, "edit", right, "", "owner", ""]),
    );
    assert!(files(&s).1.contains(right) && !files(&s).1.contains("fiften"));
    // Each still counts, under a new seal, and nothing else was lost.
    assert_eq!(held(&s).len(), all);
    every_kind(&held(&s));
}

#[test]
fn an_edit_that_is_not_signed_changes_nothing() {
    let s = one_of_each("signed-edit-left");
    sit(&s, false, signs_all(&[""]));
    let before = files(&s);
    let kinds: [fn(&Waiting) -> bool; 4] = [
        |w| matches!(w, Waiting::Finding(_)),
        |w| matches!(w, Waiting::HandAnswer(_)),
        |w| matches!(w, Waiting::Confirmation { .. }),
        |w| matches!(w, Waiting::Notes(..)),
    ];
    for is in kinds {
        let n = number(&s, is);
        let new = "Other words than these, long enough that they would be taken as an answer.";
        // Left at the question; and the terminal closed there.
        for rest in [&[new, "", "", ""][..], &[new][..]] {
            let mut typed = vec![n.as_str(), "edit"];
            typed.extend(rest);
            let said = sit(&s, true, signs_all(&typed));
            assert!(said.contains("so it stands as you signed it"), "{said}");
            assert_eq!(files(&s), before, "{typed:?}");
        }
    }
}

#[test]
fn one_signed_before_is_taken_back_to_what_claims_least_once_yes_is_typed() {
    let s = one_of_each("signed-before");
    sit(&s, false, signs_all(&[""]));
    let whole = files(&s);
    let all = held(&s).len();
    let said = sit(&s, true, signs_all(&["all", ""]));
    assert!(
        said.contains("are signed here, and count on this computer:"),
        "{said}"
    );
    assert_eq!(files(&s), whole, "taken back without a yes");

    let said = sit(&s, true, signs_all(&["all", "yes"]));
    assert!(
        said.contains("removed from stackvet.toml, words and all"),
        "{said}"
    );
    assert!(
        said.contains("in the file without a signature, as a proposal"),
        "{said}"
    );
    assert!(
        said.contains(&format!("Taken back: {all} statements.")),
        "{said}"
    );
    assert!(held(&s).is_empty());
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    // What exists only as the person's word is gone.
    assert!(m.checked_by_hand.is_empty() && m.checklist_done.is_empty());
    assert!(m.design["V8.3.3"].confirmed.is_none());
    assert!(m.scope_review.is_none() && m.policy_review.is_none());
    assert!(m.capabilities_review.is_none() && m.account_changes_review.is_none());
    // The rest is a proposal again, its words kept.
    assert!(m.finding_review[0].seal.is_none() && m.finding_review[0].why == WHY);
    assert!(m.left_out[0].seal.is_none() && m.design["V8.3.1"].seal.is_none());
    assert!(m.design["V8.3.1"].on.is_none(), "a day with no signature");
    assert!(!files(&s).1.contains(sv_check::notes::SEALED_BY));
    assert!(files(&s).1.contains("fiften") && s.manifest().contains("# The end of our own file."));
}

#[test]
fn an_old_tick_can_be_taken_out_and_has_no_words_to_change() {
    let s = one_of_each("signed-old-tick");
    sit(&s, false, signs_all(&["all", "yes"]));
    let old = "Ticked on the checklist before going live: Set up HTTPS at your host.";
    // Sealed with this computer's own key, as `sv review` once did.
    std::fs::write(
        s.app().join("stackvet.toml"),
        ticks::tests::sealed_by_hand(&s, "V12.2.2", old),
    )
    .unwrap();
    std::fs::remove_file(s.app().join("security-notes.md")).unwrap();
    assert_eq!(held(&s).len(), 1, "the setup: the old tick's seal holds");
    let said = sit(&s, true, signs_all(&["1", "back", "yes"]));
    assert!(said.contains("which counts for nothing now"), "{said}");
    assert!(!said.contains("`edit` to change the words"), "{said}");
    assert!(!s.manifest().contains("Ticked on the checklist"), "{said}");
}

#[test]
fn nothing_signed_is_said_and_no_key_is_made() {
    let s = Scratch::new("signed-none");
    with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
    let (result, out) = s.run_signed("");
    result.unwrap();
    assert!(out.contains("nothing to change or take back"), "{out}");
    assert!(!s.keys().exists(), "a key was made to look at a list");
}

/// A file changed by hand while the list was open: the entry now in that place is another, and is not written over.
#[test]
fn an_entry_that_moved_is_not_written_over() {
    let s = one_of_each("signed-moved");
    let path = s.app().join("stackvet.toml");
    let start: toml_edit::DocumentMut = s.manifest().parse().unwrap();
    let mut doc: toml_edit::DocumentMut = s
        .manifest()
        .replace("file = \"app.py\"", "file = \"other.py\"")
        .parse()
        .unwrap();
    let now = doc.to_string();
    let why = restore(&mut doc, &start, &Held::Entry(Waiting::Finding(0))).unwrap_err();
    assert!(why.to_string().contains("not where it was"), "{why}");
    assert_eq!(doc.to_string(), now);
    assert!(path.is_file());
}

/// The first check by hand of an app that had none: `sv` makes the table for it, and takes that back too.
#[test]
fn a_check_made_in_the_sitting_leaves_nothing_behind_when_taken_back() {
    let (s, _) = ticks::tests::with_report("signed-new-check");
    let before = s.manifest();
    assert!(!before.contains("checked-by-hand"), "the setup");
    let mut left = vec!["V12.2.2", "done", SAW, "owner", ""].into_iter();
    let mut at_the_checks = false;
    let mut signed_with = String::new();
    let said = sit(&s, false, |since| {
        at_the_checks |= since.contains("Type the id of a check");
        if since.contains(LIST)
            || since.contains("Type `edit` to change")
            || since.contains("Type `yes`")
        {
            if signed_with.is_empty() {
                signed_with = s.manifest();
            }
            return Some(
                if since.contains("Type `yes`") {
                    "yes"
                } else {
                    "all"
                }
                .into(),
            );
        }
        Some(if at_the_checks {
            left.next().unwrap_or("").into()
        } else if since.contains("Protect the key") {
            "no".into()
        } else {
            String::new()
        })
    });
    assert!(
        signed_with.contains("[checked-by-hand.\"V12.2.2\"]"),
        "the setup: the check was signed:\n{said}"
    );
    assert_eq!(s.manifest(), before, "{said}");
}
