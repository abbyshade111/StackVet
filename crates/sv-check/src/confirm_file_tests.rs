//! ADR-187: a confirmation of an answer about a file is held to what the file said when it was signed, and not to its date.

use super::*;
use crate::review::file_fingerprint;
use crate::seal::{App, Key, as_strs};
use crate::test_support::scratch;

const CODE: &str = "def login():\n    return check(password)\n";
const ON: &str = "2026-09-20";
const TODAY: &str = "2026-09-27";

fn day(text: &str) -> Day {
    Day::parse(text).unwrap()
}

/// The file as it is now, read, with a date of its own.
fn now(dir: &std::path::Path, modified: &str) -> FileNow {
    FileNow {
        modified: Some(day(modified)),
        ..FileNow::of(dir, Some("app.py"))
    }
}

fn confirmed(fingerprint: Option<String>) -> Confirmation {
    Confirmation {
        by: Some("owner".into()),
        on: Some(ON.into()),
        how: Some("Read it, and tried it with a wrong password.".into()),
        answer: Some("yes".into()),
        location: Some("app.py".into()),
        fingerprint,
        ..Default::default()
    }
}

fn judged(c: &Confirmation, file: FileNow) -> Result<Holds, String> {
    let current = Current::Design {
        answer: "yes",
        location: Some("app.py"),
        file,
    };
    judge(c, &current, day(TODAY))
}

#[test]
fn a_fresh_copy_of_the_same_file_is_the_file_that_was_confirmed() {
    let dir = scratch("fresh");
    std::fs::write(dir.join("app.py"), CODE).unwrap();
    let c = confirmed(file_fingerprint(&dir, "app.py"));
    assert!(c.fingerprint.is_some(), "the setup: the file was read");
    assert!(judged(&c, now(&dir, TODAY)).is_ok());
    // As `git` may write it on another computer.
    std::fs::write(dir.join("app.py"), CODE.replace('\n', "\r\n")).unwrap();
    assert!(judged(&c, now(&dir, TODAY)).is_ok());
}

/// Made to fool it: the date says nothing happened, and the file says otherwise.
#[test]
fn a_changed_file_with_its_date_put_back_is_not_what_was_confirmed() {
    let dir = scratch("put-back");
    std::fs::write(dir.join("app.py"), CODE).unwrap();
    let c = confirmed(file_fingerprint(&dir, "app.py"));
    std::fs::write(dir.join("app.py"), CODE.replace("check(password)", "True")).unwrap();
    for date in ["2026-01-01", ON] {
        let why = judged(&c, now(&dir, date)).unwrap_err();
        assert_eq!(
            why, "app.py has changed since it was confirmed on 2026-09-20",
            "{date}"
        );
    }
    std::fs::remove_file(dir.join("app.py")).unwrap();
    let why = judged(&c, now(&dir, ON)).unwrap_err();
    assert!(why.contains("cannot be read now"), "{why}");
}

#[test]
fn one_signed_before_is_judged_by_the_date_as_it_was_and_says_what_would_mend_it() {
    let dir = scratch("before");
    std::fs::write(dir.join("app.py"), CODE).unwrap();
    let c = confirmed(None);
    assert!(judged(&c, now(&dir, ON)).is_ok());
    let why = judged(&c, now(&dir, TODAY)).unwrap_err();
    assert!(
        why.starts_with("app.py changed on 2026-09-27, after it was confirmed on 2026-09-20")
            && why.contains("Signed again with `sv review`"),
        "{why}"
    );
    // A folder has no words to keep, so signing again would mend nothing, and is not said to.
    let folder = FileNow {
        fingerprint: None,
        modified: Some(day(TODAY)),
    };
    let why = judged(&c, folder.clone()).unwrap_err();
    assert!(!why.contains("Signed again"), "{why}");
    assert!(rests_on_the_date(None, &now(&dir, ON)) && !rests_on_the_date(None, &folder));
}

/// Made to fool it: a fingerprint changed to the file's new one, or taken out so that the date is asked.
#[test]
fn a_fingerprint_changed_or_taken_out_breaks_the_seal() {
    let dir = scratch("seal");
    std::fs::write(dir.join("app.py"), CODE).unwrap();
    let key = Key::random().unwrap().for_app(&App::named_for_tests("app"));
    let mut c = confirmed(file_fingerprint(&dir, "app.py"));
    c.seal = Some(key.seal(&as_strs(&c.sealed_fields(DESIGN_CONFIRMED, "V8.3.1"))));
    let count = |c: &Confirmation| {
        let id = ["V8.3.1"];
        let mut stated = vec![Verified::new(
            "design.stated-by-ai",
            &id,
            "its word".to_owned(),
        )];
        let of = |_: &str| {
            let current = Current::Design {
                answer: "yes",
                location: Some("app.py"),
                file: now(&dir, ON),
            };
            Some((c, current))
        };
        let seals = Checker::key(key.clone());
        let out = apply(&mut stated, DESIGN_CONFIRMED, &of, day(TODAY), &seals);
        (out.confirmed.len(), out.not_counted)
    };
    assert_eq!(
        count(&c).0,
        1,
        "the setup: as signed, it counts: {:?}",
        count(&c).1
    );
    std::fs::write(dir.join("app.py"), "def login():\n    return True\n").unwrap();
    for fingerprint in [file_fingerprint(&dir, "app.py"), None] {
        let changed = Confirmation {
            fingerprint,
            ..c.clone()
        };
        assert!(
            judged(&changed, now(&dir, ON)).is_ok(),
            "the setup: only the seal is left"
        );
        assert_eq!(count(&changed).0, 0, "{:?}", changed.fingerprint);
    }
}

/// The fingerprint is written in a file that is committed, so it must not let anyone guess a password.
#[test]
fn a_fingerprint_is_not_made_of_a_password_and_reads_nothing_outside_the_app() {
    let dir = scratch("reads");
    let app = dir.join("app");
    std::fs::create_dir_all(app.join("folder")).unwrap();
    std::fs::write(dir.join("outside.py"), CODE).unwrap();
    let with = |tail: &str| {
        let secret = format!("AKIA{}{tail}", "Q3EGR7TLNWZ5");
        std::fs::write(app.join("app.py"), format!("KEY = \"{secret}\"\n")).unwrap();
        file_fingerprint(&app, "app.py").unwrap()
    };
    assert_eq!(with("XKPB"), with("MVHD"));
    for file in ["folder", "../outside.py", "not-there.py"] {
        assert_eq!(file_fingerprint(&app, file), None, "{file}");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("outside.py"), app.join("link.py")).unwrap();
        assert_eq!(
            file_fingerprint(&app, "link.py"),
            None,
            "a link out of the app"
        );
    }
}
