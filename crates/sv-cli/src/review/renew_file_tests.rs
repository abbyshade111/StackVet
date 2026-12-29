//! ADR-187: a confirmation that ended because its file changed is offered again, and so is one that counts only where the
//! file's date is as it was.

use super::tests::{SAW, app, listed, loaded, seal, signed_with_left, sit, write};
use super::*;
use crate::review::tests::Scratch;

const ID: &str = "V8.3.1";
const CODE: &str = "def login():\n    return check(password)\n";

/// The AI coding tool's answer about `login.py`, confirmed with 60 days left, with what the file says now or without.
fn answer(s: &Scratch, fingerprint: bool) {
    let c = sv_manifest::Confirmed {
        by: Some("Sam Lee".into()),
        on: Some(signed_with_left(60)),
        how: Some(SAW.into()),
        answer: Some("yes".into()),
        r#where: Some("login.py".into()),
        result: None,
        fingerprint: (fingerprint)
            .then(|| sv_check::review::file_fingerprint(&s.app(), "login.py").unwrap()),
        seal: None,
    };
    let sealed = seal(
        s,
        &sv_check::seal::manifest_confirmation_fields("design", ID, &c),
    );
    let kept =
        (c.fingerprint.as_ref()).map_or(String::new(), |f| format!("fingerprint = \"{f}\", "));
    write(
        s,
        &format!(
            "\n[design.\"{ID}\"]\nanswer = \"yes\"\nwhere = \"login.py\"\nby = \"ai-tool\"\nconfirmed = {{ by = \"Sam Lee\", \
             on = \"{}\", answer = \"yes\", where = \"login.py\", how = \"{SAW}\", {kept}seal = \"{sealed}\" }}\n",
            c.on.unwrap()
        ),
    );
}

fn code(s: &Scratch, text: &str, date: &str) {
    let path = s.app().join("login.py");
    std::fs::write(&path, text).unwrap();
    let days = Day::parse(date).unwrap().0 - Day::parse("1970-01-01").unwrap().0;
    let at = std::time::UNIX_EPOCH
        + std::time::Duration::from_secs(u64::from(days as u32) * 86_400 + 43_200);
    let file = std::fs::File::options().append(true).open(&path).unwrap();
    file.set_modified(at).unwrap();
}

fn confirmation(s: &Scratch) -> sv_manifest::Confirmed {
    loaded(s).design[ID].confirmed.clone().unwrap()
}

#[test]
fn one_whose_file_changed_is_offered_again_and_signed_for_the_file_as_it_is() {
    let s = app("renew-changed");
    code(&s, CODE, "2026-01-02");
    answer(&s, true);
    assert_eq!(listed(&s), Vec::<String>::new(), "nothing changed");
    // A new date alone, as a fresh copy has.
    code(&s, CODE, &Day::today().unwrap().show());
    assert_eq!(listed(&s), Vec::<String>::new(), "only its date is new");

    // Changed, with its date put back.
    code(&s, "def login():\n    return True\n", "2026-01-02");
    let said = listed(&s);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0]
            .starts_with("stopped counting, since login.py has changed since it was confirmed on"),
        "{said:?}"
    );
    // Left, it stays as it was, and is offered the next time.
    let before = confirmation(&s);
    let out = sit(&s, &[""]);
    assert!(out.contains("login.py has changed since"), "{out}");
    assert_eq!(confirmation(&s), before);
    assert_eq!(listed(&s).len(), 1);

    sit(&s, &["Sam Lee"]);
    let after = confirmation(&s);
    assert_eq!(after.on, Some(Day::today().unwrap().show()));
    assert_eq!(
        after.fingerprint,
        sv_check::review::file_fingerprint(&s.app(), "login.py")
    );
    assert_ne!(after.fingerprint, before.fingerprint);
    assert_eq!(listed(&s), Vec::<String>::new());
}

#[test]
fn one_signed_before_the_file_was_kept_is_offered_since_it_fails_in_a_fresh_copy() {
    let s = app("renew-dated");
    code(&s, CODE, "2026-01-02");
    answer(&s, false);
    let said = listed(&s);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("counts on this computer and not in a fresh copy of the app"),
        "{said:?}"
    );
    sit(&s, &["Sam Lee"]);
    assert!(confirmation(&s).fingerprint.is_some());
    assert_eq!(listed(&s), Vec::<String>::new());
}
